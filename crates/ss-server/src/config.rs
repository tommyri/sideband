//! `config.toml` in the data directory.
//!
//! The file is created with comments on first use. A key that is not in the
//! template is an error, so a typo does not silently do nothing. Environment
//! variables override individual fields and ignore unrelated `SS_*` names.

use std::{
    fs,
    net::SocketAddr,
    path::{Path, PathBuf},
};

use figment::{
    Figment,
    providers::{Format, Serialized, Toml},
};
use serde::{Deserialize, Serialize};

/// Comments written the first time the data directory is prepared.
pub const TEMPLATE: &str = r#"# Sideband. SS_SERVER_NAME, SS_BIND_QUIC, SS_BIND_HTTP, SS_PUBLIC_HOST,
# SS_TLS_MODE, SS_TLS_CERT, SS_TLS_KEY, SS_ACME_EMAIL, SS_ACME_DIRECTORY,
# SS_TLS_CHALLENGE, SS_HTTP_REDIRECT, SS_UPLOAD_MAX_BYTES, SS_LINK_PREVIEWS,
# SS_LINK_PREVIEW_ALLOW, SS_LINK_PREVIEW_DENY, SS_LINK_PREVIEW_NOSTR_RELAYS,
# SS_LINK_PREVIEW_NOSTR_DISCOVERY, SS_LINK_PREVIEW_IMAGE_CACHE_BYTES,
# SS_INTERNAL_BIND, and SS_LOG_JSON
# override this file.

[server]
name = "Sideband"
# QUIC on UDP and HTTPS on TCP. Clients use the QUIC port for HTTPS too unless
# told otherwise, so keep both on one port number.
bind_quic = "0.0.0.0:443"
bind_http = "0.0.0.0:443"
public_host = "localhost"

[tls]
# self-signed, acme, or files.
mode = "self-signed"
# files mode. PEM, leaf certificate first. Relative paths stay in the data directory.
cert_path = ""
key_path = ""
# acme mode. public_host must be a DNS name Let's Encrypt can reach.
acme_email = ""
acme_directory = "https://acme-v02.api.letsencrypt.org/directory"
# http-01 or tls-alpn-01.
challenge = "http-01"
# Compatibility setting. HTTP-01 now always binds TCP 80 and redirects other paths.
http_redirect = false

[limits]
upload_max_bytes = 26214400
# Ceilings for the custom emoji limits. Members with MANAGE_EMOJI choose the
# limits in the app, from 1 up to these. The image ceiling never exceeds
# upload_max_bytes.
emoji_image_bytes = 524288
emoji_frames = 100
emoji_count = 5000
emoji_adds_per_10_minutes = 100
# Ceilings for the reaction limits. Members with MANAGE_SERVER choose the
# limits in the app, from 1 up to these. At most 100 and 50.
reaction_emoji_per_message = 100
reaction_per_member = 50

[previews]
enabled = true
allow = ""
deny = ""
# Up to eight public WSS relays. Set [] to disable all relay lookups.
nostr_relays = ["wss://nos.lol", "wss://relay.damus.io", "wss://relay.primal.net"]
# On a miss, also try public write relays from the author's signed NIP-65 list.
# Set false to restrict lookups to nostr_relays.
nostr_discovery = true
# The most disk space for preview images, in <data dir>/thumbnails. They are
# kept for 24 hours. Set 0 to keep them in memory only.
image_cache_bytes = 134217728

[internal]
bind = "127.0.0.1:9101"

[logging]
json = false
"#;

const ROOT_KEYS: &[&str] = &["server", "tls", "limits", "previews", "internal", "logging"];
const SERVER_KEYS: &[&str] = &["name", "bind_quic", "bind_http", "public_host"];
/// Let's Encrypt production directory. An empty `acme_directory` means this URL.
pub const ACME_DIRECTORY: &str = "https://acme-v02.api.letsencrypt.org/directory";

const TLS_KEYS: &[&str] = &[
    "mode",
    "cert_path",
    "key_path",
    "acme_email",
    "acme_directory",
    "challenge",
    "http_redirect",
];
const LIMIT_KEYS: &[&str] = &[
    "upload_max_bytes",
    "emoji_image_bytes",
    "emoji_frames",
    "emoji_count",
    "emoji_adds_per_10_minutes",
    "reaction_emoji_per_message",
    "reaction_per_member",
];
const PREVIEW_KEYS: &[&str] = &[
    "enabled",
    "allow",
    "deny",
    "nostr_relay",
    "nostr_relays",
    "nostr_discovery",
    "image_cache_bytes",
];
const INTERNAL_KEYS: &[&str] = &["bind"];
const LOGGING_KEYS: &[&str] = &["json"];

/// How the process loads its certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TlsMode {
    /// Generate or reuse `tls/identity.json`.
    SelfSigned,
    /// Order a certificate for `public_host`.
    Acme,
    /// PEM files supplied by the operator.
    Files,
}

/// How an ACME server proves control of `public_host`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AcmeChallenge {
    /// `/.well-known/acme-challenge/` on a dedicated TCP 80 listener.
    #[default]
    #[serde(rename = "http-01")]
    Http01,
    /// TCP on the QUIC port, ALPN `acme-tls/1`.
    #[serde(rename = "tls-alpn-01")]
    TlsAlpn01,
}

impl TlsMode {
    fn parse(value: &str) -> Result<Self, Error> {
        match value.trim() {
            "self-signed" => Ok(Self::SelfSigned),
            "acme" => Ok(Self::Acme),
            "files" => Ok(Self::Files),
            _ => Err(Error::Invalid(
                "SS_TLS_MODE must be self-signed, acme, or files",
            )),
        }
    }
}

impl AcmeChallenge {
    fn parse(value: &str) -> Result<Self, Error> {
        match value.trim() {
            "http-01" => Ok(Self::Http01),
            "tls-alpn-01" => Ok(Self::TlsAlpn01),
            _ => Err(Error::Invalid(
                "SS_TLS_CHALLENGE must be http-01 or tls-alpn-01",
            )),
        }
    }
}

/// One process configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// Name, bind addresses, and the host clients should use.
    pub server: ServerConfig,
    /// Certificate source.
    pub tls: TlsConfig,
    /// Upload cap.
    pub limits: LimitsConfig,
    /// Link preview settings copied into the database at startup.
    pub previews: PreviewsConfig,
    /// Loopback listener for health and metrics.
    pub internal: InternalConfig,
    /// Log shape.
    pub logging: LoggingConfig,
}

/// `[server]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ServerConfig {
    /// Shown in `Welcome`.
    pub name: String,
    /// QUIC UDP address.
    pub bind_quic: SocketAddr,
    /// Public HTTPS (TCP) address for history, uploads, and webhooks. Clients
    /// assume the QUIC port number unless told another, so the default is the
    /// same port as `bind_quic`.
    pub bind_http: SocketAddr,
    /// Host name operators tell clients. ACME orders a certificate for this name.
    pub public_host: String,
}

/// `[tls]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TlsConfig {
    /// `self-signed`, `acme`, or `files`.
    pub mode: TlsMode,
    /// PEM certificate chain for `files` mode. Leaf first.
    pub cert_path: String,
    /// PEM private key for `files` mode.
    pub key_path: String,
    /// Account contact for `acme` mode.
    pub acme_email: String,
    /// ACME directory URL. Empty selects Let's Encrypt production.
    pub acme_directory: String,
    /// HTTP-01 or TLS-ALPN-01.
    pub challenge: AcmeChallenge,
    /// Also bind TCP port 80 for the HTTP-01 challenge and redirect other paths.
    pub http_redirect: bool,
}

/// `[limits]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LimitsConfig {
    /// Largest accepted upload, in bytes.
    pub upload_max_bytes: u64,
    /// Ceiling for the custom emoji image size, in bytes. Capped at
    /// `upload_max_bytes` when used.
    pub emoji_image_bytes: u64,
    /// Ceiling for the frames in an animated emoji.
    pub emoji_frames: u32,
    /// Ceiling for the number of custom emoji on the server.
    pub emoji_count: u32,
    /// Ceiling for the emoji one member may add in any 10 minutes.
    pub emoji_adds_per_10_minutes: u32,
    /// Ceiling for the different emoji on one message, 1 to 100.
    pub reaction_emoji_per_message: u32,
    /// Ceiling for the reactions one member may add to one message, 1 to 50.
    pub reaction_per_member: u32,
}

impl LimitsConfig {
    /// The emoji ceilings this configuration sets, with the image ceiling
    /// capped at the upload limit.
    #[must_use]
    pub fn emoji_ceilings(&self) -> crate::emoji::Limits {
        crate::emoji::Limits {
            image_bytes: self.emoji_image_bytes.min(self.upload_max_bytes),
            frames: self.emoji_frames,
            emoji: self.emoji_count,
            adds_per_10_minutes: self.emoji_adds_per_10_minutes,
        }
    }

    /// The reaction ceilings this configuration sets.
    #[must_use]
    pub fn reaction_ceilings(&self) -> crate::reactions::Limits {
        crate::reactions::Limits {
            emoji_per_message: self.reaction_emoji_per_message,
            per_member: self.reaction_per_member,
        }
    }
}

/// `[previews]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PreviewsConfig {
    /// Fetch Open Graph cards.
    pub enabled: bool,
    /// Comma-separated host allow list. Empty allows every public host.
    pub allow: String,
    /// Comma-separated host deny list.
    pub deny: String,
    /// Public WSS relays. Empty disables Nostr lookups.
    pub nostr_relays: Vec<String>,
    /// Allow a single hop to an author's signed public write relays.
    pub nostr_discovery: bool,
    /// The most bytes of preview images on disk. 0 keeps them in memory only.
    pub image_cache_bytes: u64,
    /// Accept the original single-relay entry in existing config files.
    #[serde(skip_serializing)]
    nostr_relay: Option<String>,
}

/// `[internal]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct InternalConfig {
    /// `/healthz` and `/metrics`.
    pub bind: SocketAddr,
}

/// `[logging]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
pub struct LoggingConfig {
    /// JSON lines instead of the text format.
    pub json: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            name: "Sideband".to_owned(),
            bind_quic: SocketAddr::from(([0, 0, 0, 0], 443)),
            bind_http: SocketAddr::from(([0, 0, 0, 0], 443)),
            public_host: "localhost".to_owned(),
        }
    }
}

impl Default for TlsConfig {
    fn default() -> Self {
        Self {
            mode: TlsMode::SelfSigned,
            cert_path: String::new(),
            key_path: String::new(),
            acme_email: String::new(),
            acme_directory: ACME_DIRECTORY.to_owned(),
            challenge: AcmeChallenge::Http01,
            http_redirect: false,
        }
    }
}

impl Default for LimitsConfig {
    fn default() -> Self {
        let emoji = crate::emoji::Limits::CEILINGS;
        Self {
            upload_max_bytes: 25 * 1024 * 1024,
            emoji_image_bytes: emoji.image_bytes,
            emoji_frames: emoji.frames,
            emoji_count: emoji.emoji,
            emoji_adds_per_10_minutes: emoji.adds_per_10_minutes,
            reaction_emoji_per_message: crate::reactions::Limits::MAX_CEILINGS.emoji_per_message,
            reaction_per_member: crate::reactions::Limits::MAX_CEILINGS.per_member,
        }
    }
}

impl Default for PreviewsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            allow: String::new(),
            deny: String::new(),
            nostr_relay: None,
            nostr_relays: vec![
                "wss://nos.lol/".into(),
                "wss://relay.damus.io/".into(),
                "wss://relay.primal.net/".into(),
            ],
            nostr_discovery: true,
            image_cache_bytes: 128 * 1024 * 1024,
        }
    }
}

impl Default for InternalConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::from(([127, 0, 0, 1], 9101)),
        }
    }
}

/// A config file or environment value the process should not start with.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file could not be read or written.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// A key is not part of the template.
    #[error("unknown config key `{0}`")]
    Unknown(String),
    /// A value could not be parsed.
    #[error("{0}")]
    Invalid(&'static str),
    /// Figment rejected the document.
    #[error("{0}")]
    Figment(Box<figment::Error>),
    /// The TOML document is not a table.
    #[error("{0}")]
    Toml(#[from] toml::de::Error),
}

/// `$XDG_DATA_HOME/sideband`, or `./data` when that variable is unset. A
/// server from before the rename keeps its folder until the operator moves it.
#[must_use]
pub fn default_data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map_or_else(|| PathBuf::from("./data"), data_dir_under)
}

fn data_dir_under(home: impl Into<PathBuf>) -> PathBuf {
    let home = home.into();
    let (new, old) = (home.join("sideband"), home.join("socialspeak"));
    if !new.exists() && old.is_dir() {
        old
    } else {
        new
    }
}

/// Path of the config file inside a data directory.
#[must_use]
pub fn path_in(data_dir: &Path) -> PathBuf {
    data_dir.join("config.toml")
}

/// Writes [`TEMPLATE`] when the file is absent. Does not overwrite.
pub fn ensure_file(data_dir: &Path) -> Result<PathBuf, Error> {
    fs::create_dir_all(data_dir)?;
    let path = path_in(data_dir);
    if !path.is_file() {
        fs::write(&path, TEMPLATE)?;
    }
    Ok(path)
}

/// Loads `data_dir/config.toml` and applies `SS_*` overrides.
pub fn load(data_dir: &Path) -> Result<Config, Error> {
    let path = path_in(data_dir);
    let text = fs::read_to_string(&path)?;
    parse(&text)
}

/// Parses TOML and applies `SS_*` overrides.
pub fn parse(text: &str) -> Result<Config, Error> {
    reject_unknown(text)?;
    let mut config: Config = Figment::from(Serialized::defaults(Config::default()))
        .merge(Toml::string(text))
        .extract()
        .map_err(|error| Error::Figment(Box::new(error)))?;
    let previews = &mut config.previews;
    if let Some(relay) = previews.nostr_relay.take() {
        // Preserve an explicit opt-out in an existing single-relay config.
        previews.nostr_relays.clear();
        if !relay.is_empty() {
            previews.nostr_relays.push(relay);
        }
    }
    apply_env(&mut config)?;
    let relays = crate::previews::relay_urls(&config.previews.nostr_relays).ok_or(Error::Invalid(
        "previews.nostr_relays accepts up to eight wss:// URLs without credentials, query or fragment",
    ))?;
    config.previews.nostr_relays = relays.into_iter().map(String::from).collect();
    let limits = &config.limits;
    if limits.emoji_image_bytes == 0
        || limits.emoji_frames == 0
        || limits.emoji_count == 0
        || limits.emoji_adds_per_10_minutes == 0
    {
        return Err(Error::Invalid(
            "every emoji ceiling in [limits] must be at least 1",
        ));
    }
    let most = crate::reactions::Limits::MAX_CEILINGS;
    if !(1..=most.emoji_per_message).contains(&limits.reaction_emoji_per_message)
        || !(1..=most.per_member).contains(&limits.reaction_per_member)
    {
        return Err(Error::Invalid(
            "reaction_emoji_per_message must be 1 to 100 and reaction_per_member 1 to 50",
        ));
    }
    Ok(config)
}

fn reject_unknown(text: &str) -> Result<(), Error> {
    let value: toml::Value = toml::from_str(text)?;
    let Some(root) = value.as_table() else {
        return Err(Error::Invalid("config.toml must be a table"));
    };
    for (key, value) in root {
        let allowed = match key.as_str() {
            "server" => SERVER_KEYS,
            "tls" => TLS_KEYS,
            "limits" => LIMIT_KEYS,
            "previews" => PREVIEW_KEYS,
            "internal" => INTERNAL_KEYS,
            "logging" => LOGGING_KEYS,
            other if ROOT_KEYS.contains(&other) => continue,
            other => return Err(Error::Unknown(other.to_owned())),
        };
        let Some(table) = value.as_table() else {
            return Err(Error::Invalid("each config section must be a table"));
        };
        if key == "previews"
            && table.contains_key("nostr_relay")
            && table.contains_key("nostr_relays")
        {
            return Err(Error::Invalid(
                "use only previews.nostr_relays when configuring multiple relays",
            ));
        }
        for child in table.keys() {
            if !allowed.contains(&child.as_str()) {
                return Err(Error::Unknown(format!("{key}.{child}")));
            }
        }
    }
    Ok(())
}

fn apply_env(config: &mut Config) -> Result<(), Error> {
    if let Some(value) = env("SS_SERVER_NAME") {
        config.server.name = value;
    }
    if let Some(value) = env("SS_BIND_QUIC") {
        config.server.bind_quic = parse_addr(&value, "SS_BIND_QUIC")?;
    }
    if let Some(value) = env("SS_BIND_HTTP") {
        config.server.bind_http = parse_addr(&value, "SS_BIND_HTTP")?;
    }
    if let Some(value) = env("SS_PUBLIC_HOST") {
        config.server.public_host = value;
    }
    if let Some(value) = env("SS_TLS_MODE") {
        config.tls.mode = TlsMode::parse(&value)?;
    }
    if let Some(value) = env("SS_TLS_CERT") {
        config.tls.cert_path = value;
    }
    if let Some(value) = env("SS_TLS_KEY") {
        config.tls.key_path = value;
    }
    if let Some(value) = env("SS_ACME_EMAIL") {
        config.tls.acme_email = value;
    }
    if let Some(value) = env("SS_ACME_DIRECTORY") {
        config.tls.acme_directory = value;
    }
    if let Some(value) = env("SS_TLS_CHALLENGE") {
        config.tls.challenge = AcmeChallenge::parse(&value)?;
    }
    if let Some(value) = env("SS_HTTP_REDIRECT") {
        config.tls.http_redirect = matches!(value.as_str(), "1" | "on" | "true");
    }
    if let Some(value) = env("SS_UPLOAD_MAX_BYTES") {
        config.limits.upload_max_bytes = value
            .parse()
            .map_err(|_| Error::Invalid("SS_UPLOAD_MAX_BYTES must be a number"))?;
    }
    if let Some(value) = env("SS_LINK_PREVIEWS") {
        config.previews.enabled = matches!(value.as_str(), "1" | "on" | "true");
    }
    if let Some(value) = env("SS_LINK_PREVIEW_ALLOW") {
        config.previews.allow = value;
    }
    if let Some(value) = env("SS_LINK_PREVIEW_DENY") {
        config.previews.deny = value;
    }
    if let Ok(value) = std::env::var("SS_LINK_PREVIEW_NOSTR_RELAYS") {
        config.previews.nostr_relays = if value.trim().is_empty() {
            Vec::new()
        } else {
            value.split(',').map(|s| s.trim().to_owned()).collect()
        };
    } else if let Some(value) = env("SS_LINK_PREVIEW_NOSTR_RELAY") {
        config.previews.nostr_relays = vec![value];
    }
    if let Some(value) = env("SS_LINK_PREVIEW_NOSTR_DISCOVERY") {
        config.previews.nostr_discovery = matches!(value.as_str(), "1" | "on" | "true");
    }
    if let Some(value) = env("SS_LINK_PREVIEW_IMAGE_CACHE_BYTES") {
        config.previews.image_cache_bytes = value
            .parse()
            .map_err(|_| Error::Invalid("SS_LINK_PREVIEW_IMAGE_CACHE_BYTES must be a number"))?;
    }
    if let Some(value) = env("SS_INTERNAL_BIND") {
        config.internal.bind = parse_addr(&value, "SS_INTERNAL_BIND")?;
    }
    if let Some(value) = env("SS_LOG_JSON") {
        config.logging.json = matches!(value.as_str(), "1" | "true" | "on");
    }
    Ok(())
}

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|value| !value.is_empty())
}

fn parse_addr(value: &str, name: &'static str) -> Result<SocketAddr, Error> {
    value.parse().map_err(|_| match name {
        "SS_BIND_QUIC" => Error::Invalid("SS_BIND_QUIC must be host:port"),
        "SS_BIND_HTTP" => Error::Invalid("SS_BIND_HTTP must be host:port"),
        _ => Error::Invalid("SS_INTERNAL_BIND must be host:port"),
    })
}

#[cfg(test)]
mod tests {
    use super::{ACME_DIRECTORY, AcmeChallenge, TEMPLATE, TlsMode, data_dir_under, parse};

    #[test]
    fn the_default_folder_from_before_the_rename_is_still_used() {
        let home = tempfile::tempdir().unwrap();
        let (new, old) = (
            home.path().join("sideband"),
            home.path().join("socialspeak"),
        );
        assert_eq!(data_dir_under(home.path()), new);
        std::fs::create_dir(&old).unwrap();
        assert_eq!(data_dir_under(home.path()), old);
        std::fs::create_dir(&new).unwrap();
        assert_eq!(data_dir_under(home.path()), new);
    }

    #[test]
    fn the_template_loads_and_a_typo_is_rejected() {
        let config = parse(TEMPLATE).unwrap();
        assert_eq!(config.server.name, "Sideband");
        assert_eq!(config.tls.mode, TlsMode::SelfSigned);
        assert_eq!(config.tls.challenge, AcmeChallenge::Http01);
        assert_eq!(config.tls.acme_directory, ACME_DIRECTORY);
        assert!(!config.tls.http_redirect);
        assert_eq!(config.internal.bind.port(), 9101);
        assert_eq!(config.server.bind_quic.port(), ss_net::DEFAULT_PORT);
        assert_eq!(config.server.bind_http.port(), ss_net::DEFAULT_PORT);
        assert_eq!(
            config,
            parse("").unwrap(),
            "the template states the defaults"
        );
        let typo = TEMPLATE.replace("public_host", "public_hst");
        let error = parse(&typo).unwrap_err();
        assert!(error.to_string().contains("server.public_hst"), "{error}");
    }

    #[test]
    fn nostr_previews_work_by_default_and_respect_explicit_opt_outs() {
        let defaults = parse("").unwrap().previews;
        assert!(defaults.nostr_discovery);
        assert_eq!(
            defaults.nostr_relays,
            [
                "wss://nos.lol/",
                "wss://relay.damus.io/",
                "wss://relay.primal.net/"
            ]
        );
        for disabled in ["nostr_relays = []", "nostr_relay = ''"] {
            let config = parse(&format!("[previews]\n{disabled}")).unwrap();
            assert_eq!(config.previews.nostr_relays, Vec::<String>::new());
        }
        let restricted = parse("[previews]\nnostr_discovery = false").unwrap();
        assert_eq!(restricted.previews.nostr_relays, defaults.nostr_relays);
        assert!(!restricted.previews.nostr_discovery);
        assert!(parse("[previews]\nnostr_relay = 'wss://one.example'\nnostr_relays = []").is_err());
    }

    #[test]
    fn the_image_cache_has_a_limit_and_can_be_turned_off() {
        let bytes = |text: &str| parse(text).map(|config| config.previews.image_cache_bytes);
        assert_eq!(bytes("").unwrap(), 128 * 1024 * 1024);
        assert_eq!(bytes("[previews]\nimage_cache_bytes = 0").unwrap(), 0);
        assert!(bytes("[previews]\nimage_cache_bytes = -1").is_err());
    }

    #[test]
    fn nostr_relays_are_bounded_and_canonical() {
        let config = parse(
            r#"[previews]
nostr_relays = ["wss://ONE.example", "wss://one.example:443/", "wss://two.example/Case"]
nostr_discovery = true"#,
        )
        .unwrap();
        assert_eq!(
            config.previews.nostr_relays,
            ["wss://one.example/", "wss://two.example/Case"]
        );
        assert!(config.previews.nostr_discovery);
        assert!(
            parse(
                r#"[previews]
nostr_relays = ["wss://one.example", "ws://two.example"]"#
            )
            .is_err()
        );
        let many = (0..9)
            .map(|n| format!("'wss://{n}.example'"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(parse(&format!("[previews]\nnostr_relays = [{many}]")).is_err());
        let single = parse("[previews]\nnostr_relay = 'wss://one.example'").unwrap();
        assert_eq!(single.previews.nostr_relays, ["wss://one.example/"]);
    }

    #[test]
    fn emoji_ceilings_default_and_stay_under_the_upload_limit() {
        let config = parse(TEMPLATE).unwrap();
        let ceilings = config.limits.emoji_ceilings();
        assert_eq!(ceilings, crate::emoji::Limits::CEILINGS);
        assert_eq!(
            (ceilings.image_bytes, ceilings.frames, ceilings.emoji),
            (512 * 1024, 100, 5000)
        );
        assert_eq!(ceilings.adds_per_10_minutes, 100);
        let small = parse("[limits]\nupload_max_bytes = 1000\nemoji_image_bytes = 4000\n").unwrap();
        assert_eq!(small.limits.emoji_ceilings().image_bytes, 1000);
        let zero = parse("[limits]\nemoji_frames = 0\n").unwrap_err();
        let reactions = parse("").unwrap().limits.reaction_ceilings();
        assert_eq!(reactions, crate::reactions::Limits::MAX_CEILINGS);
        let lowered = parse("[limits]\nreaction_emoji_per_message = 20\nreaction_per_member = 5\n")
            .unwrap()
            .limits
            .reaction_ceilings();
        assert_eq!((lowered.emoji_per_message, lowered.per_member), (20, 5));
        for refused in [
            "[limits]\nreaction_emoji_per_message = 0\n",
            "[limits]\nreaction_emoji_per_message = 101\n",
            "[limits]\nreaction_per_member = 51\n",
        ] {
            assert!(parse(refused).is_err(), "{refused}");
        }
        assert!(zero.to_string().contains("at least 1"), "{zero}");
    }
}
