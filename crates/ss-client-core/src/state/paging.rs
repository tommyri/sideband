//! Only the connection worker owns these cursors. A page fills gaps in the
//! current mirror, never replacing a live row or recomputing read state.
use super::{
    ClientEvent, ConnectionState, Error, Id, Msg, Permissions, State, StateStore, View, id, v1,
};
use bytes::Bytes;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Edits {
    presence: Option<v1::Presence>,
    roles: Option<Vec<Bytes>>,
}

pub(crate) struct WelcomePages {
    account: Id,
    session: u64,
    generation: Bytes,
    tracks: Option<Bytes>,
    members: Option<Bytes>,
    edits: BTreeMap<Id, Edits>,
    departed: BTreeSet<Id>,
    removed: BTreeSet<u32>,
    hidden: BTreeSet<Id>,
}

impl WelcomePages {
    pub(super) fn new(start: &v1::WelcomePaging, account: Id, session: u64) -> Result<Self, Error> {
        if start.generation.len() != 16
            || start.member_cursor.is_empty()
            || start
                .track_cursor
                .as_ref()
                .is_some_and(|key| key.is_empty() || key == &start.member_cursor)
        {
            return Err(Error::Protocol("invalid Welcome paging metadata"));
        }
        Ok(Self {
            account,
            session,
            generation: start.generation.clone(),
            tracks: start.track_cursor.clone(),
            members: Some(start.member_cursor.clone()),
            edits: BTreeMap::new(),
            departed: BTreeSet::new(),
            removed: BTreeSet::new(),
            hidden: BTreeSet::new(),
        })
    }

    // Media first. Seats and audio are already available from Welcome.
    pub(crate) fn request(&self) -> Option<v1::ListWelcomePage> {
        Some(v1::ListWelcomePage {
            generation: self.generation.clone(),
            cursor: self.tracks.as_ref().or(self.members.as_ref())?.clone(),
        })
    }

    /// Full updates are in State already. Remember partial updates for rows
    /// that may not have arrived yet, including an explicitly empty grant list.
    pub(crate) fn observe(&mut self, event: &Msg) -> Result<(), Error> {
        match event {
            Msg::PresenceUpdated(e) => {
                self.edits.entry(id(&e.user_id)?).or_default().presence = Some(v1::Presence {
                    status: e.status,
                    activity: e.activity.clone(),
                    game_since_ms: e.game_since_ms,
                });
            }
            Msg::MemberRolesUpdated(e) => {
                self.edits.entry(id(&e.user_id)?).or_default().roles = Some(e.role_ids.clone());
            }
            Msg::MemberLeft(e) => {
                if let Some(user) = e.member.as_ref().and_then(|m| m.user.as_ref()) {
                    let key = id(&user.id)?;
                    self.departed.insert(key);
                    self.edits.remove(&key);
                }
            }
            Msg::TrackRemoved(e) if self.tracks.is_some() => {
                self.removed.insert(e.track_id);
            }
            Msg::ChannelDeleted(e) if self.tracks.is_some() => {
                if let Some(channel) = &e.channel {
                    self.hidden.insert(id(&channel.id)?);
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn complete(&self) -> bool {
        self.tracks.is_none() && self.members.is_none()
    }

    fn visible(&self, state: &State, track: &v1::Track) -> bool {
        let (Ok(channel), Ok(conn), Ok(user)) = (
            id(&track.channel_id),
            id(&track.conn_id),
            id(&track.user_id),
        ) else {
            return false;
        };
        !self.removed.contains(&track.track_id)
            && !self.departed.contains(&user)
            && !self.hidden.contains(&channel)
            && matches!(
                v1::TrackKind::try_from(track.kind),
                Ok(v1::TrackKind::Video | v1::TrackKind::Screen)
            )
            && state
                .permissions(channel)
                .is_some_and(|rights| rights.contains(Permissions::VIEW_CHANNEL))
            && state.voice_states.get(&conn).is_some_and(|seat| {
                seat.user_id == track.user_id && seat.channel_id.as_ref() == Some(&track.channel_id)
            })
    }

    fn merge_members(&mut self, state: &mut State, rows: Vec<v1::Member>) -> Result<(), Error> {
        // Validate before committing any row so a malformed page cannot
        // partially change the mirror without publishing a revision.
        let rows = rows
            .into_iter()
            .map(|member| {
                let user = member
                    .user
                    .as_ref()
                    .ok_or(Error::Protocol("missing member profile"))?;
                Ok((id(&user.id)?, member))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        for (key, mut member) in rows {
            if key == self.account
                || self.departed.contains(&key)
                || state.members.contains_key(&key)
            {
                continue;
            }
            if let Some(edits) = self.edits.remove(&key) {
                if let Some(presence) = edits.presence {
                    member.presence = Some(presence);
                }
                if let Some(roles) = edits.roles {
                    member.roles = roles;
                }
            }
            // RoleDeleted may have removed a grant before its member arrived.
            member
                .roles
                .retain(|role| id(role).is_ok_and(|r| state.roles.contains_key(&r)));
            state.members.insert(key, member);
        }
        Ok(())
    }
}

impl StateStore {
    pub(crate) fn welcome_page(
        &self,
        pages: &mut WelcomePages,
        page: v1::WelcomePage,
    ) -> Result<Option<ClientEvent>, Error> {
        let mut state = self.0.write();
        if page.generation != pages.generation
            || state.generation != pages.session
            || state.views.cursor().account != Some(pages.account)
            || state.connection != ConnectionState::Connected
            || pages.complete()
        {
            return Err(Error::StateChanged);
        }
        if let Some(next) = &page.next
            && (next.is_empty()
                || Some(next) == pages.members.as_ref()
                || Some(next) == pages.tracks.as_ref())
        {
            return Err(Error::Protocol("invalid next Welcome cursor"));
        }

        let (view, event) = if pages.tracks.is_some() {
            if !page.members.is_empty() {
                return Err(Error::Protocol("members on a track page"));
            }
            let before = state.tracks.len();
            for track in page.tracks {
                if pages.visible(&state, &track) {
                    state.tracks.entry(track.track_id).or_insert(track);
                }
            }
            pages.tracks = page.next;
            if before == state.tracks.len() {
                return Ok(None);
            }
            (View::Call, ClientEvent::VoiceChanged)
        } else {
            if !page.tracks.is_empty() {
                return Err(Error::Protocol("tracks on a member page"));
            }
            let before = state.members.len();
            pages.merge_members(&mut state, page.members)?;
            pages.members = page.next;
            if before == state.members.len() {
                return Ok(None);
            }
            (View::Members, ClientEvent::MembersChanged)
        };
        state.revision = state.revision.wrapping_add(1);
        self.publish(&mut state, vec![view]);
        Ok(Some(event))
    }
}

#[cfg(test)]
mod tests;
