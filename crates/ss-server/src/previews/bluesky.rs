//! Bluesky posts and profiles.
//!
//! A post page lists its own pictures or the still of its video. Without any,
//! it offers the author's portrait instead, and a profile page offers the
//! banner. Pictures in a quoted post are not listed. The artwork of a shared
//! link is only in the structured data, and is not a picture of the post.

use reqwest::Url;
use serde_json::Value;

use super::parse::Card;

const PORTRAITS: &str = "https://cdn.bsky.app/img/avatar";
const NAME_CHARS: usize = 100;

/// Tells the portrait of an author apart from the pictures of a post.
pub(super) fn apply(card: &mut Card, url: &Url, body: &str) {
    if url.host_str() != Some("bsky.app") {
        return;
    }
    if let (Some(name), Some(handle)) = (&mut card.details.author, &card.details.handle)
        && let Some(display) = name.strip_suffix(&format!(" ({handle})"))
    {
        *name = display.to_owned();
    }
    if url.path().contains("/post/") {
        if card
            .image
            .as_deref()
            .is_some_and(|image| image.starts_with(PORTRAITS))
        {
            // The other addresses are of the portrait too, not the post.
            card.details.avatar = card.image.take();
            card.alternates.clear();
        }
        return;
    }
    // A profile card has a portrait and no picture of its own.
    card.details.kind = Some("profile".into());
    card.image = None;
    card.alternates.clear();
    card.details.images.clear();
    if let Some(person) = person(body) {
        let text = |name: &str| {
            let value = person.get(name)?.as_str()?.trim();
            (!value.is_empty()).then(|| value.chars().take(NAME_CHARS).collect::<String>())
        };
        card.details.author = text("name");
        card.details.handle = text("alternateName");
        card.details.avatar = person
            .get("image")
            .and_then(Value::as_str)
            .filter(|image| image.starts_with(PORTRAITS))
            .map(str::to_owned);
    }
}

/// The account in a profile page's structured data.
fn person(body: &str) -> Option<Value> {
    let (_, data) = body.split_once(r#"<script type="application/ld+json">"#)?;
    let (data, _) = data.split_once("</script>")?;
    let mut page: Value = serde_json::from_str(data).ok()?;
    if page.get("@type")? != "ProfilePage" {
        return None;
    }
    page.get_mut("mainEntity").map(Value::take)
}
