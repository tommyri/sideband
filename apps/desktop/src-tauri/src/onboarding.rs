use crate::{
    state::AppState,
    types::{ApiError, ProbeInput, ServerProbe},
};
use base64::Engine as _;
use ss_client_core::storage::Storage as _;
use ss_net::{
    pins::{MemoryPinStore, PinStore, ServerId, TrustPolicy},
    tls::Fingerprint,
};
use std::{sync::Arc, time::Duration};
use tauri::State;

/// Discover the actual QUIC certificate without sending a Hello or credentials.
/// Metadata uses domain validation or the observed pin, never trust-all HTTPS.
pub(crate) async fn probe(
    input: ProbeInput,
    pins: Arc<dyn PinStore>,
) -> Result<ServerProbe, ApiError> {
    checked_probe(input, pins, Check::Relay).await
}

#[derive(Clone, Copy)]
enum Check {
    // Pairing and recovery apply their own policies to an observed change.
    Relay,
    Address,
    MigrateToPublic,
    Invitation(TrustPolicy),
}

fn parse_invitation_identity(value: &str) -> Result<TrustPolicy, ApiError> {
    if value == "public" {
        return Ok(TrustPolicy::PublicCertificate);
    }
    let invalid = || ApiError::new("invitation_mismatch", "Invalid server identity.");
    if value.len() != 64
        || !value
            .bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
    {
        return Err(invalid());
    }
    let fingerprint = Fingerprint::try_from(value.to_owned()).map_err(|_| invalid())?;
    Ok(TrustPolicy::PinnedCertificate { fingerprint })
}

/// One verified destination. The transport reads this policy during the
/// handshake, but a refused sign-in cannot add a server to the pin store.
pub(crate) struct InvitationTrust {
    pins: Arc<dyn PinStore>,
    server: ServerId,
    previous: Option<TrustPolicy>,
    expected: TrustPolicy,
}

impl PinStore for InvitationTrust {
    fn policy(&self, server: &ServerId) -> Result<Option<TrustPolicy>, ss_net::Error> {
        if server != &self.server
            || self
                .pins
                .policy(server)?
                .is_some_and(|p| p != self.expected)
        {
            return Err(ss_net::Error::Config("server trust changed during sign-in"));
        }
        Ok(Some(self.expected))
    }

    fn compare_exchange(
        &self,
        _: &ServerId,
        _: Option<TrustPolicy>,
        _: TrustPolicy,
    ) -> Result<(), ss_net::Error> {
        Err(ss_net::Error::Config(
            "invitation trust is read-only during sign-in",
        ))
    }
}

impl InvitationTrust {
    pub(crate) fn remember(&self) -> Result<(), ApiError> {
        self.pins
            .compare_exchange(&self.server, self.previous, self.expected)
            .map_err(|e| ApiError::new("pin_store", e.to_string()))
    }
}

/// Check both transports again at Join, before releasing credentials.
pub(crate) async fn verify_invitation(
    address: &ss_client_core::ServerAddr,
    pins: Arc<dyn PinStore>,
    identity: &str,
) -> Result<Arc<InvitationTrust>, ApiError> {
    let target = ProbeInput {
        host: address.host.clone(),
        port: address.port,
        https_port: address.https_port,
    };
    let server = address.id().map_err(super::commands::api_error)?;
    let expected = parse_invitation_identity(identity)?;
    let previous = pins
        .policy(&server)
        .map_err(|e| ApiError::new("pin_store", e.to_string()))?;
    checked_probe(target, pins.clone(), Check::Invitation(expected)).await?;
    if pins
        .policy(&server)
        .map_err(|e| ApiError::new("pin_store", e.to_string()))?
        != previous
    {
        return Err(ApiError::new(
            "pin_store",
            "Server trust changed during verification. Try again.",
        ));
    }
    Ok(Arc::new(InvitationTrust {
        pins,
        server,
        previous,
        expected,
    }))
}

/// Server metadata from `GET /api/v1/server`.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    name: String,
    registration_mode: String,
    server_password_required: bool,
    fingerprint: String,
    #[serde(default)]
    capabilities: Vec<String>,
    icon_url: Option<String>,
}

const PUBLIC_ICON: &str = "/api/v1/server/icon";
const MAX_ICON: usize = 2 * 1024 * 1024;
/// Memory for a logo's colour profile. A small file can unpack to a huge one,
/// and the server that sends it is not trusted with this computer's memory.
const MAX_ICON_PROFILE: u64 = 4 * 1024 * 1024;

/// Connect once over QUIC and report the certificate the server presented
/// and the trust that would apply to it.
async fn quic_trust(
    address: &ss_client_core::ServerAddr,
    pins: Arc<MemoryPinStore>,
) -> Result<(Fingerprint, TrustPolicy), ApiError> {
    match ss_net::client::connect(&address.host, address.port, pins).await {
        Ok(connection) => {
            let fingerprint = connection
                .peer_fingerprint()
                .ok_or_else(|| ApiError::new("client", "No server certificate received."))?;
            let policy = connection
                .trust_policy()
                .ok_or_else(|| ApiError::new("client", "Missing verified trust."))?;
            connection.close(0, b"onboarding probe complete");
            Ok((fingerprint, policy))
        }
        Err(ss_net::Error::Untrusted { fingerprint }) => {
            Ok((fingerprint, TrustPolicy::PinnedCertificate { fingerprint }))
        }
        Err(ss_net::Error::FingerprintChanged { received, .. }) => Ok((
            received,
            TrustPolicy::PinnedCertificate {
                fingerprint: received,
            },
        )),
        Err(e) => Err(super::commands::connection_error(e.into())),
    }
}

fn https_error(error: &reqwest::Error) -> ApiError {
    // Rustls rejects the HTTPS peer during the connect phase. Follow wrapped
    // I/O errors so an unreachable endpoint stays distinct from a failed check.
    use std::error::Error;
    if error.is_connect() {
        let mut cause = error.source();
        while let Some(current) = cause {
            if let Some(io) = current.downcast_ref::<std::io::Error>() {
                if io.kind() == std::io::ErrorKind::InvalidData {
                    return ApiError::new("certificate_validation", "HTTPS verification failed.");
                }
                cause = io.get_ref().map(|next| next as &dyn Error);
            } else {
                cause = current.source();
            }
        }
    }
    details_unavailable()
}

fn details_unavailable() -> ApiError {
    // Never expose a request URL, status text or transport error. The host
    // needs to know which service failed, not the guest's private address.
    ApiError::new("server_details", "Could not load public server data.")
}

/// Only request fixed paths at the same validated host, under the QUIC trust policy.
async fn public_response(
    policy: TrustPolicy,
    host: &str,
    https_port: u16,
    path: &'static str,
) -> Result<reqwest::Response, ApiError> {
    let http = reqwest::Client::builder()
        .use_preconfigured_tls(
            ss_net::client::tls_config(policy)
                .map_err(|_| ApiError::new("client", "Could not configure verification."))?,
        )
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| details_unavailable())?;
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    let response = http
        .get(format!("https://{host}:{https_port}{path}"))
        .send()
        .await
        .map_err(|error| https_error(&error))?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(details_unavailable());
    }
    Ok(response)
}

async fn read_bounded(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, ApiError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| details_unavailable())? {
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err(ApiError::new(
                "invalid_details",
                "Server response is too large.",
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

async fn server_metadata(
    policy: TrustPolicy,
    host: &str,
    https_port: u16,
) -> Result<Metadata, ApiError> {
    let response = public_response(policy, host, https_port, "/api/v1/server").await?;
    decode_metadata(&read_bounded(response, 16 * 1024).await?)
}

fn decode_metadata(bytes: &[u8]) -> Result<Metadata, ApiError> {
    serde_json::from_slice(bytes)
        .map_err(|_| ApiError::new("invalid_details", "Invalid server metadata."))
}

fn recognized_capabilities(capabilities: Vec<String>) -> Vec<String> {
    capabilities
        .into_iter()
        .filter(|s| {
            matches!(
                s.as_str(),
                "profileSignIn" | "linkedDeviceSignIn" | "profileSync"
            )
        })
        .collect()
}

pub(crate) fn checked_address(
    host: &str,
    port: u16,
    https_port: u16,
) -> Result<ss_client_core::ServerAddr, ApiError> {
    let mut address = ss_client_core::ServerAddr::new(host, port)
        .map_err(|_| ApiError::new("invalid_server", "Enter a valid server address."))?;
    if port == 0 || https_port == 0 {
        return Err(ApiError::new(
            "invalid_server",
            "Ports must be between 1 and 65535.",
        ));
    }
    address.https_port = https_port;
    Ok(address)
}

async fn checked_probe(
    input: ProbeInput,
    pins: Arc<dyn PinStore>,
    check: Check,
) -> Result<ServerProbe, ApiError> {
    // One deadline for both transports. If HTTPS exhausts the remaining
    // budget we still know that the server answered the QUIC probe.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(12);
    let address = checked_address(&input.host, input.port, input.https_port)?;
    let id = address.id().map_err(super::commands::api_error)?;
    let previous_policy = pins
        .policy(&id)
        .map_err(|e| super::commands::api_error(e.into()))?;
    let previous = match previous_policy {
        Some(TrustPolicy::PinnedCertificate { fingerprint }) => Some(fingerprint),
        _ => None,
    };
    let temporary = Arc::new(MemoryPinStore::default());
    // An invitation never supersedes a local trust decision. A new private
    // identity must still qualify for first-use self-signed verification.
    let required = match check {
        Check::MigrateToPublic => Some(TrustPolicy::PublicCertificate),
        Check::Invitation(TrustPolicy::PublicCertificate) => {
            previous_policy.or(Some(TrustPolicy::PublicCertificate))
        }
        _ => previous_policy,
    };
    if let Some(policy) = required {
        temporary
            .compare_exchange(&id, None, policy)
            .map_err(|e| super::commands::api_error(e.into()))?;
    }
    let (fingerprint, policy) = tokio::time::timeout_at(deadline, quic_trust(&address, temporary))
        .await
        .map_err(|_| ApiError::new("timeout", "The server did not respond."))??;
    if !matches!(check, Check::Relay)
        && let Some(expected) = previous
        && expected != fingerprint
    {
        return Err(super::commands::api_error(
            ss_net::Error::FingerprintChanged {
                expected,
                received: fingerprint,
            }
            .into(),
        ));
    }
    if let Check::Invitation(expected) = check
        && policy != expected
    {
        return Err(ApiError::new(
            "invitation_mismatch",
            "This server does not match the invitation.",
        ));
    }
    let private_invitation = matches!(
        check,
        Check::Invitation(TrustPolicy::PinnedCertificate { .. })
    );
    let metadata = tokio::time::timeout_at(
        deadline,
        server_metadata(policy, &address.host, input.https_port),
    )
    .await
    .map_err(|_| details_unavailable())?
    .map_err(|mut error| {
        if private_invitation && error.code == "certificate_validation" {
            error.code = "invitation_mismatch".into();
        }
        error
    })?;
    if policy != TrustPolicy::PublicCertificate
        && Fingerprint::try_from(metadata.fingerprint).ok() != Some(fingerprint)
    {
        return Err(ApiError::new(
            if private_invitation {
                "invitation_mismatch"
            } else {
                "certificate_validation"
            },
            "HTTPS metadata and QUIC certificate do not match.",
        ));
    }
    if !matches!(check, Check::Invitation(_)) && policy == TrustPolicy::PublicCertificate {
        pins.compare_exchange(&id, previous_policy, policy)
            .map_err(|e| ApiError::new("pin_store", e.to_string()))?;
    }
    Ok(ServerProbe {
        name: metadata.name,
        capabilities: recognized_capabilities(metadata.capabilities),
        has_public_icon: metadata.icon_url.as_deref() == Some(PUBLIC_ICON),
        registration_mode: metadata.registration_mode,
        server_password_required: metadata.server_password_required,
        fingerprint: fingerprint.to_string(),
        previous_fingerprint: previous.map(|p| p.to_string()),
        trusted: matches!(check, Check::Invitation(_))
            || policy == TrustPolicy::PublicCertificate
            || previous == Some(fingerprint),
        public_certificate: policy == TrustPolicy::PublicCertificate,
    })
}

#[tauri::command]
pub async fn probe_server(
    state: State<'_, AppState>,
    input: ProbeInput,
    invitation_identity: Option<String>,
) -> Result<ServerProbe, ApiError> {
    let id = ServerId::new(&input.host, input.port)
        .map_err(|e| ApiError::new("invalid_server", e.to_string()))?;
    let check = match invitation_identity.as_deref() {
        Some(value) => Check::Invitation(parse_invitation_identity(value)?),
        None => Check::Address,
    };
    let pins = profile_pins(&state, &id, invitation_identity.is_some())?;
    checked_probe(input, pins, check).await
}

/// A restored profile can supply an existing policy. A link preview may
/// consult that policy without importing it into the device's trust store.
pub(crate) fn profile_pins(
    state: &AppState,
    id: &ServerId,
    preview: bool,
) -> Result<Arc<dyn PinStore>, ApiError> {
    if state
        .pins
        .policy(id)
        .map_err(|e| super::commands::api_error(e.into()))?
        .is_some()
    {
        return Ok(state.pins.clone());
    }
    let pins: Arc<dyn PinStore> = if preview {
        Arc::new(MemoryPinStore::default())
    } else {
        state.pins.clone()
    };
    for (_, path) in crate::profile::selection::paths(&state.profile_path)? {
        crate::profile::catalog::seed_trust(&path, &*pins, id)?;
    }
    Ok(pins)
}

/// Load decorative artwork only after the server's trust policy has been accepted.
#[tauri::command]
pub async fn get_public_server_icon(
    state: State<'_, AppState>,
    input: ProbeInput,
) -> Result<String, ApiError> {
    public_server_icon(&input, &*state.pins).await
}

async fn public_server_icon(input: &ProbeInput, pins: &dyn PinStore) -> Result<String, ApiError> {
    use image::ImageDecoder as _;
    let address = ss_client_core::ServerAddr::new(&input.host, input.port)
        .map_err(super::commands::api_error)?;
    let policy = pins
        .policy(&address.id().map_err(super::commands::api_error)?)
        .map_err(|e| super::commands::api_error(e.into()))?
        .ok_or_else(|| ApiError::new("untrusted", "Approve the server certificate first."))?;
    let response = public_response(policy, &address.host, input.https_port, PUBLIC_ICON).await?;
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(image::ImageFormat::from_mime_type)
        .filter(|kind| {
            matches!(
                kind,
                image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP
            )
        })
        .ok_or_else(|| ApiError::new("icon", "Unsupported server logo."))?;
    let bytes = read_bounded(response, MAX_ICON).await?;
    if !logo(&bytes, mime).is_some_and(|logo| {
        let (w, h) = logo.dimensions();
        (1..=4096).contains(&w) && (1..=4096).contains(&h)
    }) {
        return Err(ApiError::new("icon", "Invalid server logo."));
    }
    Ok(format!(
        "data:{};base64,{}",
        mime.to_mime_type(),
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Opens a logo that must be in `format`, without decoding its pixels. A colour
/// profile over [`MAX_ICON_PROFILE`] is left out.
fn logo(bytes: &[u8], format: image::ImageFormat) -> Option<impl image::ImageDecoder + '_> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    if reader.format() != Some(format) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_ICON_PROFILE);
    reader.limits(limits);
    reader.into_decoder().ok()
}

/// Explicit migration: verify both transports before replacing a legacy pin.
#[tauri::command]
pub async fn use_public_certificate(
    state: State<'_, AppState>,
    input: ProbeInput,
) -> Result<ServerProbe, ApiError> {
    let id =
        ServerId::new(&input.host, input.port).map_err(|e| super::commands::api_error(e.into()))?;
    // No attempt may sign in with the old trust while it is being replaced.
    let _turn = state.attempts.turn(&id).await;
    if state.clients().get(&id).is_some() {
        return Err(ApiError::new(
            "connected",
            "Disconnect this server before changing its trust mode.",
        ));
    }
    checked_probe(
        input,
        profile_pins(&state, &id, false)?,
        Check::MigrateToPublic,
    )
    .await
}

#[tauri::command]
pub async fn remove_server(
    state: State<'_, AppState>,
    server_id: String,
    local_only: Option<bool>,
) -> Result<(), ApiError> {
    remove(&state, server_id, local_only.unwrap_or(false)).await
}

/// Remove a server here, for every local profile. `local` keeps the profiles'
/// memberships, so other devices still list it.
pub(crate) async fn remove(
    state: &AppState,
    server_id: String,
    local: bool,
) -> Result<(), ApiError> {
    let key = super::commands::parse_server_id(&server_id)?;
    // A connection on its way must not bring the server back.
    state.attempts.cancel(&key);
    {
        // Another change can hold the saved profiles during a credential store
        // prompt. Leave voice without waiting for that.
        let _operation = state.operations.lock().await;
        crate::voice::stop(state, Some(&server_id)).await;
    }
    let _write = state.profile_writes.lock().await;
    let saved = crate::profile::catalog::server_list(
        state.storage.servers(),
        crate::profile::selection::memberships(&state.profile_path)?,
    )?
    .into_iter()
    .map(|(s, _)| s)
    .find(|s| s.id == server_id)
    .ok_or_else(|| ApiError::new("invalid_server", "Unknown server."))?;
    let id = ServerId::new(&saved.host, saved.port)
        .map_err(|e| ApiError::new("invalid_server", e.to_string()))?;
    let removed = {
        let _operation = state.operations.lock().await;
        crate::voice::stop(state, Some(&server_id)).await;
        state.clients().remove(&id)
    };
    let tokens = state.storage.saved_sessions(&id);
    let address = ss_client_core::ServerAddr {
        https_port: saved.https_port,
        ..ss_client_core::ServerAddr::new(&saved.host, saved.port)
            .map_err(super::commands::api_error)?
    };
    // Revoke each identity's token even if the rail currently shows another member.
    let mut pending = tokio::task::JoinSet::new();
    if removed.is_some() {
        pending.spawn(sign_out(removed, address.clone(), None, state.pins.clone()));
    }
    for token in tokens {
        pending.spawn(sign_out(
            None,
            address.clone(),
            Some(token),
            state.pins.clone(),
        ));
    }
    while pending.join_next().await.is_some() {}
    if !local {
        for (_, path) in crate::profile::selection::paths(&state.profile_path)? {
            crate::profile::catalog::forget(&path, &id)?;
        }
    }
    let result = forget_saved(state, &id, local).await;
    // Sync the removal and delete the saved passwords in the background. A
    // locked credential store must not hold up the removal.
    state.profile_sync.nudge();
    // Attempts that began during the removal read what is gone now.
    state.attempts.cancel(&key);
    result
}

/// Forget what this computer saved for a server: its entry, sessions, emoji
/// and passwords. Call under `AppState::profile_writes`, once no local profile
/// needs the server here. `server_password::clear_forgotten` then deletes the
/// passwords from the credential store.
async fn forget_saved(state: &AppState, id: &ServerId, local: bool) -> Result<(), ApiError> {
    state.emoji.forget(id).await;
    // Keep the certificate pin: removing a server must not erase protection
    // against an unexpected certificate when it is added again.
    let key = id.as_str().to_owned();
    state
        .storage
        .write(move |storage| storage.forget_server(&key, local))
        .await
        .inspect(|()| state.directory_changed())
        .map_err(super::commands::api_error)
}

/// Another device removed this profile membership. Forget the saved entry and
/// end its profile sessions unless this computer still uses the server: an
/// open connection, another local profile or a saved session keeps it, along
/// with every password saved for it.
pub(crate) async fn forget_removed_server(state: &AppState, id: &ServerId) -> Result<(), ApiError> {
    let _write = state.profile_writes.lock().await;
    let still_used = state.client(id).is_some()
        || state.storage.session(id).ok().flatten().is_some()
        || crate::profile::selection::memberships(&state.profile_path)?
            .iter()
            .any(|m| m.server_id().ok().as_ref() == Some(id));
    let saved = state
        .storage
        .servers()
        .into_iter()
        .find(|s| s.id == id.as_str());
    let Some(saved) = saved.filter(|_| !still_used) else {
        return Ok(());
    };
    let address = ss_client_core::ServerAddr {
        https_port: saved.https_port,
        ..ss_client_core::ServerAddr::new(&saved.host, saved.port)
            .map_err(super::commands::api_error)?
    };
    let mut pending = tokio::task::JoinSet::new();
    for token in state.storage.saved_sessions(id) {
        pending.spawn(sign_out(
            None,
            address.clone(),
            Some(token),
            state.pins.clone(),
        ));
    }
    while pending.join_next().await.is_some() {}
    forget_saved(state, id, false).await
}

/// How long removing a server waits for the server to confirm the logout.
const SIGN_OUT_TIMEOUT: Duration = Duration::from_secs(5);

/// Ends the saved session on the server so the token is useless even if a
/// copy survives on disk, then closes the client. Uses the live client when
/// there is one, otherwise connects once with the saved token. Best effort:
/// an unreachable server never blocks removal, and the token is forgotten
/// locally either way.
async fn sign_out(
    client: Option<Arc<ss_client_core::Client>>,
    address: ss_client_core::ServerAddr,
    token: Option<String>,
    pins: Arc<dyn PinStore>,
) {
    if let Some(client) = client {
        let done = tokio::time::timeout(SIGN_OUT_TIMEOUT, client.logout()).await;
        crate::state::close(client).await;
        if matches!(done, Ok(Ok(()))) {
            return;
        }
    }
    let Some(token) = token else { return };
    let _ = tokio::time::timeout(SIGN_OUT_TIMEOUT, async move {
        // Memory storage: this throwaway connection must not save anything.
        let client = ss_client_core::Client::connect(
            address,
            ss_client_core::Credentials::Session(token),
            pins,
        )
        .await?;
        let result = client.logout().await;
        client.close().await;
        result
    })
    .await;
}

#[tauri::command]
pub async fn reorder_servers(
    state: State<'_, AppState>,
    server_ids: Vec<String>,
) -> Result<(), ApiError> {
    let _write = state.profile_writes.lock().await;
    let known = crate::profile::catalog::server_list(
        state.storage.servers(),
        crate::profile::selection::memberships(&state.profile_path)?,
    )?
    .into_iter()
    .map(|(s, _)| s)
    .filter(|s| !state.storage.hidden(&s.id))
    .collect();
    state
        .storage
        .write(move |storage| storage.reorder(&server_ids, known))
        .await
        .inspect(|()| state.directory_changed())
        .map_err(super::commands::api_error)
}

#[tauri::command]
pub async fn rename_on_device(
    state: State<'_, AppState>,
    server_id: String,
    name: Option<String>,
) -> Result<(), ApiError> {
    let name = crate::profile::selection::server_name(name.as_deref())?;
    let _write = state.profile_writes.lock().await;
    let id = super::commands::parse_server_id(&server_id)?;
    let saved = state.storage.servers().iter().any(|s| s.id == server_id);
    if state.storage.hidden(&server_id)
        || (!saved
            && !crate::profile::selection::memberships(&state.profile_path)?
                .iter()
                .any(|m| m.server_id().ok().as_ref() == Some(&id)))
    {
        return Err(ApiError::new("invalid_server", "Unknown server."));
    }
    state
        .storage
        .write(move |s| s.name_on_device(server_id, name))
        .await
        .inspect(|()| state.directory_changed())
        .map_err(super::commands::api_error)
}

/// Give a server the member's own name, or clear it with an empty name. The
/// name follows every local profile that holds the membership to its paired
/// devices; otherwise it stays on this computer.
#[tauri::command]
pub async fn rename_server(
    state: State<'_, AppState>,
    server_id: String,
    name: Option<String>,
) -> Result<(), ApiError> {
    let name = crate::profile::selection::server_name(name.as_deref())?;
    let id = super::commands::parse_server_id(&server_id)?;
    let _write = state.profile_writes.lock().await;
    if crate::profile::selection::rename(&state.profile_path, &id, name.as_deref())? {
        state.directory_changed();
        state.profile_sync.nudge();
        return Ok(());
    }
    let key = id.as_str().to_owned();
    let clearing = name.is_none();
    let found = state
        .storage
        .write(move |storage| storage.rename(&key, name))
        .await
        .map_err(super::commands::api_error)?;
    // Clearing a name that was never set is not an error.
    (found || clearing)
        .then_some(())
        .inspect(|()| state.directory_changed())
        .ok_or_else(|| ApiError::new("invalid_server", "Unknown server."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::DesktopStorage;
    use ss_client_core::{Client, Credentials, ServerAddr, v1};
    use ss_net::pins::JsonPinStore;

    #[test]
    fn invitation_identity_is_a_full_canonical_pin_or_public_domain_policy() {
        let hex = "ab".repeat(32);
        assert_eq!(
            parse_invitation_identity(&hex).unwrap(),
            TrustPolicy::PinnedCertificate {
                fingerprint: Fingerprint::try_from(hex.clone()).unwrap()
            }
        );
        assert_eq!(
            parse_invitation_identity("public").unwrap(),
            TrustPolicy::PublicCertificate
        );
        for value in [
            "",
            "Public",
            "public ",
            &hex[2..],
            &hex.to_uppercase(),
            &hex.replace('a', "+"),
        ] {
            assert_eq!(
                parse_invitation_identity(value).unwrap_err().code,
                "invitation_mismatch"
            );
        }
    }

    async fn invitation_probe(
        input: &ProbeInput,
        pins: Arc<dyn PinStore>,
        value: &str,
    ) -> Result<ServerProbe, ApiError> {
        checked_probe(
            input.clone(),
            pins,
            Check::Invitation(parse_invitation_identity(value)?),
        )
        .await
    }

    #[tokio::test]
    async fn a_silent_quic_peer_exhausts_the_discovery_deadline() {
        let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let input = ProbeInput {
            host: "127.0.0.1".into(),
            port: socket.local_addr().unwrap().port(),
            https_port: 8443,
        };
        let probe = tokio::spawn(checked_probe(
            input,
            Arc::new(MemoryPinStore::default()),
            Check::Address,
        ));
        // Wait for the actual handshake before fast-forwarding its deadline.
        tokio::time::timeout(Duration::from_secs(5), socket.recv(&mut [0; 2048]))
            .await
            .unwrap()
            .unwrap();
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(12)).await;
        let failure = probe.await.unwrap().unwrap_err();
        assert_eq!(failure.code, "timeout");
    }

    #[tokio::test]
    async fn lost_sign_in_is_not_a_rejected_invitation_or_a_missing_session() {
        let dir = tempfile::tempdir().unwrap();
        let tls = ss_net::tls::generate_self_signed(dir.path()).await.unwrap();
        let expected = ss_net::tls::fingerprint(tls.certificates[0].as_ref());
        let endpoint = ss_net::server::Endpoint::bind("127.0.0.1:0".parse().unwrap(), tls).unwrap();
        let address = ServerAddr::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap();
        let state = AppState::open(dir.path()).unwrap();
        state.pins.set(&address.id().unwrap(), expected).unwrap();
        let server = async {
            let mut peer = endpoint.accept().await.unwrap().accept().await.unwrap();
            let mut control = peer.accept_control().await.unwrap();
            let hello = control.recv().await.unwrap();
            assert!(matches!(
                hello.msg,
                Some(v1::client_envelope::Msg::Hello(_))
            ));
            peer.close(0, b"private-host.example");
        };
        let result = tokio::time::timeout(Duration::from_secs(5), async {
            let sign_in = crate::commands::sign_in(
                &state,
                address,
                Credentials::Session("private-token".into()),
                state.storage.clone(),
                None,
            );
            tokio::join!(sign_in, server).0
        })
        .await
        .unwrap();
        let error = result.err().unwrap();
        assert_eq!(error.code, "connection_lost");
        assert!(!error.message.contains("private"));
    }

    async fn assert_metadata_unavailable(input: &ProbeInput, value: &str) {
        let pins = Arc::new(MemoryPinStore::default());
        let id = ServerId::new(&input.host, input.port).unwrap();
        // Keep the same working QUIC listener and certificate. Only the
        // metadata service fails, after the invitation identity matched.
        let unavailable = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let split = ProbeInput {
            https_port: unavailable.local_addr().unwrap().port(),
            ..input.clone()
        };
        let stop_https = tokio::spawn(async move {
            drop(unavailable.accept().await.unwrap());
        });
        let failure = invitation_probe(&split, pins.clone(), value)
            .await
            .unwrap_err();
        tokio::time::timeout(Duration::from_secs(1), stop_https)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(failure.code, "server_details");
        assert!(!failure.message.contains(&split.host));
        assert!(failure.detail.is_none());
        assert!(pins.policy(&id).unwrap().is_none());
    }

    #[test]
    fn malformed_metadata_does_not_disclose_private_response_fields() {
        for bytes in [
            br#"{"name":"private-host"}"#.as_slice(),
            br#"{"capabilities":"private-host"}"#.as_slice(),
            b"private-host",
        ] {
            let error = decode_metadata(bytes).err().unwrap();
            assert_eq!(error.code, "invalid_details");
            assert!(!error.message.contains("private-host"));
            assert!(error.detail.is_none());
        }
    }

    async fn assert_invitation_checks(input: &ProbeInput, address: &ServerAddr, value: &str) {
        let pins = Arc::new(MemoryPinStore::default());
        let id = address.id().unwrap();
        let proposed = invitation_probe(input, pins.clone(), value).await.unwrap();
        assert!(proposed.trusted);
        assert!(!proposed.public_certificate);
        assert_eq!(proposed.fingerprint, value);
        assert!(pins.policy(&id).unwrap().is_none());

        assert_metadata_unavailable(input, value).await;

        for i in [0, value.len() - 1] {
            let mut wrong = value.to_owned();
            wrong.replace_range(
                i..=i,
                if value.as_bytes()[i] == b'0' {
                    "1"
                } else {
                    "0"
                },
            );
            let error = invitation_probe(input, pins.clone(), &wrong)
                .await
                .unwrap_err();
            assert_eq!(error.code, "invitation_mismatch");
        }
        let error = verify_invitation(address, pins.clone(), "public")
            .await
            .err()
            .unwrap();
        assert_eq!(error.code, "certificate_validation");
        assert!(pins.policy(&id).unwrap().is_none());

        // A public policy saved earlier must surface the same failed check on
        // a direct sign-in, including preferred-server startup.
        let public = Arc::new(MemoryPinStore::default());
        public
            .compare_exchange(&id, None, TrustPolicy::PublicCertificate)
            .unwrap();
        let failed = Client::connect(
            address.clone(),
            Credentials::Session("unused".into()),
            public.clone(),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(
            crate::commands::api_error(failed).code,
            "certificate_validation"
        );
        assert_eq!(
            public.policy(&id).unwrap(),
            Some(TrustPolicy::PublicCertificate)
        );

        let race = Arc::new(MemoryPinStore::default());
        let other = ss_net::tls::fingerprint(b"other identity");
        // Begin link verification before a simultaneous manual approval.
        let (attempt, ()) = tokio::join!(
            biased;
            verify_invitation(address, race.clone(), value),
            async { race.set(&id, other).unwrap() }
        );
        assert_eq!(attempt.err().unwrap().code, "pin_store");
        assert_eq!(race.get(&id).unwrap(), Some(other));

        let pending = verify_invitation(address, pins.clone(), value)
            .await
            .unwrap();
        assert_eq!(pins.policy(&id).unwrap(), None);
        assert_eq!(
            pending.policy(&id).unwrap(),
            Some(parse_invitation_identity(value).unwrap())
        );
        pins.set(&id, other).unwrap();
        assert!(pending.policy(&id).is_err());
        assert_eq!(pending.remember().unwrap_err().code, "pin_store");
        assert_eq!(pins.get(&id).unwrap(), Some(other));

        for check in [
            Check::Address,
            Check::Invitation(parse_invitation_identity(value).unwrap()),
        ] {
            let error = checked_probe(input.clone(), pins.clone(), check)
                .await
                .unwrap_err();
            assert_eq!(error.code, "fingerprint_changed");
            assert_eq!(error.previous_fingerprint, Some(other.to_string()));
            assert_eq!(error.fingerprint.as_deref(), Some(value));
            assert_eq!(pins.get(&id).unwrap(), Some(other));
        }
    }

    async fn assert_wrong_https_peer(
        address: &ServerAddr,
        value: &str,
        pool: Arc<ss_server::db::Pool>,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let identity = ss_server::tls::prepare(&ss_server::config::Config::default(), dir.path())
            .await
            .unwrap();
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut wrong = address.clone();
        wrong.https_port = tcp.local_addr().unwrap().port();
        let https = tokio::spawn(ss_server::http::hardening::serve_tls(
            tcp,
            ss_server::http::info::router(pool, identity.fingerprint_slot()),
            identity.https_config(),
            std::future::pending(),
        ));
        let pins = Arc::new(MemoryPinStore::default());
        let error = verify_invitation(&wrong, pins.clone(), value)
            .await
            .err()
            .unwrap();
        https.abort();
        assert_eq!(error.code, "invitation_mismatch");
        assert!(pins.policy(&address.id().unwrap()).unwrap().is_none());
    }

    async fn assert_rotation_before_join(
        data_dir: &std::path::Path,
        identity: &ss_server::tls::Identity,
        input: ProbeInput,
    ) {
        let device = tempfile::tempdir().unwrap();
        let state = AppState::open(device.path()).unwrap();
        let original = identity.fingerprint_text();
        invitation_probe(&input, state.pins.clone(), &original)
            .await
            .unwrap();
        let replacement = ss_server::tls::rotate_self_signed(data_dir).await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            while identity.fingerprint_text() != replacement {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .unwrap();
        // Even a saved-session sign-in must check the link before using a token.
        let id = ServerId::new(&input.host, input.port).unwrap();
        let request = crate::types::ConnectInput {
            server_password: None,
            remember_password: None,
            host: input.host,
            port: input.port,
            https_port: input.https_port,
            mode: "saved".into(),
            username: String::new(),
            invite_code: String::new(),
            invitation_identity: Some(original),
            profile_id: None,
            remember_revision: None,
            default_revision: None,
            startup: None,
        };
        let error = crate::commands::connect_client(&state, request)
            .await
            .err()
            .unwrap();
        assert_eq!(error.code, "invitation_mismatch");
        assert!(state.pins.policy(&id).unwrap().is_none());
    }

    #[test]
    fn legacy_metadata_and_unknown_capabilities_are_compatible() {
        let mut value = serde_json::json!({
            "name":"Friends", "fingerprint":"ab".repeat(32), "registrationMode":"invite", "serverPasswordRequired":false, "version":"old"
        });
        let legacy: Metadata = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(legacy.capabilities, Vec::<String>::new());
        assert!(legacy.icon_url.is_none());
        assert_eq!(legacy.registration_mode, "invite");
        value["capabilities"] = serde_json::json!(["future", "profileSignIn", "profileSync"]);
        let current: Metadata = serde_json::from_value(value).unwrap();
        assert_eq!(
            recognized_capabilities(current.capabilities),
            ["profileSignIn", "profileSync"]
        );
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one end-to-end scenario against a real server"
    )]
    #[tokio::test]
    async fn discovery_requires_explicit_trust_then_registration_and_saved_login_work() {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            ss_server::db::Pool::open(dir.path().join("test.db"))
                .await
                .unwrap(),
        );
        let invite = ss_server::auth::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let identity = ss_server::tls::prepare(&ss_server::config::Config::default(), dir.path())
            .await
            .unwrap();
        let endpoint = ss_net::server::Endpoint::bind_resolver(
            "127.0.0.1:0".parse().unwrap(),
            identity.resolver(),
        )
        .unwrap();
        let server = Arc::new(
            ss_server::connection::Server::open(pool.clone())
                .await
                .unwrap(),
        );
        let quic = tokio::spawn(server.clone().run(endpoint.clone()));
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let input = ProbeInput {
            host: "127.0.0.1".into(),
            port: endpoint.local_addr().unwrap().port(),
            https_port: tcp.local_addr().unwrap().port(),
        };
        let https = tokio::spawn(ss_server::http::hardening::serve_tls(
            tcp,
            ss_server::http::info::router(pool.clone(), identity.fingerprint_slot())
                .merge(server.public_routes()),
            identity.https_config(),
            std::future::pending(),
        ));
        let pins = Arc::new(JsonPinStore::open(dir.path().join("pins.json")).unwrap());
        let id = ServerId::new(&input.host, input.port).unwrap();
        let found = probe(input.clone(), pins.clone()).await.unwrap();
        assert!(!found.trusted);
        assert!(!found.has_public_icon);
        assert_eq!(
            public_server_icon(&input, &*pins).await.unwrap_err().code,
            "untrusted"
        );
        assert_eq!(found.registration_mode, "invite");
        assert_eq!(found.capabilities, ["profileSignIn", "linkedDeviceSignIn"]);
        assert!(
            pins.get(&id).unwrap().is_none(),
            "discovery must not persist trust"
        );
        let address = ServerAddr {
            host: input.host.clone(),
            port: input.port,
            https_port: input.https_port,
        };
        assert_invitation_checks(&input, &address, &found.fingerprint).await;
        assert_wrong_https_peer(&address, &found.fingerprint, pool).await;
        let storage = Arc::new(DesktopStorage::open(dir.path().join("sessions.json")).unwrap());
        let rejected = Client::connect_with_storage(
            address.clone(),
            crate::test_support::member(&address, "owner", ""),
            pins.clone(),
            storage.clone(),
        )
        .await;
        assert!(matches!(
            rejected,
            Err(ss_client_core::Error::Network(
                ss_net::Error::Untrusted { .. }
            ))
        ));
        pins.set(&id, Fingerprint::try_from(found.fingerprint).unwrap())
            .unwrap();
        assert!(probe(input.clone(), pins.clone()).await.unwrap().trusted);
        let old_policy = pins.policy(&id).unwrap();
        assert!(
            checked_probe(input.clone(), pins.clone(), Check::MigrateToPublic)
                .await
                .is_err()
        );
        assert_eq!(
            pins.policy(&id).unwrap(),
            old_policy,
            "failed public validation must preserve explicit trust"
        );

        // A fresh installation can retry a rejected code. The first attempt
        // must not trust the server or persist a session.
        let guest = tempfile::tempdir().unwrap();
        let state = AppState::open(guest.path()).unwrap();
        let supplied_identity = identity.fingerprint_text();
        let attempt = |code: &str| {
            crate::commands::sign_in(
                &state,
                address.clone(),
                crate::test_support::member(&address, "owner", code),
                storage.clone(),
                Some(&supplied_identity),
            )
        };
        let refused = attempt("invalid").await.err().unwrap();
        assert_eq!(refused.code, "server_4");
        assert_eq!(state.pins.policy(&id).unwrap(), None);
        assert_eq!(storage.session(&id).unwrap(), None);

        let client = attempt(&invite).await.unwrap();
        assert_eq!(state.pins.policy(&id).unwrap(), old_policy);
        assert_native_logo(&client, &input, &*state.pins).await;
        client.close().await;
        let reopened = Arc::new(DesktopStorage::open(dir.path().join("sessions.json")).unwrap());
        let client = Client::connect_with_storage(
            address.clone(),
            Credentials::Saved,
            pins.clone(),
            reopened.clone(),
        )
        .await
        .unwrap();
        // Removing a connected server logs its session out on the server.
        let token = reopened.session(&id).unwrap().unwrap();
        sign_out(
            Some(Arc::new(client)),
            address.clone(),
            Some(token.clone()),
            pins.clone(),
        )
        .await;
        assert_rejected(&address, &token, pins.clone()).await;
        // A disconnected one is logged out with the saved token.
        let client = Client::connect_with_storage(
            address.clone(),
            crate::test_support::member(&address, "owner", ""),
            pins.clone(),
            reopened.clone(),
        )
        .await
        .unwrap();
        client.close().await;
        let token = reopened.session(&id).unwrap().unwrap();
        sign_out(None, address.clone(), Some(token.clone()), pins.clone()).await;
        assert_rejected(&address, &token, pins.clone()).await;
        let old = Fingerprint::try_from("ab".repeat(32)).unwrap();
        pins.set(&id, old).unwrap();
        assert!(public_server_icon(&input, &*pins).await.is_err());
        let changed = probe(input.clone(), pins.clone()).await.unwrap();
        assert!(!changed.trusted);
        assert_eq!(changed.previous_fingerprint, Some(old.to_string()));
        assert_eq!(
            pins.get(&id).unwrap(),
            Some(old),
            "probe must not replace trust"
        );
        assert_rotation_before_join(dir.path(), &identity, input).await;
        quic.abort();
        https.abort();
        endpoint.close(0, b"test complete");
    }

    #[test]
    fn a_logo_cannot_unpack_a_huge_colour_profile() {
        use image::{ImageDecoder, ImageEncoder, ImageFormat, codecs::png::PngEncoder};
        let png = |profile: usize| {
            let mut out = Vec::new();
            let mut encoder = PngEncoder::new(&mut out);
            encoder.set_icc_profile(vec![0; profile]).unwrap();
            encoder
                .write_image(&[0; 3], 1, 1, image::ExtendedColorType::Rgb8)
                .unwrap();
            out
        };
        let huge = png(64 * 1024 * 1024);
        assert!(huge.len() < super::MAX_ICON);
        let mut opened = super::logo(&huge, ImageFormat::Png).unwrap();
        assert_eq!(opened.dimensions(), (1, 1));
        assert_eq!(opened.icc_profile().unwrap(), None);
        // An ordinary one is kept, so the limit is what left the other out.
        let small = png(512 * 1024);
        let mut opened = super::logo(&small, ImageFormat::Png).unwrap();
        assert_eq!(opened.icc_profile().unwrap().unwrap().len(), 512 * 1024);
        assert!(super::logo(&small, ImageFormat::Jpeg).is_none());
    }

    async fn assert_native_logo(client: &Client, input: &ProbeInput, pins: &dyn PinStore) {
        let mut source = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(2, 2)
            .write_to(&mut source, image::ImageFormat::Png)
            .unwrap();
        let png = source.into_inner();
        let icon = client.upload_server_icon(png.clone()).await.unwrap();
        let mut settings = client.server_settings().await.unwrap().settings;
        settings.icon_id = Some(icon);
        settings.public_icon = true;
        client.save_server_settings(&settings).await.unwrap();
        let logo = public_server_icon(input, pins).await.unwrap();
        assert_eq!(
            logo.strip_prefix("data:image/png;base64,"),
            Some(
                base64::engine::general_purpose::STANDARD
                    .encode(png)
                    .as_str()
            )
        );
    }

    async fn assert_rejected(address: &ServerAddr, token: &str, pins: Arc<JsonPinStore>) {
        let reused =
            Client::connect(address.clone(), Credentials::Session(token.into()), pins).await;
        assert!(
            matches!(
                reused,
                Err(ss_client_core::Error::Server { code, .. })
                    if code == i32::from(v1::ErrorCode::Unauthenticated)
            ),
            "a signed-out token still works"
        );
    }
}
