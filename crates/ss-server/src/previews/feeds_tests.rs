use reqwest::Url;

use super::{Card, read};

const SHOW: &str = "https://feeds.example/show.xml";

fn feed(xml: &str) -> Option<Card> {
    at(SHOW, xml)
}

fn at(url: &str, xml: &str) -> Option<Card> {
    let url = Url::parse(url).unwrap();
    read(xml, &url, &url)
}

fn rss(channel: &str) -> String {
    format!(r#"<?xml version="1.0"?><rss version="2.0"><channel>{channel}</channel></rss>"#)
}

fn kind(card: &Card) -> Option<&str> {
    card.details.kind.as_deref()
}

#[test]
fn a_podcast_is_described_by_its_feed_and_not_by_an_episode() {
    let card = feed(&rss(r#"
        <title>Low &amp; high tide</title>
        <link>https://tide.example</link>
        <description><![CDATA[The sea, <em>twice</em> a day.<br><a href="x">More</a>]]></description>
        <itunes:author>Liv Strand</itunes:author>
        <itunes:owner><itunes:email>liv@tide.example</itunes:email></itunes:owner>
        <itunes:image href="https://cdn.example/cover.jpg?w=1&amp;h=2"/>
        <image><url>https://cdn.example/small.jpg</url><title>Small</title></image>
        <item><title>First</title><itunes:author>Guest</itunes:author>
          <description>About one episode</description>
          <itunes:image href="https://cdn.example/episode.jpg"/>
          <enclosure url="https://cdn.example/1.mp3" length="1" type="audio/mpeg"/></item>"#))
    .unwrap();
    assert_eq!(card.title.as_deref(), Some("Low & high tide"));
    assert_eq!(
        card.description.as_deref(),
        Some("The sea, twice a day. More")
    );
    assert_eq!(kind(&card), Some("show"));
    assert_eq!(card.details.author.as_deref(), Some("Liv Strand"));
    assert_eq!(
        card.image.as_deref(),
        Some("https://cdn.example/cover.jpg?w=1&h=2")
    );
    assert_eq!(card.alternates, ["https://cdn.example/small.jpg"]);
    // Nothing of an episode, a mail address or an enclosure.
    let all = format!("{card:?}");
    for text in ["First", "Guest", "episode", "mp3", "liv@"] {
        assert!(!all.contains(text), "{text}");
    }
}

#[test]
fn atom_and_older_feeds_are_read_too() {
    for xml in [
        r#"<?xml version="1.0" encoding="utf-8"?><!-- made by hand -->
        <feed xmlns="http://www.w3.org/2005/Atom"><title type="text">Notes</title>
        <subtitle>From the pier</subtitle><author><name>Liv</name></author>
        <logo>/logo.png</logo><entry><title>One</title><author><name>Guest</name></author>
        <link rel="enclosure" type="image/png" href="/one.png"/></entry></feed>"#,
        r#"<atom:feed xmlns:atom="http://www.w3.org/2005/Atom"><atom:title>Notes</atom:title>
        <atom:subtitle>From the pier</atom:subtitle><atom:author><atom:name>Liv</atom:name>
        </atom:author><atom:logo>/logo.png</atom:logo></atom:feed>"#,
        r#"<rdf:RDF xmlns="http://purl.org/rss/1.0/"><channel><title>Notes</title>
        <description>From the pier</description><dc:creator>Liv</dc:creator>
        <image><url>/logo.png</url></image></channel><item><title>One</title></item></rdf:RDF>"#,
    ] {
        let card = feed(xml).unwrap();
        assert_eq!(card.title.as_deref(), Some("Notes"), "{xml}");
        assert_eq!(card.description.as_deref(), Some("From the pier"));
        assert_eq!(card.details.author.as_deref(), Some("Liv"));
        assert_eq!(kind(&card), Some("feed"));
        assert_eq!(
            card.image.as_deref(),
            Some("https://feeds.example/logo.png")
        );
    }
}

#[test]
fn pages_and_other_xml_are_not_feeds() {
    for body in [
        "<!doctype html><title>Notes</title>",
        r#"<?xml version="1.0"?><!DOCTYPE html><html><head><title>Notes</title></head></html>"#,
        r#"<?xml version="1.0"?><svg><title>Notes</title></svg>"#,
        "<!-- hello --><html><rss><channel><title>No</title></channel></rss></html>",
        "<?xml",
        "",
        "rss",
    ] {
        assert!(feed(body).is_none(), "{body}");
    }
}

#[test]
fn declared_entities_are_dropped_and_never_expanded() {
    let bomb = r#"<?xml version="1.0"?>
      <!DOCTYPE rss [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;">
        <!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;"><!ENTITY file SYSTEM "file:///etc/passwd">
        <!ENTITY % remote SYSTEM "http://127.0.0.1/evil.dtd"> %remote;]>
      <rss><channel><title>Safe &c;&file;&amp; sound</title><description>&file;</description>
        <itunes:image href="https://cdn.example/&file;.png"/></channel></rss>"#;
    let card = feed(bomb).unwrap();
    assert_eq!(card.title.as_deref(), Some("Safe & sound"));
    let all = format!("{card:?}");
    assert!(!all.contains("aaaa") && !all.contains("passwd") && !all.contains("127.0.0.1"));
    assert_eq!(card.description, None);
}

#[test]
fn hostile_and_broken_feeds_are_bounded() {
    let deep = format!("<rss><channel>{}", "<a>".repeat(200_000));
    assert_eq!(feed(&deep).unwrap().title, None);
    let wide = rss(&format!(
        "{}<title>Late</title>",
        "<category>x</category>".repeat(50_000)
    ));
    assert_eq!(feed(&wide).unwrap().title, None);
    let long = rss(&format!("<title>{}</title>", "é".repeat(400_000)));
    assert_eq!(feed(&long).unwrap().title.unwrap().chars().count(), 300);
    let tags = rss(&format!(
        "<itunes:image {} href='https://cdn.example/a.png'/><title>Wide</title>",
        "a='b' ".repeat(50_000)
    ));
    let card = feed(&tags).unwrap();
    assert_eq!((card.title.as_deref(), card.image), (Some("Wide"), None));
    // Cut off at the page limit, or put together badly.
    for (channel, title) in [
        ("<title>Notes</title><description><![CDATA[never", "Notes"),
        ("<title>Salt & pepper</title><b></i></u>", "Salt & pepper"),
        ("<title>Notes</title></nope></nope>", "Notes"),
    ] {
        let card = feed(&format!("<rss><channel>{channel}")).unwrap();
        assert_eq!(card.title.as_deref(), Some(title), "{channel}");
    }
    // Only web addresses, and no text that turns a card around.
    let card = feed(&rss(
        "<title>\u{202e}Notes</title><itunes:image href='javascript:alert(1)'/>
         <image><url>file:///etc/passwd</url></image>",
    ))
    .unwrap();
    assert_eq!(card.title.as_deref(), Some("Notes"));
    assert_eq!((card.image, card.alternates.len()), (None, 0));
}

#[test]
fn only_the_first_items_are_looked_at() {
    let item = "<item><enclosure type='text/plain'/></item>";
    let audio = "<item><enclosure type='audio/mpeg'/></item>";
    let show = |items: String| {
        let card = feed(&rss(&format!("<title>Notes</title>{items}"))).unwrap();
        card.details.kind.unwrap()
    };
    assert_eq!(show(item.repeat(2) + audio), "show");
    assert_eq!(show(item.repeat(3) + audio), "feed");
}

#[test]
fn the_key_in_a_private_address_never_reaches_the_card() {
    let channel = |key: &str| {
        rss(&format!(
            "<title>Tide, for members</title>
             <description>Your own address is https://feeds.example/{key}</description>
             <itunes:author>{key}</itunes:author>
             <itunes:image href='https://cdn.example/cover.jpg?for={key}'/>
             <image><url>https://cdn.example/plain.jpg</url></image>
             <itunes:category text='News'/>"
        ))
    };
    for (url, key) in [
        ("https://feeds.example/rss/tide?auth=hunter", "hunter"),
        (
            "https://feeds.example/tide?token=Ab12Cd34Ef56Gh78",
            "ab12cd34ef56gh78",
        ),
        (
            "https://feeds.example/p/8f3c2a9d41b7/feed.xml",
            "8f3c2a9d41b7",
        ),
        ("https://feeds.example/p/dGlkZXBvb2w.rss", "dGlkZXBvb2w"),
        ("https://feeds.example/p/x?id=a%2Fb1c2d3", "a%2Fb1c2d3"),
        ("https://feeds.example/p/x?id=a%2Fb1c2d3", "a/b1c2d3"),
    ] {
        let card = at(url, &channel(key)).unwrap();
        assert_eq!(card.title.as_deref(), Some("Tide, for members"), "{url}");
        assert_eq!(card.image.as_deref(), Some("https://cdn.example/plain.jpg"));
        assert_eq!(
            (card.description, card.details.author),
            (None, None),
            "{url}"
        );
    }
    // A title with the whole key in it is no title.
    let url = "https://feeds.example/tide?token=Ab12Cd34Ef56Gh78";
    let xml = rss("<title>Tide Ab12Cd34Ef56Gh78</title>");
    assert_eq!(at(url, &xml).unwrap().title, None);
    // The name of a show in its address is not a key.
    let card = at(
        "https://feeds.example/Radio538",
        &rss("<title>Radio538</title><description>News</description>"),
    )
    .unwrap();
    assert_eq!(card.title.as_deref(), Some("Radio538"));
    assert_eq!(card.description.as_deref(), Some("News"));
    // The address before a redirect counts too.
    let (from, to) = (
        Url::parse("https://short.example/9f8e7d6c5b4a").unwrap(),
        Url::parse(SHOW).unwrap(),
    );
    let xml = rss("<title>Tide</title><description>9f8e7d6c5b4a</description>");
    assert_eq!(read(&xml, &to, &from).unwrap().description, None);
}

#[test]
fn an_unlisted_feed_says_nothing_about_its_subscriber() {
    let card = feed(&rss("<title>Tide</title><itunes:block>Yes</itunes:block>
         <description>A private feed for Liv</description>
         <itunes:author>liv@tide.example</itunes:author>"))
    .unwrap();
    assert_eq!(card.title.as_deref(), Some("Tide"));
    assert_eq!((card.description, card.details.author), (None, None));
}
