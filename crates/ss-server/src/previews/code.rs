//! Repositories, issues, merge requests and snippets.
//!
//! Whether an issue is open or merged is left out. A card is made once and
//! would keep saying what was true when the link was sent.

use reqwest::Url;

use super::{
    parse::{self, Card, Tag},
    text::{clip, excerpt, unstyled, visible},
};

const EXCERPT_CHARS: usize = 300;

pub(super) fn apply(card: &mut Card, url: &Url, body: &str) {
    match url.host_str() {
        Some("gist.github.com") => gist(card, url, body),
        Some("pastebin.com") => pastebin(card, url, body),
        // Both can run on any address.
        _ if card.site_name.as_deref() == Some("GitLab") => gitlab(card, url, body),
        Some("codeberg.org") => forgejo(card, url, body),
        _ if card
            .image
            .as_deref()
            .is_some_and(|image| image.ends_with("/summary-card")) =>
        {
            forgejo(card, url, body);
        }
        _ => {}
    }
}

/// `/group/project/-/issues/1`. The project can be several groups down.
fn gitlab(card: &mut Card, url: &Url, body: &str) {
    let own = |image: &String| !image.contains("/assets/twitter_card-");
    card.image = card.image.take().filter(own);
    card.alternates.retain(own);
    // What GitLab says when a page has no description.
    card.description = card
        .description
        .take()
        .filter(|text| !matches!(text.as_str(), "GitLab.com" | "GitLab Community Edition"));
    let Some((project, page)) = url.path().trim_start_matches('/').split_once("-/") else {
        return;
    };
    let project = project.trim_end_matches('/');
    let mut page = page.split('/');
    let (what, mark, kind) = match page.next() {
        Some("issues" | "work_items") => ("Issue", '#', "issue"),
        Some("merge_requests") => ("Merge request", '!', "merge-request"),
        Some("snippets") => ("Snippet", '$', "snippet"),
        Some("blob") => {
            // "README.md · main · Group / Project"
            if let Some(title) = &mut card.title
                && let Some((file, _)) = title.split_once(" · ")
            {
                *title = file.to_owned();
            }
            card.details.facts = vec![project.to_owned()];
            // Both are about the project.
            card.description = None;
            card.image = None;
            card.alternates.clear();
            return;
        }
        _ => return,
    };
    let Some(id) = page.next().filter(|id| is_number(id)) else {
        return;
    };
    if let Some(title) = &mut card.title
        && let Some((name, _)) = title.rsplit_once(&format!(" ({mark}{id})"))
    {
        *title = name.to_owned();
    }
    // The picture is the project's.
    card.image = None;
    card.alternates.clear();
    card.details.kind = Some(kind.into());
    card.details.facts = if kind == "snippet" {
        vec![what.to_owned()]
    } else {
        vec![format!("{what} {mark}{id}")]
    };
    if !project.is_empty() {
        card.details.facts.push(project.to_owned());
    }
    if parse::meta(body, "twitter:label1").as_deref() == Some("Author") {
        card.details.author = clip(parse::meta(body, "twitter:data1"), 100);
    }
    card.description = clip(card.description.take(), EXCERPT_CHARS);
}

/// Codeberg, and other sites that run Forgejo.
fn forgejo(card: &mut Card, url: &Url, body: &str) {
    // A drawing of the title, with how many comments there were that day.
    let own = |image: &String| !image.ends_with("/summary-card");
    card.image = card.image.take().filter(own);
    card.alternates.retain(own);
    let path = url.path().trim_matches('/').split('/').collect::<Vec<_>>();
    let (owner, name, item) = match path.as_slice() {
        [owner, name] => (owner, name, None),
        [owner, name, "issues", id, ..] if is_number(id) => (owner, name, Some(("Issue", id))),
        [owner, name, "pulls", id, ..] if is_number(id) => {
            (owner, name, Some(("Pull request", id)))
        }
        _ => return,
    };
    let project = format!("{owner}/{name}");
    // It names the owner of the repository, also on an issue by someone else.
    card.details.author = None;
    if let Some((what, id)) = item {
        card.details.kind = Some(what.to_lowercase().replace(' ', "-"));
        card.details.facts = vec![format!("{what} #{id}"), project];
        // The text as it was typed. Other descriptions are about the owner.
        card.description = parse::meta(body, "og:description")
            .and_then(|text| clip(Some(without_markdown(&text)), EXCERPT_CHARS));
    } else if card.title.as_deref() == Some(*name) {
        card.details.kind = Some("repository".into());
        card.title = Some(project);
    }
}

fn gist(card: &mut Card, url: &Url, body: &str) {
    let Some([owner, _]) = url
        .path_segments()
        .map(Iterator::collect::<Vec<_>>)
        .and_then(|path| <[&str; 2]>::try_from(path).ok())
    else {
        return;
    };
    card.details.kind = Some("snippet".into());
    card.details.author = clip(Some(owner.to_owned()), 100);
    // Every gist has the same picture and closing words.
    card.image = None;
    card.alternates.clear();
    let file = |tag: &Tag<'_>| tag.attr("data-tagsearch-path").map(super::text::decode);
    let files = parse::tags(body)
        .filter_map(|tag| file(&tag))
        .collect::<Vec<_>>();
    card.details.facts = files
        .first()
        .filter(|name| card.title.as_ref() != Some(name))
        .and_then(|name| clip(Some(name.clone()), 60))
        .into_iter()
        .chain((files.len() > 1).then(|| format!("{} files", files.len())))
        .collect();
    let mut started = false;
    let first = parse::tags(body)
        // Stop at the second file.
        .take_while(|tag| file(tag).is_none() || !std::mem::replace(&mut started, true))
        .collect::<Vec<_>>();
    let class = |tag: &Tag<'_>, name: &str| {
        tag.attr("class")
            .is_some_and(|all| all.split_whitespace().any(|class| class == name))
    };
    let lines = first
        .iter()
        .filter(|tag| class(tag, "js-file-line"))
        .map(|tag| unstyled(tag.rest.split("</td>").next().unwrap_or_default()));
    card.description = excerpt(lines).or_else(|| {
        // Markdown is shown as a page.
        let page = first.iter().find(|tag| class(tag, "markdown-body"))?;
        let text = visible(page.rest.split("</article>").next()?);
        clip(Some(text), EXCERPT_CHARS)
    });
}

fn pastebin(card: &mut Card, url: &Url, body: &str) {
    let id = url.path().trim_start_matches('/');
    if id.len() != 8 || !id.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return;
    }
    card.title = card
        .title
        .take()
        .map(|title| title.trim_end_matches(" - Pastebin.com").to_owned());
    card.details.kind = Some("snippet".into());
    card.image = None;
    card.alternates.clear();
    let language = parse::tags(body)
        .find(|tag| {
            tag.attr("href")
                .is_some_and(|href| href.starts_with("/archive/"))
                && tag.attr("class").is_some_and(|class| class.contains("btn"))
        })
        .and_then(|tag| clip(tag.rest.split('<').next().map(str::to_owned), 40))
        .filter(|name| name != "text");
    card.details.facts = language.into_iter().collect();
    let lines = parse::tags(body)
        .filter(|tag| tag.attr("class") == Some("de1"))
        .map(|tag| unstyled(tag.rest.split("</div>").next().unwrap_or_default()));
    card.description = excerpt(lines);
}

fn is_number(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())
}

/// The words of a Markdown text. Tables, pictures and code fences have no
/// place in one line.
fn without_markdown(text: &str) -> String {
    let mut words = String::new();
    for line in text.lines() {
        let line = line.trim();
        if ["|", "```", "~~~", "---"]
            .iter()
            .any(|mark| line.starts_with(mark))
        {
            continue;
        }
        let line = line
            .trim_start_matches(['#', '>', ' '])
            .trim_start_matches("- ")
            .trim_start_matches("* ")
            .trim_start_matches("[ ] ")
            .trim_start_matches("[x] ");
        words.push_str(&links(line));
        words.push(' ');
    }
    let words = visible(&words);
    words.replace("**", "").replace("__", "").replace('`', "")
}

/// `[text](address)` as its text, and nothing for a picture.
fn links(line: &str) -> String {
    let mut text = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((name, target)) = after.split_once("](") else {
            break;
        };
        // A long text is cut anywhere, also inside an address.
        let end = target.split_once(')').map_or("", |(_, end)| end);
        // An earlier bracket on the line is only a bracket.
        let (stray, name) = name
            .rsplit_once('[')
            .map_or(("", name), |(stray, name)| (stray, name));
        text.push_str(before.strip_suffix('!').unwrap_or(before));
        if !stray.is_empty() {
            text.push('[');
            text.push_str(stray);
        }
        if !before.ends_with('!') {
            text.push_str(name);
        }
        rest = end;
    }
    text.push_str(rest);
    text
}
