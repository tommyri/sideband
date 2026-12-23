//! An app is one file: what it declares, its code and source, signed by its author.
use crate::rules::{Kept, When};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const MAX_FILE: usize = 4 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub project: String,
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub data: BTreeMap<String, Kept>,
    #[serde(default)]
    pub round: Option<Rounds>,
    #[serde(default)]
    pub on: Vec<Happens>,
    #[serde(default)]
    pub commands: BTreeMap<String, Command>,
    #[serde(default)]
    pub views: Vec<String>,
    /// It wants to write messages in a channel.
    #[serde(default)]
    pub posts: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Rounds {
    pub every: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub number: i64,
    #[serde(default)]
    pub on: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Happens {
    pub when: When,
    #[serde(default)]
    pub post: Option<serde_json::Value>,
    #[serde(default)]
    pub card: bool,
    #[serde(default)]
    pub set: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "unlessEmpty")]
    pub unless_empty: Option<String>,
    #[serde(default, rename = "newRound")]
    pub new_round: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Command {
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub takes: String,
}

#[derive(Serialize, Deserialize)]
struct Outer {
    sideband: u32,
    /// The exact text that was signed.
    app: String,
    key: String,
    signature: String,
}
#[derive(Deserialize)]
struct Inner {
    manifest: Manifest,
    code: String,
    #[serde(default)]
    source: BTreeMap<String, String>,
}
#[derive(Clone)]
pub struct Package {
    pub id: String,
    pub key: String,
    pub manifest: Manifest,
    pub code: String,
    pub source: BTreeMap<String, String>,
}
impl Package {
    /// Read a file and check who signed it.
    pub fn open(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_FILE {
            return Err("This app is larger than 4 MB.".into());
        }
        let outer: Outer =
            serde_json::from_slice(bytes).map_err(|_| "This isn't a Sideband app file.")?;
        if outer.sideband != 1 {
            return Err("This app was made for a newer Sideband.".into());
        }
        let key = STANDARD.decode(&outer.key).map_err(|_| "The author's key is damaged.")?;
        let signature = STANDARD
            .decode(&outer.signature)
            .map_err(|_| "The author's signature is damaged.")?;
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &key)
            .verify(outer.app.as_bytes(), &signature)
            .map_err(|_| "This file was changed after its author signed it.")?;
        let inner: Inner =
            serde_json::from_str(&outer.app).map_err(|e| format!("This app can't be read: {e}"))?;
        check(&inner.manifest)?;
        let mut hash = Sha256::new();
        hash.update(&key);
        hash.update(inner.manifest.project.as_bytes());
        let id: String = hash.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect();
        Ok(Self { id, key: outer.key, manifest: inner.manifest, code: inner.code, source: inner.source })
    }
    /// What the app can do, in plain words, for whoever installs it.
    pub fn asks(&self) -> Vec<String> {
        let m = &self.manifest;
        let mut asks = Vec::new();
        let kept: Vec<_> = m.data.iter().filter(|(_, k)| k.kind != "personal").collect();
        if !kept.is_empty() {
            let names: Vec<_> = kept.iter().map(|(n, _)| n.as_str()).collect();
            asks.push(format!("Keep shared data on this server: {}", names.join(", ")));
        }
        if kept.iter().any(|(_, k)| k.rules.hides()) {
            asks.push("Hide some of it until its own rules open it. Not even moderators can look early".into());
        }
        if m.posts {
            asks.push("Write messages in one channel you choose".into());
        }
        if !m.commands.is_empty() {
            let names: Vec<_> = m.commands.keys().map(|c| format!("/{c}")).collect();
            asks.push(format!("Add {}", names.join(", ")));
        }
        asks
    }
}
fn check(m: &Manifest) -> Result<(), String> {
    let name = m.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err("An app needs a name of 1 to 40 characters.".into());
    }
    if m.data.len() > 30 || m.on.len() > 20 || m.commands.len() > 20 {
        return Err("This app declares too much.".into());
    }
    for (key, kept) in &m.data {
        kept.check(key, m)?;
    }
    for c in m.commands.keys() {
        if c.is_empty() || c.len() > 24 || !c.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(format!("The command “{c}” can only have small letters, numbers and -."));
        }
    }
    if let Some(r) = &m.round {
        if !matches!(r.every.as_str(), "day" | "manual") {
            return Err("A round is every 'day' or 'manual'.".into());
        }
        if r.every == "day" && !r.on.is_empty() && chrono::NaiveDate::parse_from_str(&r.on, "%Y-%m-%d").is_err() {
            return Err("round.on must be a date such as 2026-12-22.".into());
        }
    }
    for h in &m.on {
        h.when.check(m)?;
        for key in h.set.keys().chain(h.unless_empty.iter()) {
            if !m.data.contains_key(key) {
                return Err(format!("on: there is no data called “{key}”."));
            }
        }
        if (h.card || h.post.is_some()) && !m.posts {
            return Err("Add posts: true to the app before it can write in a channel.".into());
        }
    }
    Ok(())
}
