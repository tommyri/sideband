//! Music, podcasts and video: what a link leads to, and who made it.
//!
//! The address says it best for a service the server knows. Anywhere else,
//! PeerTube included, only what the page says about itself counts. A card is
//! kept for a day and shown for longer, so nothing here says that something is
//! live now.

use reqwest::Url;
use serde_json::Value;

use super::{
    parse::{Card, TEXT_CHARS, TITLE_CHARS, absolute, useful},
    structured,
    text::{clip, decode, visible},
};

const SONG: &str = "song";
const ALBUM: &str = "album";
const PLAYLIST: &str = "playlist";
const MIX: &str = "mix";
const ARTIST: &str = "artist";
const SHOW: &str = "show";
const EPISODE: &str = "episode";
const CHANNEL: &str = "channel";
const VIDEO: &str = "video";
const CLIP: &str = "clip";
/// Broadcast live at some time. Whether it still is, is not known.
const STREAM: &str = "stream";
/// Was broadcast live and can be watched again.
const RECORDING: &str = "recording";

const NAME_CHARS: usize = 100;
/// Longer than this is a stream that was never given an end.
const MAX_SECONDS: u32 = 7 * 86_400;
/// What a page of these services is called when it says nothing.
const BRANDS: [&str; 13] = [
    "apple music",
    "apple podcasts",
    "bandcamp",
    "dailymotion",
    "deezer",
    "kick",
    "mixcloud",
    "soundcloud",
    "spotify",
    "tidal",
    "twitch",
    "undefined",
    "youtube music",
];

/// What a page says about a piece of music, a podcast or a video, kept apart
/// until its oEmbed answer is in. That answer often names the album of a song
/// or the newest episode of a show.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Work {
    pub kind: Option<&'static str>,
    pub title: Option<String>,
    /// Its own description, for `games.rs`.
    pub about: Option<String>,
    pub author: Option<String>,
    pub count: Option<u32>,
    /// Seconds, where the page gives them in an unusual place.
    pub duration: Option<u32>,
    /// It is or was a live broadcast, and that broadcast has ended.
    pub live: bool,
    pub ended: bool,
    /// The page was made by `PeerTube`, which runs on many sites.
    pub peertube: bool,
    /// Its title in Open Graph.
    pub page_title: Option<String>,
    /// Name and description of the account the page is about.
    pub profile: Option<(String, Option<String>)>,
}

/// Reads one thing in a page's structured data.
pub(super) fn work(row: &Value, name: Option<String>, author: Option<String>) -> Work {
    let kinds = row.get("@type").map_or(&[][..], structured::each);
    let kind = kinds.iter().filter_map(Value::as_str).find_map(|kind| {
        Some(match kind.rsplit(['/', '#', ':']).next()? {
            "MusicRecording" | "MusicComposition" => SONG,
            "MusicAlbum" => ALBUM,
            "MusicPlaylist" => PLAYLIST,
            "MusicGroup" => ARTIST,
            "PodcastSeries" | "PodcastSeason" | "RadioSeries" => SHOW,
            "PodcastEpisode" | "RadioEpisode" => EPISODE,
            _ => return None,
        })
    });
    let inner = |key: &str, name: &str| {
        let list = structured::each(row.get(key)?.get(name)?);
        structured::authors(list)
    };
    let author = match kind {
        // A listener looks for the show and not for the company behind it.
        Some(EPISODE) => row
            .get("partOfSeries")
            .and_then(|show| structured::authors(structured::each(show)))
            .or(author),
        Some(SONG) => author.or_else(|| inner("audio", "byArtist")),
        _ => author,
    };
    // Apple describes a song as a composition with a recording of it.
    let duration = || {
        let audio = row.get("audio").and_then(|audio| audio.get("duration"));
        structured::duration(audio.or_else(|| row.get("timeRequired"))?.as_str()?)
    };
    let number = |key: &str| {
        let value = row.get(key)?;
        value
            .as_u64()
            .or_else(|| value.as_str()?.trim().parse().ok())
    };
    let listed = || {
        let tracks = row.get("tracks").or_else(|| row.get("track"))?.as_array()?;
        u64::try_from(tracks.len()).ok()
    };
    let count = number("numTracks").or_else(listed);
    let broadcast = row
        .get("publication")
        .and_then(|value| structured::each(value).first());
    let yes = |value: &Value| {
        value.as_bool().unwrap_or(false)
            || value
                .as_str()
                .is_some_and(|text| text.eq_ignore_ascii_case("true"))
    };
    Work {
        kind,
        title: clip(name, TITLE_CHARS),
        author,
        count: count.and_then(|n| u32::try_from(n).ok()),
        duration: duration().filter(|_| kind == Some(SONG)),
        live: broadcast
            .and_then(|event| event.get("isLiveBroadcast"))
            .is_some_and(yes),
        ended: broadcast.is_some_and(|event| event.get("endDate").is_some_and(Value::is_string)),
        ..Work::default()
    }
}

/// Finishes the card of a piece of music, a podcast or a video. Other cards
/// are left alone.
pub(super) fn apply(card: &mut Card, url: &Url) {
    let work = std::mem::take(&mut card.work);
    let host = host(url);
    let known = address(url).or_else(|| work.peertube.then(|| instance(url)).flatten());
    let Some(mut kind) = known
        .or(work.kind)
        .or_else(|| tagged(card.details.kind.as_deref()))
    else {
        return;
    };
    let details = &mut card.details;
    if kind == VIDEO {
        if work.live {
            kind = if work.ended { RECORDING } else { STREAM };
        } else if work.peertube && details.duration.is_none() {
            // PeerTube gives the length of everything except a live stream.
            kind = STREAM;
        }
    }
    details.kind = Some(kind.into());

    let account = matches!(kind, CHANNEL | ARTIST);
    if account && let Some((name, about)) = work.profile {
        card.title = Some(name);
        // Kick's own text invites to watch someone live.
        if about.is_some() || host == "kick.com" {
            card.description = about;
        }
    } else if let Some(title) = work
        .title
        .or_else(|| work.page_title.filter(|_| known.is_some()))
        .filter(|title| useful(Some(title)))
    {
        card.title = Some(title);
    }
    if known.is_some()
        && card
            .title
            .as_deref()
            .is_some_and(|title| generic(title, url))
    {
        card.title = None;
    }

    let credit = card.description.as_deref().and_then(|text| match host {
        // "Rick Astley · Album · 1987" and "The Daily · Episode".
        "open.spotify.com" if matches!(kind, SONG | ALBUM | EPISODE) => {
            text.split_once(" · ").map(|(first, _)| first)
        }
        "music.youtube.com" if kind == SONG => Some(text),
        _ => None,
    });
    details.author = work
        .author
        .or(details.author.take())
        .or_else(|| clip(credit.map(str::to_owned), NAME_CHARS))
        // YouTube's name for the account that holds an artist's songs.
        .map(|name| match name.strip_suffix(" - Topic") {
            Some(artist) => artist.to_owned(),
            None => name,
        })
        .filter(|name| !account && card.title.as_ref() != Some(name));

    let list = matches!(kind, ALBUM | PLAYLIST);
    details.count = work
        .count
        .or(details.count)
        .or_else(|| songs(card.description.as_deref()?))
        .filter(|count| list && *count > 0);
    // On a page with a list, this is the length of the first thing in it.
    details.duration = details.duration.or(work.duration).filter(|seconds| {
        matches!(kind, SONG | MIX | EPISODE | VIDEO | CLIP | RECORDING)
            && (1..=MAX_SECONDS).contains(seconds)
    });
    if !matches!(kind, EPISODE | VIDEO | CLIP | RECORDING) {
        details.published = None;
    }
    if known.is_some() {
        details.facts.clear();
    }
    // The wide cover has a play button drawn on it. oEmbed has the plain one.
    if host == "mixcloud.com"
        && let Some(at) = card.alternates.iter().position(|a| a.contains("/600x600/"))
    {
        let square = card.alternates.remove(at);
        if let Some(wide) = card.image.replace(square) {
            card.alternates.insert(0, wide);
        }
    }
}

fn host(url: &Url) -> &str {
    let host = url.host_str().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host)
}

/// The parts of an address, without empty ones and a language such as `en`.
fn parts<'a>(url: &'a Url, host: &str) -> Vec<&'a str> {
    let mut parts = url
        .path_segments()
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    let extra = match host {
        "deezer.com" => parts.len() == 3 && parts.first().is_some_and(|part| part.len() == 2),
        "tidal.com" | "listen.tidal.com" => parts.first() == Some(&"browse"),
        "open.spotify.com" => parts.first().is_some_and(|part| part.starts_with("intl-")),
        _ => false,
    };
    if extra {
        parts.remove(0);
    }
    parts
}

/// What the address of a known service leads to.
#[expect(clippy::match_same_arms, reason = "one group of rows per service")]
fn address(url: &Url) -> Option<&'static str> {
    let host = host(url);
    let parts = parts(url, host);
    let named = |name: &str| {
        Some(match name {
            "track" | "song" => SONG,
            "album" => ALBUM,
            "playlist" => PLAYLIST,
            "artist" => ARTIST,
            "show" | "podcast" => SHOW,
            "episode" => EPISODE,
            "video" | "music-video" => VIDEO,
            _ => return None,
        })
    };
    match (host, parts.as_slice()) {
        ("open.spotify.com" | "deezer.com" | "tidal.com" | "listen.tidal.com", [name, _, ..])
        | ("dailymotion.com", [name @ ("video" | "playlist"), _]) => named(name),
        ("dailymotion.com", [_]) => Some(CHANNEL),
        ("music.apple.com", [_, name, _, ..]) => {
            if *name == "album" && url.query_pairs().any(|(key, _)| key == "i") {
                Some(SONG)
            } else {
                named(name)
            }
        }
        ("podcasts.apple.com", [_, "podcast", ..]) => {
            let episode = url.query_pairs().any(|(key, _)| key == "i");
            Some(if episode { EPISODE } else { SHOW })
        }
        ("soundcloud.com", [_]) => Some(ARTIST),
        ("soundcloud.com", [_, "sets", _, ..]) | ("mixcloud.com", [_, "playlists", _]) => {
            Some(PLAYLIST)
        }
        (
            "soundcloud.com",
            [
                _,
                "tracks" | "albums" | "sets" | "reposts" | "likes" | "popular-tracks",
            ],
        ) => None,
        ("soundcloud.com", [_, _, ..]) => Some(SONG),
        ("mixcloud.com" | "kick.com" | "twitch.tv", [_]) => Some(CHANNEL),
        (
            "mixcloud.com",
            [
                _,
                "uploads" | "favorites" | "listens" | "playlists" | "stream" | "followers",
            ],
        ) => None,
        ("mixcloud.com", [_, _]) => Some(MIX),
        ("kick.com", [_, "videos", _]) | ("twitch.tv", ["videos", _]) => Some(RECORDING),
        ("kick.com", [_, "clips", _])
        | ("twitch.tv", [_, "clip", _])
        | ("clips.twitch.tv", [_]) => Some(CLIP),
        ("music.youtube.com", ["watch"]) => Some(SONG),
        ("music.youtube.com", ["playlist"]) => {
            let album = url
                .query_pairs()
                .any(|(key, id)| key == "list" && id.starts_with("OLAK5uy_"));
            Some(if album { ALBUM } else { PLAYLIST })
        }
        ("music.youtube.com", ["channel", _]) => Some(ARTIST),
        ("music.youtube.com", ["browse", id]) if id.starts_with("MPREb_") => Some(ALBUM),
        ("music.youtube.com", ["browse", id]) if id.starts_with("MPSP") => Some(SHOW),
        ("youtube.com" | "m.youtube.com", ["watch"] | ["shorts" | "live", _])
        | ("youtu.be", [_]) => Some(VIDEO),
        ("youtube.com" | "m.youtube.com", ["playlist"]) => Some(PLAYLIST),
        // This one opens whatever the channel sends at the time.
        ("youtube.com" | "m.youtube.com", [.., "live"]) => Some(VIDEO),
        ("youtube.com" | "m.youtube.com", ["channel" | "c" | "user", _, ..]) => Some(CHANNEL),
        ("youtube.com" | "m.youtube.com", [name, ..]) if name.starts_with('@') => Some(CHANNEL),
        ("vimeo.com", [id, ..]) if digits(id) => Some(VIDEO),
        (_, [name @ ("album" | "track"), _]) if host.ends_with(".bandcamp.com") => named(name),
        (_, [] | ["music"]) if host.ends_with(".bandcamp.com") => Some(ARTIST),
        _ => None,
    }
}

/// What an address on a `PeerTube` site leads to.
fn instance(url: &Url) -> Option<&'static str> {
    Some(match parts(url, "").as_slice() {
        ["w", "p", _] | ["videos", "watch", "playlist", _] | ["video-playlists", _] => PLAYLIST,
        ["w", _] | ["videos", "watch", _] => VIDEO,
        ["c" | "a" | "video-channels" | "accounts", _, ..] => CHANNEL,
        _ => return None,
    })
}

/// The Open Graph types that say as much on any site.
fn tagged(kind: Option<&str>) -> Option<&'static str> {
    Some(match kind? {
        "music.song" => SONG,
        "music.album" => ALBUM,
        "music.playlist" => PLAYLIST,
        "music.musician" => ARTIST,
        _ => return None,
    })
}

/// A service's own name in place of a title. An account can have that name.
fn generic(title: &str, url: &Url) -> bool {
    let title = title.trim().to_lowercase();
    BRANDS.contains(&title.as_str())
        && url
            .path_segments()
            .and_then(|mut parts| parts.next())
            .is_none_or(|name| name.to_lowercase() != title)
}

/// The number in "Album · 1969 · 18 Songs".
fn songs(text: &str) -> Option<u32> {
    text.split(" · ").find_map(|part| {
        let (count, word) = part.trim().trim_end_matches('.').split_once(' ')?;
        matches!(word.to_ascii_lowercase().as_str(), "song" | "songs")
            .then(|| count.parse().ok())
            .flatten()
    })
}

fn digits(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'%'))
}

/// Where a service describes a link to anyone who asks. Only the public
/// identifier in the link is sent, and never the rest of the address.
pub(super) fn endpoint(url: &Url) -> Option<String> {
    let host = host(url);
    let parts = parts(url, host);
    let (endpoint, public) = match (host, parts.as_slice()) {
        ("music.youtube.com", ["watch"]) => {
            let (_, id) = url.query_pairs().find(|(key, _)| key == "v")?;
            let valid = id.len() == 11
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
            valid.then_some(())?;
            (
                "https://www.youtube.com/oembed",
                format!("https://www.youtube.com/watch?v={id}"),
            )
        }
        (
            "deezer.com",
            [
                name @ ("track" | "album" | "playlist" | "show" | "episode"),
                id,
            ],
        ) if digits(id) => (
            "https://api.deezer.com/oembed",
            format!("https://www.deezer.com/{name}/{id}"),
        ),
        ("mixcloud.com", [user, name]) if plain(user) && plain(name) => (
            "https://app.mixcloud.com/oembed/",
            format!("https://www.mixcloud.com/{user}/{name}/"),
        ),
        ("soundcloud.com", [user, "sets", name]) if plain(user) && plain(name) => (
            "https://soundcloud.com/oembed",
            format!("https://soundcloud.com/{user}/sets/{name}"),
        ),
        ("dailymotion.com", [name @ ("video" | "playlist"), id]) => return dailymotion(name, id),
        ("dai.ly", [id]) => return dailymotion("video", id),
        _ => return None,
    };
    let mut target = Url::parse(endpoint).ok()?;
    target
        .query_pairs_mut()
        .append_pair("url", &public)
        .append_pair("format", "json");
    Some(target.into())
}

/// Dailymotion's pages say nothing without scripts, and its oEmbed answer
/// leaves out the length. A private video has another kind of identifier.
fn dailymotion(name: &str, id: &str) -> Option<String> {
    let public =
        id.starts_with('x') && id.len() <= 16 && id.bytes().all(|b| b.is_ascii_alphanumeric());
    let fields = if name == "video" {
        "title,description,duration,mode,private,thumbnail_720_url,owner.screenname"
    } else {
        "name,description,thumbnail_720_url,owner.screenname"
    };
    public.then(|| format!("https://api.dailymotion.com/{name}/{id}?fields={fields}"))
}

/// Reads Dailymotion's answer. Says whether it was one.
pub(super) fn merge(card: &mut Card, answer: &Value, from: &Url) -> bool {
    if from.host_str() != Some("api.dailymotion.com") {
        return false;
    }
    let text = |key: &str| answer.get(key).and_then(Value::as_str);
    if answer.get("private").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    let title = text("title").or_else(|| text("name")).map(decode);
    let Some(title) = clip(title, TITLE_CHARS) else {
        return true;
    };
    card.title = Some(title.clone());
    card.work.title = Some(title);
    card.work.author = clip(text("owner.screenname").map(decode), NAME_CHARS);
    card.work.live = text("mode") == Some("live");
    card.description = clip(text("description").map(visible), TEXT_CHARS);
    card.details.duration = answer
        .get("duration")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    card.image = absolute(from, text("thumbnail_720_url"));
    card.site_name = Some("Dailymotion".into());
    true
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
