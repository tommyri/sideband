//! Authenticated Welcome publication. Never put the document in a broadcast.
use super::{
    Failure, SettingsState, caller, internal, invalid, manager, require_manager, validate_icon,
};
use crate::db::{self, settings};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use sqlx::{Connection, SqliteConnection};
use ss_core::{ChannelKind, Id, Permissions};
use ss_proto::{
    v1,
    welcome::{BUILTINS, Page, Section, Snapshot, Update},
};
use std::collections::{BTreeMap, BTreeSet};

const KEY: &str = "welcome";
const MAX_SHORTCUTS: usize = 12;

#[derive(Serialize, Deserialize)]
struct Publication {
    page: Page,
    revision: String,
    // Keep the latest deletion per section for the preceding layout too.
    // This bounds the map while letting open drafts attribute a removal.
    editors: BTreeMap<String, String>,
}

impl Publication {
    async fn load(conn: &mut SqliteConnection) -> Result<Self, Failure> {
        match settings::get(conn, KEY).await.map_err(internal)? {
            Some(row) => serde_json::from_str(&row.value).map_err(internal),
            None => Ok(Self {
                page: Page::default(),
                revision: "0".into(),
                editors: BTreeMap::new(),
            }),
        }
    }

    fn replace(&mut self, page: Page, revision: String) {
        let old = &self.page;
        self.editors.retain(|key, _| {
            key.strip_prefix("section.")
                .is_none_or(|id| old.sections.contains_key(id))
        });
        for id in old.sections.keys() {
            if !page.sections.contains_key(id) {
                self.editors
                    .insert(format!("section.{id}"), revision.clone());
            }
        }
        for (key, changed) in [
            ("accent", old.accent != page.accent),
            ("order", old.order != page.order),
            ("greeting", old.greeting != page.greeting),
            ("cover", old.cover != page.cover),
            ("announcement", old.announcement != page.announcement),
            ("shortcuts", old.shortcuts != page.shortcuts),
        ] {
            if changed {
                self.editors.insert(key.into(), revision.clone());
            }
        }
        for (id, block) in &page.sections {
            if old.sections.get(id) != Some(block) {
                self.editors
                    .insert(format!("section.{id}"), revision.clone());
            }
        }
        self.page = page;
        self.revision = revision;
    }
}

fn web_url(url: &str) -> bool {
    url.len() <= 2048
        && url.split_once("://").is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
        })
        && !url.chars().any(char::is_control)
        && reqwest::Url::parse(url).is_ok_and(|u| {
            matches!(u.scheme(), "https" | "http")
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
        })
}

fn markdown(source: &str) -> bool {
    use pulldown_cmark::{Event, Parser, Tag};
    source.chars().count() <= 4096
        && Parser::new(source).all(|ev| match ev {
            Event::Start(Tag::Link { dest_url, .. }) => web_url(&dest_url),
            _ => true,
        })
}

fn title(value: &str) -> bool {
    !value.trim().is_empty() && value.chars().count() <= 120 && !value.chars().any(char::is_control)
}

fn valid_section(block: &Section) -> bool {
    match block {
        Section::Text { body } => !body.trim().is_empty() && markdown(body),
        Section::Resources { buttons } => {
            (1..=8).contains(&buttons.len())
                && buttons.iter().all(|b| title(&b.label) && web_url(&b.url))
        }
        Section::Event {
            title: name,
            description,
            zone,
            starts_at_ms,
        } => {
            title(name)
                && description.chars().count() <= 512
                && (0..=253_402_300_799_999).contains(starts_at_ms)
                && (1..=80).contains(&zone.len())
                && zone
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_/-+".contains(&b))
        }
    }
}

fn validate(page: &Page) -> Result<(), Failure> {
    let invalid_id = |id: &String| {
        !(1..=48).contains(&id.len()) || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    };
    let expected: BTreeSet<_> = BUILTINS
        .into_iter()
        .chain(page.sections.keys().map(String::as_str))
        .collect();
    if page.sections.len() > 12
        || page.sections.keys().any(invalid_id)
        || expected.len() != BUILTINS.len() + page.sections.len()
        || expected.len() != page.order.len()
        || expected != page.order.iter().map(String::as_str).collect()
        || page.sections.values().any(|s| !valid_section(s))
        || !markdown(&page.greeting)
        || serde_json::to_vec(page).map_err(internal)?.len() > 64 * 1024
        || page
            .announcement
            .as_ref()
            .is_some_and(|a| !title(&a.title) || a.body.trim().is_empty() || !markdown(&a.body))
        || page
            .cover
            .as_ref()
            .is_some_and(|c| c.alt.chars().count() > 512)
        || page.shortcuts.len() > MAX_SHORTCUTS
        || page.shortcuts.iter().collect::<BTreeSet<_>>().len() != page.shortcuts.len()
    {
        return Err(invalid("Check Welcome page content, order and links"));
    }
    Ok(())
}

async fn destination(conn: &mut SqliteConnection, key: &str) -> Result<Option<Id>, Failure> {
    let Ok(id) = key.parse::<Id>() else {
        return Ok(None);
    };
    if id.to_string() != key {
        return Ok(None);
    }
    Ok(db::channels::get(conn, id)
        .await
        .map_err(internal)?
        .filter(|c| {
            c.deleted_at.is_none() && matches!(c.kind, ChannelKind::Text | ChannelKind::Voice)
        })
        .map(|_| id))
}

fn visible(state: &SettingsState, user: Id, channel: Id) -> bool {
    state
        .access
        .perms
        .holds(user, Some(channel), Permissions::VIEW_CHANNEL)
}

// An ordinary publish replaces only the slots visible to the editor. Dropped
// channels are pruned. Only an explicit, confirmed reset clears every slot.
async fn merge_shortcuts(
    conn: &mut SqliteConnection,
    state: &SettingsState,
    user: Id,
    old: &[String],
    requested: Vec<String>,
) -> Result<Vec<String>, Failure> {
    for key in &requested {
        if !destination(conn, key)
            .await?
            .is_some_and(|id| visible(state, user, id))
        {
            return Err(invalid("Choose a visible text or voice room chat"));
        }
    }
    let mut next = requested.into_iter();
    let mut merged = vec![];
    for key in old {
        if let Some(id) = destination(conn, key).await? {
            if visible(state, user, id) {
                merged.extend(next.next());
            } else {
                merged.push(key.clone());
            }
        }
    }
    merged.extend(next);
    if merged.len() > MAX_SHORTCUTS {
        return Err(invalid("Cannot add more shortcuts"));
    }
    Ok(merged)
}

async fn snapshot(
    conn: &mut SqliteConnection,
    state: &SettingsState,
    user: Id,
    stored: Publication,
) -> Result<Snapshot, Failure> {
    let Publication {
        mut page,
        revision,
        editors,
    } = stored;
    let mut shortcuts = vec![];
    for key in &page.shortcuts {
        if let Some(id) = destination(conn, key).await? {
            shortcuts.push((key.clone(), id));
        }
    }
    let file = if let Some(cover) = &page.cover {
        let id = cover.id.parse::<Id>().map_err(internal)?;
        db::attachments::get(conn, id)
            .await
            .map_err(internal)?
            .filter(settings::valid_icon)
    } else {
        None
    };
    let mut author = None;
    let mut change = None;
    let mut field_changes = vec![];
    let perms = &state.access.perms;
    if perms.can_see_settings_editor(user) {
        change = settings::change(conn, &revision).await.map_err(internal)?;
        for (key, rev) in &editors {
            if let Some(info) = settings::field_editor(conn, key, rev)
                .await
                .map_err(internal)?
            {
                field_changes.push(info);
            }
        }
    }
    if page.announcement.is_some()
        && let Some(rev) = editors.get("announcement")
    {
        author = settings::change(conn, rev)
            .await
            .map_err(internal)?
            .map(|c| c.actor_name);
    }
    if !perms.can_see_settings_editor(user) {
        change = None;
        field_changes.clear();
    }
    page.shortcuts = shortcuts
        .into_iter()
        .filter(|(_, id)| visible(state, user, *id))
        .map(|(key, _)| key)
        .collect();
    Ok(Snapshot {
        page,
        revision,
        author,
        cover_filename: file.as_ref().map(|f| f.filename.clone()),
        cover_mime: file.map(|f| f.mime),
        change,
        field_changes,
    })
}

pub(super) fn routes() -> Router<SettingsState> {
    Router::new()
        .route("/api/v1/server/welcome", get(read))
        .route("/api/v1/server/welcome", put(publish))
}

async fn read(
    State(state): State<SettingsState>,
    headers: HeaderMap,
) -> Result<Json<Snapshot>, Failure> {
    let user = caller(&state.access, &headers)
        .await
        .map_err(|_| Failure(StatusCode::UNAUTHORIZED, "Sign in again"))?;
    if state.access.perms.is_bot(user) {
        return Err(Failure(StatusCode::FORBIDDEN, "Members only"));
    }
    let mut conn = state.access.perms.pool().read().await.map_err(internal)?;
    let mut tx = conn.begin().await.map_err(internal)?;
    let stored = Publication::load(&mut tx).await?;
    Ok(Json(snapshot(&mut tx, &state, user, stored).await?))
}

async fn publish(
    State(state): State<SettingsState>,
    headers: HeaderMap,
    Json(update): Json<Update>,
) -> Result<Json<Snapshot>, Failure> {
    let user = manager(&state, &headers).await?;
    let (revision, mut page, reset) = match update {
        Update::Publish { revision, mut page } => {
            validate(&page)?;
            if let Some(cover) = &mut page.cover
                && cover.alt.trim().is_empty()
            {
                cover.alt.clear();
            }
            (revision, page, false)
        }
        Update::Reset { revision } => (revision, Page::default(), true),
    };
    let mut guard = state.access.perms.pool().write().await;
    let mut tx = guard.begin().await.map_err(internal)?;
    require_manager(&state, user)?;
    let mut current = Publication::load(&mut tx).await?;
    if revision != current.revision {
        return Err(Failure(
            StatusCode::CONFLICT,
            "Review the latest Welcome page",
        ));
    }
    if let Some(cover) = &page.cover {
        validate_icon(
            &mut tx,
            user,
            &cover.id,
            current.page.cover.as_ref().map(|c| c.id.as_str()),
        )
        .await?;
    }
    if !reset {
        page.shortcuts = merge_shortcuts(
            &mut tx,
            &state,
            user,
            &current.page.shortcuts,
            page.shortcuts,
        )
        .await?;
    }
    let audit = Id::generate();
    current.replace(page, audit.to_string());
    let cover = current.page.cover.as_ref().map_or("", |c| c.id.as_str());
    settings::set(&mut tx, settings::WELCOME_COVER, cover)
        .await
        .map_err(internal)?;
    settings::set(
        &mut tx,
        KEY,
        &serde_json::to_string(&current).map_err(internal)?,
    )
    .await
    .map_err(internal)?;
    db::audit_log::insert(
        &mut tx,
        db::NewAuditEntry {
            id: audit,
            actor_id: Some(user),
            action: if reset {
                "welcome.reset"
            } else {
                "welcome.publish"
            }
            .into(),
            target_kind: "server".into(),
            target_id: None,
            details: "{}".into(),
        },
    )
    .await
    .map_err(internal)?;
    let result = snapshot(&mut tx, &state, user, current).await?;
    let _hold = state.bus.hold().await;
    tx.commit().await.map_err(internal)?;
    state.bus.publish(
        None,
        v1::server_envelope::Msg::WelcomePageChanged(v1::Empty {}),
    );
    Ok(Json(result))
}
#[cfg(test)]
mod tests {
    use super::*;
    use ss_proto::welcome::{Cover, Resource};

    #[test]
    fn rejects_invalid_links_content_and_section_order() {
        let mut page = Page::default();
        assert!(validate(&page).is_ok());
        for value in [
            "[go](javascript:alert(1))",
            "[bad](file:///tmp/file)",
            "[go](https://admin@example.org)",
        ] {
            page.greeting = value.into();
            assert!(validate(&page).is_err());
        }
        page.greeting = "x".repeat(4097);
        assert!(validate(&page).is_err());
        page.greeting = "**Hello {{username}}** [link](https://example.org)".into();
        page.cover = Some(Cover {
            id: "image".into(),
            alt: "   ".into(),
        });
        assert!(validate(&page).is_ok());
        page.cover.as_mut().unwrap().alt = "ø".repeat(512);
        assert!(validate(&page).is_ok());
        page.cover.as_mut().unwrap().alt.push('x');
        assert!(validate(&page).is_err());
        page.cover = None;
        page.sections.insert(
            "guide".into(),
            Section::Text {
                body: "## Getting started".into(),
            },
        );
        assert!(validate(&page).is_err());
        page.order.push("guide".into());
        assert!(validate(&page).is_ok());
        page.order[0] = "guide".into();
        assert!(validate(&page).is_err());
        page.order[0] = "introduction".into();
        page.sections.insert(
            "guide".into(),
            Section::Resources {
                buttons: vec![Resource {
                    label: "Radio".into(),
                    url: "data:abc".into(),
                }],
            },
        );
        assert!(validate(&page).is_err());
        page.sections.clear();
        page.order.pop();
        page.shortcuts = vec!["channel".into(); 2];
        assert!(validate(&page).is_err());
    }
}
