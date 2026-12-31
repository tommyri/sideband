//! First-device enrollment and sign-in for server-specific profile memberships.

use std::net::IpAddr;

use ring::signature::{ED25519, UnparsedPublicKey};
use sqlx::{Connection, SqliteConnection};
use ss_core::{Id, Timestamp};
use ss_proto::{profile, v1};

use super::{
    Auth, Authenticated, Error, db, device_name, insert_member, issue_session, load_person, users,
    validate_username,
};

impl Auth {
    /// Authenticates a device on the connection identified by its TLS exporter.
    /// `binding` is that exporter's output for
    /// [`ss_proto::profile::EXPORTER_LABEL`]; `peer` is the address the
    /// sign-in quota is keyed by. The boolean is true exactly when a new
    /// local member was committed.
    pub async fn profile_hello(
        &self,
        hello: &v1::Hello,
        auth: &v1::ProfileAuth,
        peer: IpAddr,
        binding: &[u8; 32],
    ) -> Result<(Authenticated, bool), Error> {
        self.limit(peer)?;
        if auth.membership_key.len() != 32
            || auth.device_key.len() != 32
            || auth.device_key == auth.membership_key
        {
            return Err(Error::InvalidProfile);
        }
        verify(
            &auth.device_key,
            &profile::login_proof(binding, &auth.membership_key, &auth.device_key),
            &auth.device_signature,
        )?;
        if let Some(register) = &auth.register {
            verify(
                &auth.membership_key,
                &profile::device_authorization(&auth.device_key),
                &register.membership_signature,
            )?;
        }
        let name = device_name(hello);
        let recovery = match &hello.auth {
            Some(v1::hello::Auth::RecoverProfile(recover)) => Some(recover),
            _ => None,
        };
        // Turn away whoever cannot sign in before the slow password check.
        {
            let mut conn = self.pool.read().await?;
            standing(&mut conn, auth, recovery).await?;
        }
        let admission =
            super::server_password::Admission::verify(&self.pool, &hello.server_password).await?;
        let mut guard = self.pool.write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        admission.recheck(&mut tx).await?;
        // Read again: it may have changed during the check.
        let (user, device, created) = match standing(&mut tx, auth, recovery).await? {
            Standing::Enrolled(user, device) => (user, device, false),
            Standing::Recovering(user) => {
                let device = insert_device(&mut tx, auth, &name).await?;
                (user, device, false)
            }
            Standing::New(register) => {
                let (user, device) = enroll(&mut tx, auth, register, &name).await?;
                (user, device, true)
            }
        };
        let authed = issue_session(&mut tx, user, name).await?;
        sqlx::query("UPDATE sessions SET profile_device_id = ? WHERE id = ?")
            .bind(device)
            .bind(authed.session_id)
            .execute(&mut *tx)
            .await
            .map_err(db::Error::from)?;
        tx.commit().await.map_err(db::Error::from)?;
        Ok((authed, created))
    }
}

/// What a signed credential entitles its device to on this server.
enum Standing<'a> {
    /// The device is enrolled.
    Enrolled(db::User, Id),
    /// An enrolled device of this member approved the new one.
    Recovering(db::User),
    /// The profile is new here and asks to join. The registration policy has
    /// not been applied yet.
    New(&'a v1::ProfileRegister),
}

/// Looks up a credential whose signatures are already verified. An error means
/// it cannot sign in.
async fn standing<'a>(
    conn: &mut SqliteConnection,
    auth: &'a v1::ProfileAuth,
    recovery: Option<&v1::RecoverProfile>,
) -> Result<Standing<'a>, Error> {
    let existing: Option<(Id, Option<Id>, Option<i64>)> = sqlx::query_as(
        "SELECT m.user_id, d.id, d.revoked_at FROM profile_memberships m
         LEFT JOIN profile_devices d ON d.membership_key = m.membership_key
           AND d.device_key = ?
         WHERE m.membership_key = ?",
    )
    .bind(auth.device_key.as_ref())
    .bind(auth.membership_key.as_ref())
    .fetch_optional(&mut *conn)
    .await
    .map_err(db::Error::from)?;
    if let Some(recover) = recovery
        && existing.is_none_or(|(user, _, _)| recover.user_id.as_ref() != user.as_bytes())
    {
        return Err(Error::InvalidProfile);
    }
    match existing {
        Some((user, Some(device), None)) => {
            Ok(Standing::Enrolled(load_person(conn, user).await?, device))
        }
        Some((user, None, None)) => {
            let recover = recovery.ok_or(Error::InvalidProfile)?;
            let member = load_person(conn, user).await?;
            // The source can be offline. A revoked source cannot authorize a new device.
            verify_recovery(conn, auth, recover).await?;
            Ok(Standing::Recovering(member))
        }
        Some(_) => Err(Error::InvalidProfile),
        None => auth
            .register
            .as_ref()
            .map(Standing::New)
            .ok_or(Error::InvalidProfile),
    }
}

fn verify(key: &[u8], message: &[u8], signature: &[u8]) -> Result<(), Error> {
    UnparsedPublicKey::new(&ED25519, key)
        .verify(message, signature)
        .map_err(|_| Error::InvalidProfile)
}

async fn verify_recovery(
    conn: &mut SqliteConnection,
    auth: &v1::ProfileAuth,
    recover: &v1::RecoverProfile,
) -> Result<(), Error> {
    // profile_hello already validated this membership signature on the new key.
    auth.register.as_ref().ok_or(Error::InvalidProfile)?;
    let grant = recover.grant.as_ref().ok_or(Error::InvalidProfile)?;
    let transcript =
        profile::recovery_authorization(&auth.membership_key, &recover.user_id, grant.generation);
    verify(&grant.source, &transcript, &grant.authorization)?;
    // Any revocation on this membership advanced the generation and cancelled
    // older grants. A removed device may have kept another device's grant.
    let active: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM profile_devices d
         JOIN profile_memberships m ON m.membership_key = d.membership_key
         WHERE d.membership_key = ? AND d.device_key = ? AND d.revoked_at IS NULL
           AND m.grant_generation = ?)",
    )
    .bind(auth.membership_key.as_ref())
    .bind(grant.source.as_ref())
    .bind(i64::try_from(grant.generation).map_err(|_| Error::InvalidProfile)?)
    .fetch_one(&mut *conn)
    .await
    .map_err(db::Error::from)?;
    if active {
        Ok(())
    } else {
        Err(Error::InvalidProfile)
    }
}

async fn enroll(
    conn: &mut SqliteConnection,
    auth: &v1::ProfileAuth,
    register: &v1::ProfileRegister,
    device_name: &str,
) -> Result<(db::User, Id), Error> {
    let username = validate_username(&register.username)?;
    let user = insert_member(conn, &username, &register.invite_code).await?;
    sqlx::query("INSERT INTO profile_memberships (membership_key, user_id) VALUES (?, ?)")
        .bind(auth.membership_key.as_ref())
        .bind(user.id)
        .execute(&mut *conn)
        .await
        .map_err(db::Error::from)?;
    let device = insert_device(conn, auth, device_name).await?;
    Ok((user, device))
}

async fn insert_device(
    conn: &mut SqliteConnection,
    auth: &v1::ProfileAuth,
    device_name: &str,
) -> Result<Id, Error> {
    let device = Id::generate();
    sqlx::query(
        "INSERT INTO profile_devices (id, device_key, membership_key, device_name) VALUES (?, ?, ?, ?)",
    )
    .bind(device)
    .bind(auth.device_key.as_ref())
    .bind(auth.membership_key.as_ref())
    .bind(device_name)
    .execute(&mut *conn)
    .await
    .map_err(|error| match db::Error::from(error) {
        db::Error::Conflict => Error::InvalidProfile,
        other => other.into(),
    })?;
    Ok(device)
}

/// Cancel every outstanding recovery grant for this member's membership.
/// Surviving devices learn the new generation at their next sign-in and
/// re-sign their grants, so a computer that was offline can still enroll.
async fn advance_grant_generation(conn: &mut SqliteConnection, user: Id) -> Result<(), Error> {
    sqlx::query(
        "UPDATE profile_memberships SET grant_generation = grant_generation + 1 WHERE user_id = ?",
    )
    .bind(user)
    .execute(&mut *conn)
    .await
    .map_err(db::Error::from)?;
    Ok(())
}

/// The current recovery-grant generation for the membership that a profile
/// session's device belongs to. `None` for bot sessions.
pub(crate) async fn profile_grant_generation(
    pool: &db::Pool,
    session: Id,
) -> Result<Option<u64>, Error> {
    let mut conn = pool.read().await?;
    let generation: Option<i64> = sqlx::query_scalar(
        "SELECT m.grant_generation FROM sessions s
         JOIN profile_devices d ON d.id = s.profile_device_id
         JOIN profile_memberships m ON m.membership_key = d.membership_key
         WHERE s.id = ? AND d.revoked_at IS NULL",
    )
    .bind(session)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db::Error::from)?;
    Ok(generation.and_then(|g| u64::try_from(g).ok()))
}

/// A currently enrolled device on a local membership.
pub struct ProfileDevice {
    /// Local operator-facing id for revocation.
    pub id: Id,
    /// Client name recorded at enrollment.
    pub name: String,
}

/// Lists the active profile device credentials for one account.
pub async fn list_profile_devices(
    pool: &db::Pool,
    username: &str,
) -> Result<Vec<ProfileDevice>, Error> {
    let mut conn = pool.read().await?;
    let user = users::get_by_username(&mut conn, username)
        .await?
        .ok_or(Error::NotFound)?;
    let rows: Vec<(Id, String)> = sqlx::query_as(
        "SELECT d.id, d.device_name FROM profile_devices d
         JOIN profile_memberships m ON m.membership_key = d.membership_key
         WHERE m.user_id = ? AND d.revoked_at IS NULL ORDER BY d.id",
    )
    .bind(user.id)
    .fetch_all(&mut *conn)
    .await
    .map_err(db::Error::from)?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| ProfileDevice { id, name })
        .collect())
}

/// Revokes one enrolled device and invalidates every session it issued.
/// The enrollment tombstone prevents its key from being registered again.
pub async fn revoke_profile_device(
    pool: &db::Pool,
    username: &str,
    device: Id,
) -> Result<u64, Error> {
    let mut guard = pool.write().await;
    let mut tx = guard.begin().await.map_err(db::Error::from)?;
    let user = users::get_by_username(&mut tx, username)
        .await?
        .ok_or(Error::NotFound)?;
    let ended = revoke_device(&mut tx, user.id, device).await?;
    tx.commit().await.map_err(db::Error::from)?;
    Ok(ended.len() as u64)
}

/// Revokes `device` on `user`'s membership and deletes its sessions, whose
/// ids it returns. `Error::NotFound` when the member never had that device.
/// Revoking one again only ends sessions.
pub(crate) async fn revoke_device(
    conn: &mut SqliteConnection,
    user: Id,
    device: Id,
) -> Result<Vec<Id>, Error> {
    let revoked: Option<Option<i64>> = sqlx::query_scalar(
        "SELECT d.revoked_at FROM profile_devices d
         JOIN profile_memberships m ON m.membership_key = d.membership_key
         WHERE d.id = ? AND m.user_id = ?",
    )
    .bind(device)
    .bind(user)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db::Error::from)?;
    let revoked = revoked.ok_or(Error::NotFound)?;
    if revoked.is_none() {
        sqlx::query("UPDATE profile_devices SET revoked_at = ? WHERE id = ?")
            .bind(Timestamp::now().as_millis())
            .bind(device)
            .execute(&mut *conn)
            .await
            .map_err(db::Error::from)?;
        advance_grant_generation(conn, user).await?;
    }
    Ok(
        sqlx::query_scalar("DELETE FROM sessions WHERE profile_device_id = ? RETURNING id")
            .bind(device)
            .fetch_all(&mut *conn)
            .await
            .map_err(db::Error::from)?,
    )
}

/// One of a member's devices, as an administrator sees it. The server only
/// knows when it was used: computer names stay in the member's own copies.
pub(crate) struct SeenDevice {
    pub id: Id,
    /// The latest use of a session it still has. `None` when it has none.
    pub last_used_at: Option<i64>,
    /// The sessions it still has.
    pub sessions: Vec<Id>,
}

/// `user`'s active devices, oldest first.
pub(crate) async fn seen_devices(
    conn: &mut SqliteConnection,
    user: Id,
) -> Result<Vec<SeenDevice>, db::Error> {
    let rows: Vec<(Id, Option<Id>, Option<i64>)> = sqlx::query_as(
        "SELECT d.id, s.id, s.last_seen_at FROM profile_devices d
         JOIN profile_memberships m ON m.membership_key = d.membership_key
         LEFT JOIN sessions s ON s.profile_device_id = d.id
         WHERE m.user_id = ? AND d.revoked_at IS NULL ORDER BY d.id",
    )
    .bind(user)
    .fetch_all(&mut *conn)
    .await?;
    let mut devices: Vec<SeenDevice> = Vec::new();
    for (id, session, used) in rows {
        if devices.last().is_none_or(|last| last.id != id) {
            devices.push(SeenDevice {
                id,
                last_used_at: None,
                sessions: Vec::new(),
            });
        }
        if let Some(device) = devices.last_mut() {
            device.last_used_at = device.last_used_at.max(used);
            device.sessions.extend(session);
        }
    }
    Ok(devices)
}

/// One device credential on the caller's own membership.
pub struct MemberDevice {
    /// Server-specific device public key, as the device's own profile holds it.
    pub key: Vec<u8>,
    /// Client name recorded at enrollment.
    pub name: String,
    /// Enrollment time, Unix milliseconds.
    pub enrolled_at: u64,
    /// Whether this is the device that made the request.
    pub current: bool,
}

/// The result of a member's device removal on this server.
pub struct DeviceRemoval {
    /// Sessions the removed device held. Callers close their live connections.
    pub ended: Vec<Id>,
    /// The membership's grant generation after the removal.
    pub grant_generation: u64,
}

/// The membership and device of an active profile session.
async fn session_device(
    conn: &mut SqliteConnection,
    caller: &Authenticated,
) -> Result<(Vec<u8>, Vec<u8>), Error> {
    sqlx::query_as(
        "SELECT d.membership_key, d.device_key FROM sessions s
         JOIN profile_devices d ON d.id = s.profile_device_id
         JOIN profile_memberships m ON m.membership_key = d.membership_key
         WHERE s.id = ? AND s.user_id = ? AND m.user_id = s.user_id AND d.revoked_at IS NULL",
    )
    .bind(caller.session_id)
    .bind(caller.user.id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db::Error::from)?
    .ok_or(Error::Unauthenticated)
}

/// Lists the active devices on the caller's membership. Only a profile
/// session of an enrolled device may ask.
pub async fn member_devices(
    pool: &db::Pool,
    caller: &Authenticated,
) -> Result<Vec<MemberDevice>, Error> {
    let mut conn = pool.read().await?;
    let (membership, own) = session_device(&mut conn, caller).await?;
    let rows: Vec<(Id, Vec<u8>, String)> = sqlx::query_as(
        "SELECT id, device_key, device_name FROM profile_devices
         WHERE membership_key = ? AND revoked_at IS NULL ORDER BY id",
    )
    .bind(membership)
    .fetch_all(&mut *conn)
    .await
    .map_err(db::Error::from)?;
    Ok(rows
        .into_iter()
        .map(|(id, key, name)| MemberDevice {
            current: key == own,
            key,
            name,
            enrolled_at: id.timestamp_ms(),
        })
        .collect())
}

/// Removes another device from the caller's membership, by its public key.
///
/// Any enrolled device of the membership may remove any other; the current
/// device is refused. The removed key's sessions end and the grant generation
/// advances, cancelling every outstanding recovery grant. A key this
/// membership never enrolled still cancels them: a lost device may have read
/// grants for a server it never reached. Repeating a removal of a revoked key
/// changes nothing. Without a key, the request only cancels outstanding grants.
pub async fn remove_member_device(
    pool: &db::Pool,
    caller: &Authenticated,
    key: Option<&[u8]>,
) -> Result<DeviceRemoval, Error> {
    if key.is_some_and(|key| key.len() != 32) {
        return Err(Error::InvalidProfile);
    }
    let mut guard = pool.write().await;
    let mut tx = guard.begin().await.map_err(db::Error::from)?;
    let (membership, own) = session_device(&mut tx, caller).await?;
    if key == Some(own.as_slice()) {
        return Err(Error::InvalidProfile);
    }
    let mut ended = Vec::new();
    let changed = match key {
        Some(key) => revoke_by_key(&mut tx, &membership, key, &mut ended).await?,
        None => true,
    };
    if changed {
        advance_grant_generation(&mut tx, caller.user.id).await?;
    }
    let generation: i64 = sqlx::query_scalar(
        "SELECT grant_generation FROM profile_memberships WHERE membership_key = ?",
    )
    .bind(&membership)
    .fetch_one(&mut *tx)
    .await
    .map_err(db::Error::from)?;
    tx.commit().await.map_err(db::Error::from)?;
    Ok(DeviceRemoval {
        ended,
        grant_generation: u64::try_from(generation).unwrap_or_default(),
    })
}

/// Revoke `key` if it is an active device on `membership`. True when the
/// grant generation should advance: always, unless the key was already
/// revoked here. A key this membership never enrolled (another member's, or
/// one a lost computer never used here) is not recorded and gets the same
/// answer, so the request reveals nothing about other members.
async fn revoke_by_key(
    tx: &mut SqliteConnection,
    membership: &[u8],
    key: &[u8],
    ended: &mut Vec<Id>,
) -> Result<bool, Error> {
    let existing: Option<(Id, Option<i64>)> = sqlx::query_as(
        "SELECT id, revoked_at FROM profile_devices WHERE device_key = ? AND membership_key = ?",
    )
    .bind(key)
    .bind(membership)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db::Error::from)?;
    let Some((device, revoked)) = existing else {
        return Ok(true);
    };
    if revoked.is_some() {
        return Ok(false);
    }
    sqlx::query("UPDATE profile_devices SET revoked_at = ? WHERE id = ?")
        .bind(Timestamp::now().as_millis())
        .bind(device)
        .execute(&mut *tx)
        .await
        .map_err(db::Error::from)?;
    *ended = sqlx::query_scalar("SELECT id FROM sessions WHERE profile_device_id = ?")
        .bind(device)
        .fetch_all(&mut *tx)
        .await
        .map_err(db::Error::from)?;
    sqlx::query("DELETE FROM sessions WHERE profile_device_id = ?")
        .bind(device)
        .execute(&mut *tx)
        .await
        .map_err(db::Error::from)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ring::signature::{Ed25519KeyPair, KeyPair};

    use super::*;

    #[tokio::test]
    async fn enrollment_requires_the_current_connection_and_membership_approval() {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("test.db")).await.unwrap());
        let code = super::super::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let auth = Auth::new(pool.clone());
        let hello = v1::Hello::default();
        let peer = IpAddr::from([192, 0, 2, 1]);
        let membership = Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap();
        let device = Ed25519KeyPair::from_seed_unchecked(&[2; 32]).unwrap();
        let membership_key = membership.public_key().as_ref();
        let device_key = device.public_key().as_ref();
        let binding = [3; 32];
        let mut credential = v1::ProfileAuth {
            membership_key: membership_key.to_vec().into(),
            device_key: device_key.to_vec().into(),
            device_signature: device
                .sign(&profile::login_proof(&binding, membership_key, device_key))
                .as_ref()
                .to_vec()
                .into(),
            register: Some(v1::ProfileRegister {
                username: "first".to_owned(),
                invite_code: code,
                membership_signature: membership
                    .sign(&profile::device_authorization(device_key))
                    .as_ref()
                    .to_vec()
                    .into(),
            }),
        };
        assert!(matches!(
            auth.profile_hello(&hello, &credential, peer, &[4; 32])
                .await,
            Err(Error::InvalidProfile)
        ));
        let mut unapproved = credential.clone();
        unapproved.register.as_mut().unwrap().membership_signature = bytes::Bytes::new();
        assert!(matches!(
            auth.profile_hello(&hello, &unapproved, peer, &binding)
                .await,
            Err(Error::InvalidProfile)
        ));
        let (created, new) = auth
            .profile_hello(&hello, &credential, peer, &binding)
            .await
            .unwrap();
        assert!(new);
        credential.register = None;
        let (returning, new) = auth
            .profile_hello(&hello, &credential, peer, &binding)
            .await
            .unwrap();
        assert!(!new);
        assert_eq!(created.user.id, returning.user.id);
    }
}
