//! Games, what players make for them, and the pages of players.
//!
//! A card is made once and kept, so it has no price, sale or number of
//! players. Those change, and a price also depends on where the server is.
//! Epic Games, `CurseForge` and Nexus Mods turn servers away. Their links stay
//! links.

use reqwest::Url;
use serde_json::Value;

use super::{
    parse::{self, Card, TEXT_CHARS, TITLE_CHARS, Tag, absolute},
    structured,
    text::{clip, decode, visible},
};

pub(super) const GAME: &str = "game";
/// Something made for a game, in the Workshop or a community.
const ITEM: &str = "game-item";
/// A screenshot or artwork, where the picture is what was shared.
const PICTURE: &str = "game-picture";
/// A player or a group.
const PROFILE: &str = "game-profile";
/// A mod, a pack or a plugin.
const MOD: &str = "game-mod";

const NAME_CHARS: usize = 100;
const LIST_CHARS: usize = 60;

/// Whether a store sent a visitor to its front page, because it has no such
/// game or does not show it where the server is.
pub(super) fn gone(shared: &Url, page: &Url) -> bool {
    let (from, to) = (shared.path(), page.path().trim_end_matches('/'));
    match host(page) {
        "store.steampowered.com" => to.is_empty() && from != "/",
        "gog.com" => from.contains("/game/") && to.ends_with("/games"),
        _ => false,
    }
}

/// Names a game, a mod or a player the way a reader would, and says what the
/// link is. Other cards are left alone.
pub(super) fn apply(card: &mut Card, url: &Url, body: &str) {
    let host = host(url);
    let path = url
        .path_segments()
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    match host {
        "store.steampowered.com" => steam(card, &path, body),
        "steamcommunity.com" => community(card, url, &path, body),
        "gog.com" | "xbox.com" => listed(card),
        "nintendo.com" => nintendo(card, body),
        "playstation.com" | "store.playstation.com" => playstation(card, &path, body),
        "modrinth.com" => modrinth(card, &path),
        _ if host.ends_with(".itch.io") => itch(card, body),
        _ => {}
    }
}

fn host(url: &Url) -> &str {
    let host = url.host_str().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host)
}

fn describe(card: &mut Card, kind: &str, facts: impl IntoIterator<Item = Option<String>>) {
    card.details.kind = Some(kind.into());
    card.details.facts = facts.into_iter().flatten().collect();
    card.details.published = None;
}

/// A game whose page has structured data. Its title has no sale in it.
fn listed(card: &mut Card) {
    if card.details.kind.as_deref() != Some(GAME) {
        return;
    }
    card.title = card.work.title.take().or(card.title.take());
    if let Some(about) = card.work.about.take() {
        // GOG can start with a note about one of the extras.
        card.description = clip(
            Some(about.trim_start_matches(['*', ' ']).to_owned()),
            TEXT_CHARS,
        );
    }
}

fn steam(card: &mut Card, path: &[&str], body: &str) {
    let (Some("app" | "sub" | "bundle"), Some(_)) = (path.first().copied(), path.get(1)) else {
        return;
    };
    let named = first(body, "apphub_AppName").or_else(|| first(body, "pageheader"));
    card.title = named.or_else(|| card.title.take().map(|title| without_sale(&title)));
    card.details.author = parse::tags(body)
        .find(|tag| tag.attr("id") == Some("developers_list"))
        .and_then(|tag| names(parse::tags(until(tag.rest, "</div>")).map(|tag| words(&tag))));
    let label = if path.first() == Some(&"bundle") {
        Some("Bundle")
    } else if has(body, "game_area_dlc_bubble") {
        Some("DLC")
    } else if has(body, "game_area_soundtrack_bubble") {
        Some("Soundtrack")
    } else {
        None
    };
    // A bundle has the platforms of each game in it.
    let systems = (path.first() == Some(&"app"))
        .then(|| steam_systems(body))
        .flatten();
    describe(card, GAME, [label.map(str::to_owned), systems]);
}

/// The systems a game has requirements for, or else those it is sold for.
fn steam_systems(body: &str) -> Option<String> {
    let mut found = parse::tags(body)
        .filter(|tag| is(tag, "game_area_sys_req"))
        .filter_map(|tag| tag.attr("data-os").map(str::to_owned))
        .collect::<Vec<_>>();
    if found.is_empty()
        && let Some(sale) = parse::tags(body).find(|tag| is(tag, "game_area_purchase_platform"))
    {
        found = parse::tags(until(sale.rest, "</div>"))
            .filter(|tag| is(tag, "platform_img"))
            .filter_map(|tag| {
                tag.attr("class")?
                    .split_whitespace()
                    .last()
                    .map(str::to_owned)
            })
            .collect();
    }
    let known = [("win", "Windows"), ("mac", "macOS"), ("linux", "Linux")];
    list(
        known
            .iter()
            .filter(|(id, _)| found.iter().any(|os| os == id))
            .map(|(_, name)| (*name).to_owned()),
    )
}

/// The title of a page the server can't look into, such as an age check.
fn without_sale(title: &str) -> String {
    let title = title.strip_suffix(" on Steam").unwrap_or(title);
    title
        .strip_prefix("Save ")
        .and_then(|rest| rest.split_once("% on "))
        .map_or(title, |(_, name)| name)
        .to_owned()
}

fn community(card: &mut Card, url: &Url, path: &[&str], body: &str) {
    // The same drawing for everyone who has no picture of their own.
    let own = |image: &String| !image.contains("/steam_share_image");
    card.image = card.image.take().filter(own);
    card.alternates.retain(own);
    let title = card.title.take().unwrap_or_default();
    let mut parts = title.split(" :: ").map(str::trim).skip(1);
    match path {
        ["sharedfiles" | "workshop", "filedetails", ..] => shared_file(card, url, &title, body),
        ["id" | "profiles", _] => {
            card.title = first(body, "actual_persona_name");
            card.details.author = None;
            // The first picture can be a frame around the portrait.
            if let Some(portrait) = parse::tags(body)
                .skip_while(|tag| !is(tag, "playerAvatar"))
                .filter_map(|tag| tag.attr("srcset").or_else(|| tag.attr("src")).map(decode))
                .find(|address| address.ends_with("_full.jpg"))
            {
                card.image = absolute(url, Some(&portrait));
                card.alternates.clear();
            }
            describe(card, PROFILE, [Some("Profile".into())]);
        }
        ["groups", _] => {
            card.title = clip(parts.nth(1).map(str::to_owned), TITLE_CHARS);
            describe(card, PROFILE, [Some("Group".into())]);
        }
        ["app", _] => {
            card.title = clip(parts.next().map(str::to_owned), TITLE_CHARS);
            describe(card, ITEM, [Some("Community hub".into())]);
        }
        _ => {
            // "General Discussions :: Steam Community" and the other way round.
            let named = title
                .strip_prefix("Steam Community :: ")
                .or_else(|| title.strip_suffix(" :: Steam Community"))
                .unwrap_or(&title);
            card.title = Some(named.to_owned()).filter(|name| name != "Steam Community");
        }
    }
    // What Steam says when there is no such page, or not for everyone.
    card.title = card.title.take().filter(|name| name != "Error");
}

/// An item, a guide, a screenshot or artwork. Each has the game it is for.
fn shared_file(card: &mut Card, url: &Url, title: &str, body: &str) {
    let game = first(body, "apphub_AppName");
    let named = first(body, "workshopItemTitle");
    card.details.author = parse::tags(body)
        .find(|tag| is(tag, "creatorsBlock"))
        // People who are in a screenshot come after the one who took it.
        .and_then(|tag| {
            let makers = until(until(tag.rest, "<!--"), "rightDetailsBlock");
            names(
                parse::tags(makers)
                    .filter(|tag| is(tag, "friendBlockContent"))
                    .map(|tag| words(&tag)),
            )
        });
    // "Steam Workshop: Portal 2. What the author wrote"
    if let (Some(text), Some(game)) = (&card.description, &game)
        && let Some((_, own)) = text.split_once(&format!(": {game}."))
    {
        card.description = clip(Some(own.to_owned()), TEXT_CHARS);
    }
    // The address of the whole picture is on the page, beside a small one.
    let whole = parse::tags(body)
        .take_while(|tag| tag.attr("id") != Some("ActualMedia"))
        .last()
        .filter(|_| body.contains("id=\"ActualMedia\""))
        .and_then(|tag| absolute(url, tag.attr("href").map(decode).as_deref()));
    if let Some(whole) = whole {
        let small = card.image.replace(sized(&whole, "1600"));
        card.alternates = small.into_iter().collect();
        if named.is_none() {
            card.title = game;
            describe(card, PICTURE, [Some("Screenshot".into())]);
        } else {
            card.title = named;
            describe(card, PICTURE, [Some("Artwork".into()), game]);
        }
        return;
    }
    let what = if has(body, "guideAuthors") {
        "Guide"
    } else if title
        .split_once("::")
        .is_some_and(|(site, _)| !site.ends_with(' '))
    {
        // "Steam Workshop::Wooden boats". Other pages have spaces there.
        "Workshop"
    } else {
        // A video, or a notice.
        card.title = named;
        return;
    };
    card.title = named;
    describe(card, ITEM, [Some(what.into()), game]);
}

/// The same picture in another size, without black bars around it.
fn sized(address: &str, side: &str) -> String {
    let Ok(mut url) = Url::parse(address) else {
        return address.to_owned();
    };
    url.query_pairs_mut()
        .clear()
        .append_pair("imw", side)
        .append_pair("imh", side)
        .append_pair("ima", "fit")
        .append_pair("impolicy", "Letterbox")
        .append_pair("letterbox", "false");
    url.into()
}

fn nintendo(card: &mut Card, body: &str) {
    if card.details.kind.as_deref() == Some(GAME) {
        listed(card);
        // "Shop … at Nintendo Store. See game details, editions, …"
        card.description = card
            .description
            .take()
            .filter(|text| !text.contains(" at Nintendo Store."));
        return;
    }
    // The European site shares a slogan, and names the game in its title:
    // "Harbour Kart | Nintendo Switch games | Games | Nintendo UK".
    let title = body
        .split_once("<title>")
        .map(|(_, rest)| decode(until(rest, "</title>")))
        .unwrap_or_default();
    let parts = title.split(" | ").map(str::trim).collect::<Vec<_>>();
    if let [name, about, _, site] = parts.as_slice()
        && site.starts_with("Nintendo")
        && let Some(system) = [
            "Nintendo Switch 2",
            "Nintendo Switch",
            "Nintendo 3DS",
            "Wii U",
        ]
        .iter()
        .find(|system| about.contains(*system))
    {
        card.title = clip(Some((*name).to_owned()), TITLE_CHARS);
        describe(card, GAME, [Some((*system).to_owned())]);
    }
}

fn playstation(card: &mut Card, path: &[&str], body: &str) {
    let game = path
        .windows(2)
        .any(|part| matches!(part, ["games" | "concept" | "product", _]));
    if !game {
        return;
    }
    // "Harbour Kart - PS5 and PS4 Games", in the language of the page.
    let title = card.title.take();
    card.title = clip(parse::meta(body, "name"), TITLE_CHARS).or(title);
    let field = |tag: &Tag<'_>, name: &str| {
        tag.attr("data-qa")
            .is_some_and(|field| field.ends_with(name))
    };
    card.details.author = clip(parse::meta(body, "publisher"), NAME_CHARS).or_else(|| {
        parse::tags(body)
            .find(|tag| field(tag, "#publisher"))
            .and_then(|tag| words(&tag))
    });
    // Each edition has its own. The first one is the game itself.
    let mut from: Option<String> = None;
    let mut systems = Vec::new();
    for tag in parse::tags(body) {
        let Some((edition, _)) = tag
            .attr("data-qa")
            .and_then(|field| field.split_once("#productTag"))
        else {
            continue;
        };
        if from.get_or_insert_with(|| edition.to_owned()) != edition {
            break;
        }
        systems.extend(words(&tag).filter(|name| {
            matches!(
                name.as_str(),
                "PS5" | "PS4" | "PS3" | "PS Vita" | "PSP" | "PS VR" | "PS VR2"
            )
        }));
    }
    describe(card, GAME, [list(systems.into_iter())]);
}

/// Games, tools and other things people publish on itch.io.
fn itch(card: &mut Card, body: &str) {
    // The icon of the game, which is not the site's.
    card.details.icon = None;
    let product = parse::meta(body, "itch:path").is_some_and(|path| path.starts_with("games/"));
    let Some(title) = card.title.clone().filter(|_| product) else {
        return;
    };
    // "Harbour Kart by Liv Berg"
    let split = first(body, "game_title")
        .and_then(|name| {
            let author = title.strip_prefix(&name)?.strip_prefix(" by ")?;
            Some((name, author.to_owned()))
        })
        .or_else(|| {
            let (name, author) = title.rsplit_once(" by ")?;
            Some((name.to_owned(), author.to_owned()))
        });
    if let Some((name, author)) = split {
        card.title = Some(name);
        card.details.author = clip(Some(author), NAME_CHARS);
    }
    let systems = body
        .split_once("<td>Platforms</td>")
        .map(|(_, rest)| {
            parse::tags(until(rest, "</td>"))
                .filter_map(|tag| words(&tag))
                .filter(|name| name != ",")
                .map(|name| match name.as_str() {
                    "HTML5" => "Browser".to_owned(),
                    _ => name,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    describe(card, GAME, [list(systems.into_iter())]);
}

/// Where Modrinth describes a project to anyone who asks. The page itself
/// does not say what the project works with.
pub(super) fn endpoint(url: &Url) -> Option<String> {
    let mut path = url.path_segments()?;
    let (kind, id) = (path.next()?, path.next()?);
    let known = matches!(
        kind,
        "mod" | "modpack" | "plugin" | "datapack" | "resourcepack" | "shader" | "project"
    );
    let plain = |c: u8| c.is_ascii_alphanumeric() || b"-_.!@$()`+,\"'".contains(&c);
    (host(url) == "modrinth.com"
        && known
        && (1..=64).contains(&id.len())
        && !id.starts_with('.')
        && id.bytes().all(plain))
    .then(|| format!("https://api.modrinth.com/v2/project/{id}"))
}

/// Reads Modrinth's answer. Says whether it was one.
pub(super) fn merge(card: &mut Card, answer: &Value, from: &Url) -> bool {
    if from.host_str() != Some("api.modrinth.com") {
        return false;
    }
    let text = |key: &str| answer.get(key).and_then(Value::as_str);
    let Some(name) = clip(text("title").map(str::to_owned), TITLE_CHARS) else {
        return true;
    };
    let page = card.title.replace(name.clone()).unwrap_or_default();
    let label = labelled(&page).map(|(_, label)| label).or_else(|| {
        Some(match text("project_type")? {
            "mod" => "Minecraft mod".to_owned(),
            "modpack" => "Minecraft modpack".to_owned(),
            "resourcepack" => "Minecraft resource pack".to_owned(),
            "shader" => "Minecraft shader".to_owned(),
            _ => return None,
        })
    });
    // The page of one version: "1.4.0-fabric - Clear Water"
    let version = page
        .strip_suffix(&name)
        .and_then(|rest| rest.strip_suffix(" - "))
        .map(str::to_owned);
    let loaders = answer
        .get("loaders")
        .map_or(&[][..], structured::each)
        .iter()
        .filter_map(|id| loader(id.as_str()?))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    card.description = clip(text("description").map(str::to_owned), TEXT_CHARS);
    // The page has a small copy of the icon, in a format that is not always
    // readable.
    let mut icons = ["raw_icon_url", "icon_url"]
        .into_iter()
        .filter_map(|key| absolute(from, text(key)))
        .chain(card.image.take())
        .collect::<Vec<_>>();
    icons.dedup();
    let mut icons = icons.into_iter();
    card.image = icons.next();
    card.alternates = icons.collect();
    describe(
        card,
        MOD,
        [label, version.or_else(|| list(loaders.into_iter()))],
    );
    true
}

/// What a page without its own words is called, and what is left when
/// Modrinth's answer did not come.
fn modrinth(card: &mut Card, path: &[&str]) {
    card.title = card
        .title
        .take()
        .filter(|title| !matches!(title.as_str(), "Modrinth" | "Project not found"));
    if path.first() == Some(&"user") {
        // "… - Download liv's projects on Modrinth"
        card.description = card.description.take().map(|text| {
            text.rsplit_once(" - Download ")
                .map_or(text.clone(), |(own, _)| own.to_owned())
        });
        describe(card, PROFILE, [Some("Profile".into())]);
    } else if card.details.kind.as_deref() != Some(MOD)
        && let Some((name, label)) = card.title.as_deref().and_then(labelled)
    {
        card.title = Some(name);
        describe(card, MOD, [Some(label)]);
    }
}

/// "Clear Water - Minecraft Resource Pack" as its name and what it is.
fn labelled(title: &str) -> Option<(String, String)> {
    let (name, kind) = title.rsplit_once(" - Minecraft ")?;
    Some((
        name.to_owned(),
        format!("Minecraft {}", kind.to_lowercase()),
    ))
}

/// What loads a mod. Kinds of projects are also on that list.
fn loader(id: &str) -> Option<&'static str> {
    Some(match id {
        "fabric" => "Fabric",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        "quilt" => "Quilt",
        "liteloader" => "LiteLoader",
        "rift" => "Rift",
        "paper" => "Paper",
        "purpur" => "Purpur",
        "spigot" => "Spigot",
        "bukkit" => "Bukkit",
        "folia" => "Folia",
        "sponge" => "Sponge",
        "velocity" => "Velocity",
        "bungeecord" => "BungeeCord",
        "waterfall" => "Waterfall",
        "iris" => "Iris",
        "optifine" => "OptiFine",
        "canvas" => "Canvas",
        _ => return None,
    })
}

/// The systems in structured data. A computer's are named under
/// `operatingSystem`, often with a version nobody needs in a chat.
pub(super) fn systems(row: &Value) -> Option<String> {
    let read = |key: &str| {
        row.get(key)
            .map_or(&[][..], structured::each)
            .iter()
            .filter_map(Value::as_str)
            .flat_map(|names| names.split(','))
            .map(|name| decode(name.trim()).replace("XBOX", "Xbox"))
            .filter(|name| !name.is_empty() && !name.contains("://"))
            .collect::<Vec<_>>()
    };
    let known = |name: &String| {
        matches!(
            name.as_str(),
            "Windows" | "macOS" | "Linux" | "SteamOS" | "Android" | "iOS"
        )
    };
    let computers = read("operatingSystem");
    let consoles = read("gamePlatform");
    let computers = computers.iter().all(known).then_some(computers);
    list(
        computers
            .filter(|names| !names.is_empty())
            .unwrap_or(consoles)
            .into_iter(),
    )
}

/// No game or mod has this many systems or loaders. Each name is compared with
/// the ones before it, so a page can't be allowed to list thousands.
const LIST_NAMES: usize = 32;

/// Names on one line: as many as fit, and a count for the rest.
fn list(names: impl Iterator<Item = String>) -> Option<String> {
    let mut line = String::new();
    let mut left = 0;
    let mut seen: Vec<String> = Vec::new();
    for name in names {
        if seen.contains(&name) {
            continue;
        }
        if left > 0 || line.chars().count() + name.chars().count() > LIST_CHARS - 14 {
            left += 1;
        } else {
            if !line.is_empty() {
                line.push_str(", ");
            }
            line.push_str(&name);
        }
        seen.push(name);
        if seen.len() == LIST_NAMES {
            break;
        }
    }
    if left > 0 && !line.is_empty() {
        line = format!("{line} and {left} more");
    }
    clip(Some(line), LIST_CHARS)
}

fn names(found: impl Iterator<Item = Option<String>>) -> Option<String> {
    structured::authors(
        &found
            .flatten()
            .filter(|name| name.chars().any(char::is_alphanumeric))
            .map(Value::String)
            .collect::<Vec<_>>(),
    )
}

fn is(tag: &Tag<'_>, class: &str) -> bool {
    tag.attr("class")
        .is_some_and(|all| all.split_whitespace().any(|name| name == class))
}

fn has(body: &str, class: &str) -> bool {
    parse::tags(body).any(|tag| is(&tag, class))
}

/// The words right after a tag.
fn words(tag: &Tag<'_>) -> Option<String> {
    clip(Some(visible(until(tag.rest, "<"))), TITLE_CHARS)
}

fn first(body: &str, class: &str) -> Option<String> {
    parse::tags(body)
        .find(|tag| is(tag, class))
        .and_then(|tag| words(&tag))
}

fn until<'a>(text: &'a str, end: &str) -> &'a str {
    text.split_once(end).map_or(text, |(before, _)| before)
}
