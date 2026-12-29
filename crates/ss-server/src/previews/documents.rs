//! Shared documents on Google Drive, Dropbox, Notion and Figma.
//!
//! Each describes a public document without an account. A private, deleted or
//! expired one answers with an error, a sign-in page or the site's own words,
//! and gets no card. Nothing here signs in or asks for access. The key of a
//! share stays in the link: it is never part of a card's text.

use reqwest::Url;

use super::{files, parse::Card};

/// Says what kind of document it is, and drops what the site says about
/// itself.
pub(super) fn apply(card: &mut Card, url: &Url) {
    let host = url.host_str().unwrap_or_default();
    let mut path = url.path_segments().into_iter().flatten();
    let first = path.next().unwrap_or_default();
    match host {
        "docs.google.com" => {
            // An organisation's own link starts with `/a/example.com`.
            let kind = if first == "a" {
                path.nth(1)
            } else {
                Some(first)
            };
            if let Some(about) = kind.and_then(google) {
                describe(card, about);
            }
        }
        "drive.google.com" => {
            let folder = url.path().contains("/folders/");
            // "Plans – Google Drive", in the language of the server's country.
            card.title = card.title.take().map(|title| {
                [" – Google ", " - Google "]
                    .iter()
                    .find_map(|mark| title.rsplit_once(mark))
                    .map_or(title.clone(), |(name, _)| name.to_owned())
            });
            if folder {
                describe(card, "Folder");
            } else {
                file(card);
            }
        }
        "www.dropbox.com" | "dropbox.com" => dropbox(card, url),
        "www.figma.com" | "figma.com" => {
            if let Some(about) = figma(first) {
                describe(card, about);
            }
            // Without a name it says nothing about the design.
            card.title = card.title.take().filter(|title| title != "Figma");
            card.description = None;
        }
        _ if host.ends_with(".notion.site")
            || matches!(host, "www.notion.so" | "notion.so" | "app.notion.com") =>
        {
            // Pages are drawn by a script. A server gets the same words for
            // one that is public, private or gone.
            card.title = card
                .title
                .take()
                .filter(|title| title != "Notion" && !title.starts_with("Notion | "));
        }
        _ => {}
    }
}

fn describe(card: &mut Card, about: &str) {
    card.details.kind = Some("document".into());
    card.details.facts = vec![about.to_owned()];
}

/// A shared file, which the ending of its name tells most about.
fn file(card: &mut Card) {
    let known = card.title.as_deref().and_then(files::named);
    describe(card, known.map_or("File", |(_, about)| about));
    if let Some((format, _)) = known
        && card.image.is_none()
    {
        // The same card as for any other link to a file.
        card.details.kind = Some("file".into());
        card.details.format = Some(format.into());
    }
}

fn google(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "document" => "Document",
        "spreadsheets" => "Spreadsheet",
        "presentation" => "Presentation",
        "forms" => "Form",
        "drawings" => "Drawing",
        _ => return None,
    })
}

fn dropbox(card: &mut Card, url: &Url) {
    let path = url.path();
    let folder = ["/scl/fo/", "/sh/"].iter().any(|at| path.starts_with(at));
    let shared = ["/scl/fi/", "/s/"].iter().any(|at| path.starts_with(at));
    if !folder && !shared {
        return;
    }
    // "Dropbox - File Deleted - Simplify your life" and other notices.
    card.title = card
        .title
        .take()
        .filter(|title| title != "Dropbox" && !title.starts_with("Dropbox - "));
    card.description = None;
    if folder {
        describe(card, "Folder");
        // A drawing of a folder.
        card.image = None;
        card.alternates.clear();
    } else {
        file(card);
    }
}

fn figma(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "design" | "file" => "Design",
        "board" => "Whiteboard",
        "slides" | "deck" => "Presentation",
        "proto" => "Prototype",
        "site" => "Website",
        _ => return None,
    })
}

/// The public address of a Figma design, without its share token.
pub(super) fn figma_design(host: &str, segments: &[&str]) -> Option<String> {
    let [kind, key, ..] = segments else {
        return None;
    };
    figma(kind)?;
    (host == "figma.com" && key.len() == 22 && key.bytes().all(|c| c.is_ascii_alphanumeric()))
        .then(|| format!("https://www.figma.com/{kind}/{key}"))
}

/// Where these sites send a visitor who has to sign in first.
pub(super) fn signs_in(host: &str) -> bool {
    matches!(
        host,
        "accounts.google.com" | "login.live.com" | "login.microsoftonline.com"
    )
}

/// Whether `to` is where `from` keeps its files. Its name is of no use to a
/// reader, and can be made for a single visit.
pub(super) fn stores(from: &str, to: &str) -> bool {
    match from {
        "dropbox.com" => to.ends_with(".dropboxusercontent.com"),
        "drive.google.com" | "docs.google.com" => to.ends_with(".googleusercontent.com"),
        _ => false,
    }
}

/// The address of a picture as readers get it. Dropbox repeats the key of the
/// share there, and only the server needs it.
pub(crate) fn without_key(image: String) -> String {
    match Url::parse(&image) {
        Ok(mut url) if url.host_str() == Some("www.dropbox.com") => {
            url.set_query(None);
            url.into()
        }
        _ => image,
    }
}
