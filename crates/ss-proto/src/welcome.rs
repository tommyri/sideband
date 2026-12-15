//! Authenticated Welcome page JSON. The control stream carries only invalidation.
use crate::v1::{SettingsChange, SettingsFieldChange};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The four supported Welcome accents.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Accent {
    #[default]
    Mint,
    Lilac,
    Sky,
    Sand,
}

/// A published raster attachment and its description.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Cover {
    pub id: String,
    pub alt: String,
}

/// An external link opened only by explicit member action.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub label: String,
    pub url: String,
}

/// Announcement attribution is derived from the last edit on the server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Announcement {
    pub title: String,
    pub body: String,
}

/// Additional sections have stable IDs independent of their display order.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Section {
    Text {
        body: String,
    },
    Event {
        title: String,
        description: String,
        #[serde(rename = "startsAtMs")]
        starts_at_ms: i64,
        zone: String,
    },
    Resources {
        buttons: Vec<Resource>,
    },
}

/// Required built-in positions. Each may have empty content.
pub const BUILTINS: [&str; 3] = ["introduction", "announcement", "shortcuts"];

/// Editable page. Only shortcuts the viewer can open are sent.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub accent: Accent,
    pub greeting: String,
    pub cover: Option<Cover>,
    pub announcement: Option<Announcement>,
    pub shortcuts: Vec<String>,
    pub sections: BTreeMap<String, Section>,
    pub order: Vec<String>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            accent: Accent::Mint,
            greeting: String::new(),
            cover: None,
            announcement: None,
            shortcuts: vec![],
            sections: BTreeMap::new(),
            order: BUILTINS.map(String::from).into(),
        }
    }
}

/// Publish and reset both require the revision observed by the editor.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Update {
    Publish { revision: String, page: Page },
    Reset { revision: String },
}

/// A single consistent read. Only managers receive edit history.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub revision: String,
    pub page: Page,
    pub author: Option<String>,
    pub cover_filename: Option<String>,
    pub cover_mime: Option<String>,
    pub change: Option<SettingsChange>,
    pub field_changes: Vec<SettingsFieldChange>,
}
