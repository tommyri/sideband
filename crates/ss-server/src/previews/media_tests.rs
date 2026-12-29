use reqwest::Url;

use super::{address, apply, endpoint};
use crate::previews::{merge_oembed, parse::Card, parse_html};

/// The card for a page, with an oEmbed answer when there is one.
fn card(url: &str, page: &str, answer: Option<(&str, &str)>) -> Card {
    let url = Url::parse(url).unwrap();
    let mut card = parse_html(page, &url);
    if let Some((from, body)) = answer {
        merge_oembed(&mut card, body, &Url::parse(from).unwrap());
    }
    apply(&mut card, &url);
    card
}

fn data(json: &str) -> String {
    format!(r#"<script type="application/ld+json">{json}</script>"#)
}

/// Kind, title, author, length and number of songs.
type Line<'a> = (
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    Option<u32>,
    Option<u32>,
);
fn line(card: &Card) -> Line<'_> {
    let details = &card.details;
    (
        details.kind.as_deref().unwrap_or_default(),
        card.title.as_deref(),
        details.author.as_deref(),
        details.duration,
        details.count,
    )
}

#[test]
fn addresses_of_known_services_say_what_they_lead_to() {
    for (url, kind) in [
        ("https://open.spotify.com/track/4cOd", Some("song")),
        ("https://open.spotify.com/intl-de/album/5Z9i", Some("album")),
        ("https://open.spotify.com/show/3IM0", Some("show")),
        ("https://open.spotify.com/episode/3epb", Some("episode")),
        ("https://open.spotify.com/user/liv", None),
        ("https://www.deezer.com/en/album/302127", Some("album")),
        ("https://www.deezer.com/show/1001", Some("show")),
        ("https://www.deezer.com/us/episode/98", Some("episode")),
        ("https://tidal.com/browse/track/1781887", Some("song")),
        ("https://tidal.com/album/thriller/1781800", Some("album")),
        ("https://music.apple.com/us/album/road/144", Some("album")),
        (
            "https://music.apple.com/us/album/road/144?i=1",
            Some("song"),
        ),
        ("https://music.apple.com/us/artist/liv/13", Some("artist")),
        (
            "https://podcasts.apple.com/us/podcast/tide/id1",
            Some("show"),
        ),
        (
            "https://podcasts.apple.com/us/podcast/tide/id1?i=2",
            Some("episode"),
        ),
        ("https://soundcloud.com/liv", Some("artist")),
        ("https://soundcloud.com/liv/low-tide", Some("song")),
        ("https://soundcloud.com/liv/sets/tides", Some("playlist")),
        ("https://soundcloud.com/liv/tracks", None),
        ("https://www.mixcloud.com/Liv/", Some("channel")),
        ("https://www.mixcloud.com/Liv/low-tide/", Some("mix")),
        ("https://liv.bandcamp.com/album/tides", Some("album")),
        ("https://liv.bandcamp.com/track/low-tide", Some("song")),
        ("https://liv.bandcamp.com/", Some("artist")),
        ("https://bandcamp.com/", None),
        (
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            Some("song"),
        ),
        (
            "https://music.youtube.com/playlist?list=OLAK5uy_a",
            Some("album"),
        ),
        (
            "https://music.youtube.com/playlist?list=PLabc",
            Some("playlist"),
        ),
        ("https://www.youtube.com/watch?v=dQw4w9WgXcQ", Some("video")),
        ("https://www.youtube.com/@NASA", Some("channel")),
        ("https://www.youtube.com/@NASA/live", Some("video")),
        ("https://www.youtube.com/feed/trending", None),
        ("https://kick.com/liv", Some("channel")),
        ("https://kick.com/liv/videos/01a2", Some("recording")),
        ("https://kick.com/liv/videos", None),
        ("https://www.twitch.tv/liv", Some("channel")),
        ("https://www.twitch.tv/videos/123", Some("recording")),
        ("https://www.dailymotion.com/video/x5e9eog", Some("video")),
        ("https://vimeo.com/76979871", Some("video")),
        ("https://spotify.com.evil.test/track/4cOd", None),
        ("https://bandcamp.com.evil.test/album/tides", None),
    ] {
        assert_eq!(address(&Url::parse(url).unwrap()), kind, "{url}");
    }
}

#[test]
fn endpoints_get_the_public_identifier_and_nothing_else() {
    for (url, asked) in [
        (
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=secret",
            "https://www.youtube.com/oembed?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3DdQw4w9WgXcQ&format=json",
        ),
        (
            "https://www.deezer.com/en/track/3135556?token=secret",
            "https://api.deezer.com/oembed?url=https%3A%2F%2Fwww.deezer.com%2Ftrack%2F3135556&format=json",
        ),
        (
            "https://www.mixcloud.com/Liv/low-tide/?key=secret#secret",
            "https://app.mixcloud.com/oembed/?url=https%3A%2F%2Fwww.mixcloud.com%2FLiv%2Flow-tide%2F&format=json",
        ),
        (
            "https://soundcloud.com/liv/sets/tides?si=secret",
            "https://soundcloud.com/oembed?url=https%3A%2F%2Fsoundcloud.com%2Fliv%2Fsets%2Ftides&format=json",
        ),
        (
            "https://www.dailymotion.com/video/x5e9eog?start=60&secret=1",
            "https://api.dailymotion.com/video/x5e9eog?fields=title,description,duration,mode,private,thumbnail_720_url,owner.screenname",
        ),
    ] {
        let found = endpoint(&Url::parse(url).unwrap()).unwrap();
        assert_eq!(found, asked);
        assert!(!found.contains("secret"));
    }
    for url in [
        // A private share has its key in the path.
        "https://soundcloud.com/liv/sets/tides/s-AbCdEf",
        "https://www.dailymotion.com/video/k5e9eogSecret",
        "https://www.dailymotion.com/video/x5e9/../../user",
        "https://www.deezer.com/track/abc",
        "https://music.youtube.com/watch?v=short",
        "https://dailymotion.com.evil.test/video/x5e9eog",
    ] {
        assert_eq!(endpoint(&Url::parse(url).unwrap()), None, "{url}");
    }
}

#[test]
fn songs_and_albums_have_their_own_name_and_artist() {
    let bandcamp = |kind: &str, name: &str, more: &str| {
        format!(
            r#"<meta property="og:site_name" content="Liv"><meta property="og:title" content="{name}, by Liv">{}"#,
            data(&format!(
                r#"{{"@type":"{kind}","@id":"https://liv.bandcamp.com/x","name":"{name}","byArtist":{{"name":"Liv"}},{more}}}"#
            ))
        )
    };
    let song = bandcamp("MusicRecording", "Low Tide", r#""duration":"P00H03M35S""#);
    let found = card("https://liv.bandcamp.com/track/low-tide", &song, None);
    let expected = ("song", Some("Low Tide"), Some("Liv"), Some(215), None);
    assert_eq!(line(&found), expected);
    let album = bandcamp("MusicAlbum", "Tides", r#""numTracks":24"#);
    let found = card("https://liv.bandcamp.com/album/tides", &album, None);
    let expected = ("album", Some("Tides"), Some("Liv"), None, Some(24));
    assert_eq!(line(&found), expected);
    // An artist's own site can run Bandcamp too.
    let found = card("https://liv.example/track/x", &song, None);
    assert_eq!(line(&found).0, "song");

    let tidal = format!(
        r#"<meta property="og:title" content="Liv - Low Tide"><meta property="og:type" content="music.song">{}"#,
        data(
            r#"{"@type":"MusicRecording","url":"https://tidal.com/track/1","byArtist":[{"name":"Liv"}],"duration":"PT4M54S","name":"Low Tide"}"#
        )
    );
    let found = card("https://tidal.com/track/1", &tidal, None);
    let expected = ("song", Some("Low Tide"), Some("Liv"), Some(294), None);
    assert_eq!(line(&found), expected);

    let deezer = r#"<meta property="og:title" content="Tides"><meta property="og:type" content="music.album">
        <meta itemprop="numTracks" content="14"><meta itemprop="duration" content="PT0M600S">"#;
    let answer =
        r#"{"title":"Tides","author_name":"Liv","thumbnail_url":"https://cdn.example/t.jpg"}"#;
    let found = card(
        "https://www.deezer.com/en/album/302127",
        deezer,
        Some(("https://api.deezer.com/oembed", answer)),
    );
    // The length is that of the first song.
    let expected = ("album", Some("Tides"), Some("Liv"), None, Some(14));
    assert_eq!(line(&found), expected);

    let spotify = r#"<meta property="og:title" content="Tides"><meta property="og:description" content="Liv · Album · 1987 · 10 songs">"#;
    let found = card("https://open.spotify.com/album/5Z9i", spotify, None);
    let expected = ("album", Some("Tides"), Some("Liv"), None, Some(10));
    assert_eq!(line(&found), expected);

    let youtube = r#"<meta property="og:title" content="Low Tide"><meta property="og:description" content="Liv"><meta property="og:type" content="video.other">"#;
    let url = "https://music.youtube.com/watch?v=dQw4w9WgXcQ";
    let expected = ("song", Some("Low Tide"), Some("Liv"), None, None);
    assert_eq!(line(&card(url, youtube, None)), expected);
    let answer = r#"{"title":"Low Tide","author_name":"Liv - Topic"}"#;
    let answer = Some(("https://www.youtube.com/oembed", answer));
    assert_eq!(line(&card(url, youtube, answer)), expected);
    // What YouTube Music says about a list it doesn't have.
    let url = "https://music.youtube.com/playlist?list=OLAK5uy_a";
    let page = r#"<meta property="og:title" content="undefined">"#;
    assert_eq!(card(url, page, None).title, None);
}

#[test]
fn an_answer_about_the_album_or_the_newest_episode_does_not_rename_a_link() {
    let song = data(
        r#"{"@type":"MusicComposition","name":"Low Tide","url":"https://music.apple.com/us/song/low-tide/1",
            "audio":{"@type":"MusicRecording","duration":"PT4M18S","byArtist":[{"name":"Liv"}]}}"#,
    );
    let song =
        format!(r#"<meta property="og:title" content="Low Tide by Liv on Apple Music">{song}"#);
    let answer = r#"{"title":"Tides","author_name":"Liv"}"#;
    let found = card(
        "https://music.apple.com/us/album/low-tide/144?i=1",
        &song,
        Some(("https://music.apple.com/api/oembed", answer)),
    );
    let expected = ("song", Some("Low Tide"), Some("Liv"), Some(258), None);
    assert_eq!(line(&found), expected);

    let episode = format!(
        r#"<meta property="og:title" content="High water">{}"#,
        data(
            r#"{"@type":"PodcastEpisode","name":"High water","duration":"PT25M26S","datePublished":"2026-12-29",
            "url":"https://podcasts.apple.com/us/podcast/high-water/id1?i=2","partOfSeries":{"name":"The Tide"}}"#
        )
    );
    let answer = r#"{"title":"The Tide","author_name":"Harbour Radio"}"#;
    let from = "https://podcasts.apple.com/api/oembed";
    let url = "https://podcasts.apple.com/us/podcast/high-water/id1?i=2";
    let found = card(url, &episode, Some((from, answer)));
    let expected = (
        "episode",
        Some("High water"),
        Some("The Tide"),
        Some(1526),
        None,
    );
    assert_eq!(line(&found), expected);
    assert_eq!(found.details.published.as_deref(), Some("2026-12-29"));

    let show =
        r#"<meta property="og:title" content="The Tide"><meta itemprop="duration" content="3996">"#;
    let url = "https://podcasts.apple.com/us/podcast/the-tide/id1";
    let found = card(url, show, Some((from, answer)));
    let expected = ("show", Some("The Tide"), Some("Harbour Radio"), None, None);
    assert_eq!(line(&found), expected);

    let show = format!(
        r#"<meta property="og:title" content="The Tide">{}"#,
        data(
            r#"{"@type":"PodcastSeries","url":"https://open.spotify.com/show/3IM0","name":"The Tide","author":{"name":"Harbour Radio"}}"#
        )
    );
    let newest = r#"{"title":"High water"}"#;
    let from = "https://open.spotify.com/oembed";
    let found = card(
        "https://open.spotify.com/show/3IM0",
        &show,
        Some((from, newest)),
    );
    assert_eq!(line(&found), expected);
}

#[test]
fn a_podcast_episode_on_any_site_is_named_after_its_show() {
    let page = data(
        r#"{"@type":"PodcastEpisode","name":"High water","url":"https://radio.example/tide/9",
            "duration":"PT10M","partOfSeries":{"@type":"PodcastSeries","name":"The Tide"}}"#,
    );
    let found = card("https://radio.example/tide/9", &page, None);
    let expected = (
        "episode",
        Some("High water"),
        Some("The Tide"),
        Some(600),
        None,
    );
    assert_eq!(line(&found), expected);
}

#[test]
fn a_kick_channel_is_not_called_live() {
    let page = format!(
        r#"<meta property="og:title" content="Liv Live Stream - Watch Live on KICK">
        <meta property="og:description" content="Watch Liv live on KICK. 2.1M followers.">{}"#,
        data(
            r#"{"@graph":[{"@type":"ProfilePage","url":"https://kick.com/liv","name":"Liv's Profile",
            "mainEntity":{"@type":"Person","name":"Liv","description":"Boats and tides."}}]}"#
        )
    );
    let found = card("https://kick.com/liv", &page, None);
    assert_eq!(line(&found), ("channel", Some("Liv"), None, None, None));
    assert_eq!(found.description.as_deref(), Some("Boats and tides."));
    assert!(!format!("{found:?}").contains("Watch"));

    let page = format!(
        r#"<meta property="og:title" content="Low ti… - Liv VOD on KICK">{}"#,
        data(
            r#"{"@graph":[{"@type":"VideoObject","url":"https://kick.com/liv/videos/01a2","name":"Low tide, all day",
            "duration":"PT10H27M44S","creator":{"@id":"https://kick.com/liv#person"}},
            {"@type":"Person","@id":"https://kick.com/liv#person","name":"Liv"}]}"#
        )
    );
    let found = card("https://kick.com/liv/videos/01a2", &page, None);
    let expected = (
        "recording",
        Some("Low tide, all day"),
        Some("Liv"),
        Some(37664),
        None,
    );
    assert_eq!(line(&found), expected);
}

#[test]
fn a_stream_and_its_recording_are_told_apart() {
    let page = |more: &str| {
        format!(
            r#"<meta property="og:title" content="Harbour camera"><meta itemprop="duration" content="PT2026691M52S">{more}"#
        )
    };
    let url = "https://www.youtube.com/watch?v=jfKfPfyJRdk";
    let live = r#"<meta itemprop="isLiveBroadcast" content="True"><meta itemprop="startDate" content="2026-12-29">"#;
    let ended = format!(r#"{live}<meta itemprop="endDate" content="2026-12-30">"#);
    for (more, kind) in [("", "video"), (live, "stream"), (&ended, "recording")] {
        let found = card(url, &page(more), None);
        // Nothing lasts for years.
        assert_eq!(
            line(&found),
            (kind, Some("Harbour camera"), None, None, None)
        );
    }
    let found = |publication: &str| {
        let json = format!(
            r#"{{"@type":"VideoObject","name":"Harbour camera","url":"{url}","duration":"PT1H","publication":{publication}}}"#
        );
        card(url, &data(&json), None).details.kind.unwrap()
    };
    assert_eq!(found(r#"[{"isLiveBroadcast":true}]"#), "stream");
    assert_eq!(
        found(r#"{"isLiveBroadcast":true,"endDate":"2026-12-30"}"#),
        "recording"
    );
}

#[test]
fn peertube_is_known_by_what_its_page_says() {
    let page = |platform: &str, more: &str| {
        format!(
            r#"{platform}<meta property="og:title" content="Low tide"><meta property="og:type" content="video">{}"#,
            data(&format!(
                r#"{{"@type":"VideoObject","name":"Low tide","url":"https://tube.example/w/abc","author":{{"name":"Harbour"}}{more}}}"#
            ))
        )
    };
    let made = r#"<meta property="og:platform" content="PeerTube">"#;
    let url = "https://tube.example/w/abc";
    let long = r#","duration":"PT113S""#;
    let video = ("video", Some("Low tide"), Some("Harbour"), Some(113), None);
    assert_eq!(line(&card(url, &page(made, long), None)), video);
    let old = "https://tube.example/videos/watch/9c9d?start=20s";
    assert_eq!(line(&card(old, &page(made, long), None)), video);
    // Every version gives the length of a recording, and none of a stream.
    let stream = ("stream", Some("Low tide"), Some("Harbour"), None, None);
    assert_eq!(line(&card(url, &page(made, ""), None)), stream);
    // Another site keeps the kind it had.
    let other = card(url, &page("", long), None);
    assert_eq!(other.details.kind.as_deref(), Some("videoobject"));
    for (path, kind) in [
        ("w/p/abc", "playlist"),
        ("c/harbour/videos", "channel"),
        ("a/liv", "channel"),
    ] {
        let found = card(&format!("https://tube.example/{path}"), made, None);
        assert_eq!(found.details.kind.as_deref(), Some(kind));
    }
}

#[test]
fn dailymotion_is_described_by_its_public_answer() {
    let url = "https://www.dailymotion.com/video/x5e9eog?start=60";
    let page = "<title>Dailymotion</title>";
    let from = "https://api.dailymotion.com/video/x5e9eog";
    let answer = r#"{"title":"Low tide &amp; high","description":"One.<br />Two.","duration":40,"mode":"vod",
        "private":false,"thumbnail_720_url":"https://cdn.example/x.jpg","owner.screenname":"Harbour"}"#;
    let found = card(url, page, Some((from, answer)));
    let expected = (
        "video",
        Some("Low tide & high"),
        Some("Harbour"),
        Some(40),
        None,
    );
    assert_eq!(line(&found), expected);
    assert_eq!(found.description.as_deref(), Some("One. Two."));
    assert_eq!(found.image.as_deref(), Some("https://cdn.example/x.jpg"));
    let live = answer.replace("vod", "live").replace("40", "0");
    let found = card(url, page, Some((from, &live)));
    assert_eq!((line(&found).0, line(&found).3), ("stream", None));
    // Without an answer the page has only the name of the service.
    let private = answer.replace("\"private\":false", "\"private\":true");
    for answer in [private.as_str(), "{}", "[]", "no"] {
        assert_eq!(
            card(url, page, Some((from, answer))).title,
            None,
            "{answer}"
        );
    }
}

#[test]
fn a_mix_shows_the_cover_without_a_play_button() {
    let page = r#"<meta property="og:title" content="Low tide by Liv">
        <meta property="og:image" content="https://cdn.example/1200x630/play-button/a">"#;
    let answer = r#"{"title":"Low Tide","author_name":"Liv","thumbnail_url":"https://cdn.example/600x600/a"}"#;
    let from = "https://app.mixcloud.com/oembed/";
    let found = card(
        "https://www.mixcloud.com/Liv/low-tide/",
        page,
        Some((from, answer)),
    );
    assert_eq!(
        found.image.as_deref(),
        Some("https://cdn.example/600x600/a")
    );
    assert_eq!(
        found.alternates,
        ["https://cdn.example/1200x630/play-button/a"]
    );
    assert_eq!(line(&found).0, "mix");
}

#[test]
fn other_pages_are_left_alone() {
    let page = r#"<meta property="og:title" content="Twitch"><meta property="og:type" content="article">
        <meta name="author" content="Liv"><meta property="product:price:amount" content="5">
        <meta property="product:price:currency" content="NOK">"#;
    let found = card("https://news.example/twitch", page, None);
    assert_eq!(
        line(&found),
        ("article", Some("Twitch"), Some("Liv"), None, None)
    );
    assert_eq!(found.details.facts, ["NOK 5"]);
    // An account can have the name of the service it is on.
    let page = r#"<meta property="og:title" content="Twitch">"#;
    let title = |url: &str| card(url, page, None).title;
    assert_eq!(
        title("https://www.twitch.tv/twitch").as_deref(),
        Some("Twitch")
    );
    assert_eq!(title("https://www.twitch.tv/videos/123"), None);
}
