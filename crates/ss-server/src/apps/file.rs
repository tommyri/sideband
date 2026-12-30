//! An app's file (#87, `docs/plan/notes/app-file.md`).
//!
//! The outer part is JSON with the app as one text, the author's key and a
//! signature over exactly that text. The server checks the signature, reads
//! what it needs to keep the app's rules, and passes the file on unchanged.
//! It never runs the code.

use std::io::Cursor;

use base64::{Engine, engine::general_purpose::STANDARD};
use image::ImageFormat;
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use ss_core::Id;

use super::rules::{self, Rules};
use crate::image_header::ImageHeader;

/// Largest file, in bytes.
pub(crate) const MAX_FILE: usize = 4 * 1024 * 1024;
/// The newest kind of file this version reads.
const KIND: u64 = 1;
/// Stands before the text that is signed, so a signature made for something
/// else never fits an app.
const SIGNED: &[u8] = b"sideband-app-1\n";
const MAX_CODE: usize = 2 * 1024 * 1024;
const MAX_SOURCES: usize = 200;
const MAX_AUTHOR: usize = 50;
const MAX_NAME_ID: usize = 64;
/// Largest icon and picture: bytes, and pixels on a side.
const ICON: (usize, u32) = (256 * 1024, 512);
const PICTURE: (usize, u32) = (1024 * 1024, 2048);
pub(crate) const PLACES: [&str; 4] = ["line", "card", "beside", "room"];
const PARTS: [&str; 9] = [
    "id", "version", "author", "rules", "places", "icon", "picture", "code", "source",
];

/// Why a file can't be used. Nothing has changed then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    /// For the desktop, which has its own words for each.
    pub code: &'static str,
    /// What is wrong, for the author.
    pub text: String,
    /// The app here that it is about.
    pub app: Option<Id>,
}

impl Problem {
    pub fn new(code: &'static str, text: impl Into<String>) -> Self {
        Self {
            code,
            text: text.into(),
            app: None,
        }
    }

    pub fn about(mut self, app: Id) -> Self {
        self.app = Some(app);
        self
    }
}

/// What the server knows from a file whose signature fits.
#[derive(Debug, Clone)]
pub(crate) struct AppFile {
    /// Who signed it.
    pub key: Vec<u8>,
    /// What the author calls the app in their own list. With the key, it is
    /// the same app on every server.
    pub name_id: String,
    pub version: String,
    pub author: String,
    pub places: Vec<String>,
    /// The plain part, as it is saved.
    pub plain: String,
    pub rules: Rules,
    /// SHA-256 of the whole file.
    pub hash: Vec<u8>,
}

#[derive(Deserialize)]
struct Kind {
    sideband: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Outer {
    #[serde(rename = "sideband")]
    _kind: u64,
    app: String,
    key: String,
    signature: String,
}

/// Reads a file and checks all of it.
pub(crate) fn read(file: &[u8]) -> Result<AppFile, Problem> {
    let not_an_app = || Problem::new("not_an_app", "this isn't a Sideband app");
    let newer = |text: String| Problem::new("newer", text);
    if file.len() > MAX_FILE {
        return Err(Problem::new("too_large", "the file is larger than 4 MB"));
    }
    let kind: Kind = serde_json::from_slice(file).map_err(|_| not_an_app())?;
    if kind.sideband > KIND {
        return Err(newer("the file is a newer kind".into()));
    }
    let outer: Outer = serde_json::from_slice(file).map_err(|_| not_an_app())?;
    let changed = || Problem::new("changed", "the signature doesn't fit what is in the file");
    let key = STANDARD.decode(&outer.key).map_err(|_| changed())?;
    let signature = STANDARD.decode(&outer.signature).map_err(|_| changed())?;
    let signed = [SIGNED, outer.app.as_bytes()].concat();
    UnparsedPublicKey::new(&ED25519, &key)
        .verify(&signed, &signature)
        .map_err(|_| changed())?;

    let app: Map<String, Value> =
        serde_json::from_str(&outer.app).map_err(|_| mistake("the app must be a JSON object"))?;
    if let Some(name) = app.keys().find(|name| !PARTS.contains(&name.as_str())) {
        return Err(newer(format!("{name} isn't known here")));
    }
    let plain = app.get("rules").map(Value::to_string).unwrap_or_default();
    let format = app.get("rules").and_then(|rules| rules["format"].as_u64());
    if format.is_some_and(|format| format > 1) {
        return Err(newer("the rules have a newer format".into()));
    }
    let rules = rules::parse(&plain).map_err(|error| {
        if error.contains(rules::UNKNOWN_PART) {
            newer(error)
        } else {
            mistake(error)
        }
    })?;
    let author = crate::text::name(text(&app, "author")?, MAX_AUTHOR)
        .map_err(|_| mistake("author: must be a name of 1 to 50 characters"))?;
    if !(1..=MAX_CODE).contains(&text(&app, "code")?.len()) {
        return Err(mistake("code: must be 1 byte to 2 MB"));
    }
    source(&app)?;
    image(&app, "icon", ICON)?;
    image(&app, "picture", PICTURE)?;
    let places = places(&app)?;
    if rules.post.is_some() && !places.iter().any(|place| place == "card") {
        return Err(mistake(
            "places: must have card, because the app shows as one in its post",
        ));
    }
    Ok(AppFile {
        name_id: name_id(text(&app, "id")?)?,
        version: version(text(&app, "version")?)?,
        author,
        places,
        plain,
        rules,
        key,
        hash: Sha256::digest(file).to_vec(),
    })
}

fn mistake(text: impl Into<String>) -> Problem {
    Problem::new("mistake", text)
}

fn text<'a>(app: &'a Map<String, Value>, name: &str) -> Result<&'a str, Problem> {
    app.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| mistake(format!("{name}: must be a text")))
}

fn name_id(id: &str) -> Result<String, Problem> {
    let fits = (1..=MAX_NAME_ID).contains(&id.len())
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    fits.then(|| id.to_owned())
        .ok_or_else(|| mistake("id: must be 1 to 64 small letters, digits and hyphens"))
}

/// One to three numbers with dots between them.
fn version(version: &str) -> Result<String, Problem> {
    let numbers: Vec<&str> = version.split('.').collect();
    let fits = numbers.len() <= 3
        && numbers.iter().all(|number| {
            (1..=5).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit())
        });
    fits.then(|| version.to_owned())
        .ok_or_else(|| mistake("version: must be numbers with dots, such as 1.0"))
}

fn places(app: &Map<String, Value>) -> Result<Vec<String>, Problem> {
    let wrong = || mistake(format!("places: must be some of {}", PLACES.join(", ")));
    let places = app
        .get("places")
        .and_then(Value::as_array)
        .ok_or_else(wrong)?;
    let mut found = Vec::new();
    for place in places {
        let place = place.as_str().ok_or_else(wrong)?;
        if !PLACES.contains(&place) || found.iter().any(|other| other == place) {
            return Err(wrong());
        }
        found.push(place.to_owned());
    }
    if found.is_empty() {
        return Err(wrong());
    }
    Ok(found)
}

/// The code as the author wrote it, for reading and remixing.
fn source(app: &Map<String, Value>) -> Result<(), Problem> {
    let fits = match app.get("source") {
        None => true,
        Some(Value::Object(files)) => {
            files.len() <= MAX_SOURCES
                && files
                    .iter()
                    .all(|(path, text)| (1..=200).contains(&path.len()) && text.is_string())
        }
        Some(_) => false,
    };
    fits.then_some(())
        .ok_or_else(|| mistake("source: must be at most 200 files with text"))
}

fn image(app: &Map<String, Value>, name: &str, (bytes, side): (usize, u32)) -> Result<(), Problem> {
    let Some(image) = app.get(name) else {
        return Ok(());
    };
    let wrong = || {
        mistake(format!(
            "{name}: must be a PNG, JPEG or WebP of at most {} KB and {side} pixels on a side",
            bytes / 1024
        ))
    };
    let image = image
        .as_str()
        .and_then(|image| STANDARD.decode(image).ok())
        .filter(|image| image.len() <= bytes)
        .ok_or_else(wrong)?;
    let format = image::guess_format(&image)
        .ok()
        .filter(|format| {
            matches!(
                format,
                ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
            )
        })
        .ok_or_else(wrong)?;
    ImageHeader::read_as(Cursor::new(&image), format)
        .filter(|header| header.width <= side && header.height <= side)
        .map(|_| ())
        .ok_or_else(wrong)
}
