//! Research papers on arXiv and behind a DOI.
//!
//! Many publishers turn servers away. The agencies that register DOIs answer
//! for all of them: `doi.org` sends a request for citation data on to
//! Crossref, DataCite or another agency, without a key. That gives the title,
//! authors, journal and date. The publisher's page adds what it has when it
//! is about the same paper.

use std::time::Duration;

use reqwest::Url;
use serde_json::Value;

use super::{
    parse::{Card, TEXT_CHARS, TITLE_CHARS},
    structured,
    text::{clip, same_title, unstyled, visible},
};

/// The answer to ask `doi.org` for.
pub(super) const CITATION: &str = "application/vnd.citationstyles.csl+json";
/// Crossref can take longer to answer than a page may. A miss would be kept
/// for an hour, and a link is only looked up when it is posted.
pub(super) const PATIENCE: Duration = Duration::from_secs(10);
const FACT_CHARS: usize = 60;

/// The page about an arXiv paper, for a link to its PDF or HTML version.
pub(super) fn about(url: &Url) -> Option<String> {
    if !is_arxiv(url) {
        return None;
    }
    let path = url.path();
    let id = path
        .strip_prefix("/pdf/")
        .or_else(|| path.strip_prefix("/html/"))?;
    let id = id.trim_end_matches('/').trim_end_matches(".pdf");
    let plain = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'/');
    (id.bytes().any(|c| c.is_ascii_digit()) && id.bytes().all(plain))
        .then(|| format!("https://arxiv.org/abs/{id}"))
}

fn is_arxiv(url: &Url) -> bool {
    matches!(url.host_str(), Some("arxiv.org" | "www.arxiv.org"))
}

/// Whether the link is a DOI.
pub(super) fn is_doi(url: &Url) -> bool {
    matches!(
        url.host_str(),
        Some("doi.org" | "www.doi.org" | "dx.doi.org")
    ) && url.path().starts_with("/10.")
}

/// Marks an arXiv or Zenodo page as a paper, without the site's logo.
/// `shared` is the link in the message.
pub(super) fn apply(card: &mut Card, url: &Url, shared: &Url) {
    // Neither has a picture of a paper.
    if !is_arxiv(url) && url.host_str() != Some("zenodo.org") {
        return;
    }
    card.image = None;
    card.alternates.clear();
    if is_arxiv(url) && url.path().starts_with("/abs/") {
        card.details.kind = Some("paper".into());
        if shared.path().starts_with("/pdf/") {
            card.details.facts = vec!["PDF document".into()];
        }
    }
}

/// Reads citation data.
pub(super) fn cited(body: &str) -> Option<Card> {
    let paper = serde_json::from_str::<Value>(body).ok()?;
    let text = |name: &str| {
        let value = paper.get(name)?;
        let value = value.as_array().map_or(Some(value), |list| list.first())?;
        value.as_str().filter(|text| !text.trim().is_empty())
    };
    let mut card = Card {
        // Formulas and names of species have markup.
        title: Some(clip(text("title").map(unstyled), TITLE_CHARS)?),
        description: clip(text("abstract").map(visible), TEXT_CHARS)
            .map(|text| text.trim_start_matches("Abstract ").to_owned()),
        ..Card::default()
    };
    let names = paper
        .get("author")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(200)
        .filter_map(|author| {
            let part = |name: &str| author.get(name).and_then(Value::as_str);
            Some(match (part("given"), part("family")) {
                (Some(given), Some(family)) => format!("{given} {family}"),
                (_, Some(name)) => name.to_owned(),
                _ => part("literal").or_else(|| part("name"))?.to_owned(),
            })
        })
        .map(Value::from)
        .collect::<Vec<_>>();
    let details = &mut card.details;
    details.author = structured::authors(&names);
    details.kind = Some("paper".into());
    let journal = text("container-title").or_else(|| text("publisher"));
    details.facts = journal
        .and_then(|name| clip(Some(unstyled(name)), TITLE_CHARS))
        .map(|name| shortened(&name))
        .into_iter()
        .collect();
    let date = ["issued", "published"]
        .into_iter()
        .filter_map(|name| {
            let parts = paper.get(name)?.get("date-parts")?.get(0)?.as_array()?;
            let parts = parts
                .iter()
                .map(Value::as_u64)
                .collect::<Option<Vec<_>>>()?;
            (!parts.is_empty()).then_some(parts)
        })
        .max_by_key(Vec::len);
    match date.as_deref() {
        Some([year, month, day, ..]) => {
            details.published = Some(format!("{year:04}-{month:02}-{day:02}"));
        }
        // Many journals only have a month.
        Some([year, ..]) => details.facts.push(year.to_string()),
        _ => {}
    }
    Some(card)
}

/// Conferences have long names.
fn shortened(name: &str) -> String {
    if name.chars().count() <= FACT_CHARS {
        return name.to_owned();
    }
    let start = name.chars().take(FACT_CHARS).collect::<String>();
    let whole = start.rsplit_once(' ').map_or(&*start, |(words, _)| words);
    format!("{whole}…")
}

/// Adds what the publisher's page has. A page with another title is a notice
/// or a check for visitors, and says nothing about the paper.
pub(super) fn combined(mut paper: Card, page: Option<Card>) -> Card {
    let Some(page) = page.filter(|page| {
        let (title, other) = (paper.title.as_deref(), page.title.as_deref());
        title.zip(other).is_some_and(|(a, b)| same_title(a, b))
    }) else {
        return paper;
    };
    paper.description = paper.description.or(page.description);
    paper.image = page.image;
    paper.alternates = page.alternates;
    paper.site_name = page.site_name;
    paper.details.icon = page.details.icon;
    paper.details.landed = page.details.landed;
    paper.details.images = page.details.images;
    paper
}
