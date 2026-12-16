//! Upload inventory, aggregate-only impact review and confirmed changes.
use super::{Failure, SettingsState, caller, internal, invalid, manager, require_manager};
use crate::{
    db::{
        self,
        attachments::inventory::{self, Bucket, File, Group, Sort, Usage},
        retention, settings,
    },
    storage,
    uploads::{self, Change, Review},
};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::{Connection, SqliteConnection};
use ss_core::{Id, Permissions};

pub(super) fn routes() -> Router<SettingsState> {
    Router::new()
        .route("/api/v1/server/storage", get(overview))
        .route("/api/v1/server/storage/files", get(files))
        .route("/api/v1/server/storage/breakdown", get(breakdown))
        .route("/api/v1/server/storage/period", get(period))
        .route("/api/v1/server/storage/review", post(review))
        .route("/api/v1/server/storage/apply", post(apply))
}

#[derive(Serialize)]
struct Overview {
    policy: retention::Policy,
    usage: Usage,
    change: Option<ss_proto::v1::SettingsChange>,
}

#[derive(Serialize)]
struct Effective {
    period: Option<retention::Period>,
}

async fn period(
    State(state): State<SettingsState>,
    headers: HeaderMap,
) -> Result<Json<Effective>, Failure> {
    let _member = caller(&state.access, &headers)
        .await
        .map_err(|_| Failure(StatusCode::UNAUTHORIZED, "Sign in again"))?;
    let mut conn = state.access.perms.pool().read().await.map_err(internal)?;
    Ok(Json(Effective {
        period: retention::policy(&mut conn).await.map_err(internal)?.period,
    }))
}

fn can_view(state: &SettingsState, user: Id, channel: Id) -> bool {
    state
        .access
        .perms
        .holds(user, Some(channel), Permissions::VIEW_CHANNEL)
}

async fn visible(
    conn: &mut SqliteConnection,
    state: &SettingsState,
    user: Id,
) -> Result<Vec<Id>, Failure> {
    Ok(db::channels::list_guild(conn)
        .await
        .map_err(internal)?
        .into_iter()
        .filter(|c| can_view(state, user, c.id))
        .map(|c| c.id)
        .collect())
}

fn failure(err: db::Error) -> Failure {
    match err {
        db::Error::Conflict => Failure(
            StatusCode::CONFLICT,
            "The files or policy changed. Review again.",
        ),
        db::Error::Corrupt("invalid upload rule") => invalid("Invalid upload rule"),
        _ => internal(err),
    }
}

// Do not return a stale file listing if access changed during a long query.
async fn read<T>(
    state: &SettingsState,
    headers: &HeaderMap,
    operation: impl AsyncFnOnce(&mut SqliteConnection, &[Id], Id) -> Result<T, db::Error>,
) -> Result<Json<T>, Failure> {
    let user = manager(state, headers).await?;
    let mut conn = state.access.perms.pool().read().await.map_err(internal)?;
    let mut tx = conn.begin().await.map_err(internal)?;
    let scope = visible(&mut tx, state, user).await?;
    let result = operation(&mut tx, &scope, user).await.map_err(failure)?;
    tx.commit().await.map_err(internal)?;
    require_manager(state, user)?;
    if !scope.iter().all(|&id| can_view(state, user, id)) {
        return Err(Failure(
            StatusCode::CONFLICT,
            "Channel access changed. Reload storage.",
        ));
    }
    Ok(Json(result))
}

async fn overview(
    State(state): State<SettingsState>,
    headers: HeaderMap,
) -> Result<Json<Overview>, Failure> {
    read(&state, &headers, async |conn, scope, _| {
        let policy = retention::policy(conn).await?;
        let change = settings::change(conn, &policy.revision).await?;
        let usage = inventory::usage(conn, scope, None).await?;
        Ok(Overview {
            policy,
            usage,
            change,
        })
    })
    .await
}

#[derive(Deserialize)]
struct FileQuery {
    sort: Sort,
    offset: u32,
    limit: u32,
}
async fn files(
    State(state): State<SettingsState>,
    headers: HeaderMap,
    Query(q): Query<FileQuery>,
) -> Result<Json<Vec<File>>, Failure> {
    read(&state, &headers, async |conn, scope, _| {
        inventory::files(conn, scope, q.sort, q.offset, q.limit).await
    })
    .await
}

#[derive(Deserialize)]
struct BreakdownQuery {
    group: Group,
    offset: u32,
    limit: u32,
}
async fn breakdown(
    State(state): State<SettingsState>,
    headers: HeaderMap,
    Query(q): Query<BreakdownQuery>,
) -> Result<Json<Vec<Bucket>>, Failure> {
    read(&state, &headers, async |conn, scope, _| {
        inventory::breakdown(conn, scope, q.group, q.offset, q.limit).await
    })
    .await
}

async fn review(
    State(state): State<SettingsState>,
    headers: HeaderMap,
    Json(input): Json<Change>,
) -> Result<Json<Review>, Failure> {
    read(&state, &headers, async |conn, scope, user| {
        uploads::review(conn, scope, Some(user), &input).await
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    change: Change,
    token: String,
}

async fn apply(
    State(state): State<SettingsState>,
    headers: HeaderMap,
    Json(input): Json<Confirmation>,
) -> Result<Json<Review>, Failure> {
    let user = manager(&state, &headers).await?;
    let pool = state.access.perms.pool();
    let mut writer = pool.write().await;
    let mut tx = writer.begin().await.map_err(internal)?;
    require_manager(&state, user)?;
    let scope = visible(&mut tx, &state, user).await?;
    let result = uploads::apply(&mut tx, &scope, Some(user), &input.change, &input.token)
        .await
        .map_err(failure)?;
    tx.commit().await.map_err(internal)?;
    drop(writer);
    if matches!(input.change, Change::Retention { .. }) {
        state.bus.publish(
            None,
            ss_proto::v1::server_envelope::Msg::UploadPeriodChanged(ss_proto::v1::Empty {}),
        );
    }
    state.files.request_sweep();
    storage::publish_retired(pool, &state.bus, &result.messages).await;
    Ok(Json(result))
}
