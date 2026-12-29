# Link metadata

What the server reads to fill a link card, and which source wins. The code is
in `crates/ss-server/src/previews/`: `parse.rs` for the page, `structured.rs`
for JSON-LD, `worker.rs` for oEmbed and known providers. Limits, address checks
and privacy are in [Security](../../security.md#9-link-previews-ssrf).

## Order

The first source that has a value wins.

| Field                | Order                                                                                                        |
| -------------------- | ------------------------------------------------------------------------------------------------------------ |
| Title                | oEmbed, Open Graph, Twitter, JSON-LD, `<title>`                                                              |
| Description          | Open Graph, Twitter, JSON-LD, `description`, oEmbed. For X and Bluesky posts, the text in oEmbed comes first |
| Picture              | Open Graph, its secure address, Twitter, JSON-LD, oEmbed. The rest are kept as alternatives                  |
| Site                 | Open Graph, oEmbed                                                                                           |
| Author               | oEmbed, `author` tags, `citation_author`, JSON-LD                                                            |
| Published            | `article:published_time` and citation tags, JSON-LD                                                          |
| Length               | oEmbed, video tags, JSON-LD                                                                                  |
| Kind                 | JSON-LD, Open Graph                                                                                          |
| Facts and start time | JSON-LD, then price tags                                                                                     |

When JSON-LD describes one thing, such as a product or a recipe, its first
two pictures are alternatives for the main one. A gallery or a post keeps its
pictures as separate photos, and those never stand in for each other.

The card always shows the host of the link that was shared, never a name the
page gave itself, and opens the link as it was written. When a redirect leads
to another site, the card names that site and adds “via” with the shared one.
Moving between a site and its subdomain, such as `www`, isn't mentioned, and
neither is a provider's own short link, such as `youtu.be`.

The date is left out for books, films, events, products and songs, where it is
the date of the thing and not of the page.

## Site icon

The server takes the icon the page declares that fits 18 points best: the
smallest of at least 48 pixels, or else the largest. An Apple touch icon counts
as 180 pixels. SVG and ICO files are skipped, because the server only draws
PNG, JPEG, WebP and GIF. It doesn't guess `/favicon.ico`. Without an icon the
card has a globe. Sites that Sideband has a drawing for keep it.

## Files

`files.rs` reads the headers of the response and never its body. The type comes
from `Content-Type`. The ending of the name decides only when that says
nothing, such as `application/octet-stream`. The name comes from
`Content-Disposition`, then the address. The size comes from `Content-Length`,
unless the response is compressed. Images and videos the app can show keep
their own cards. PDF titles and pages are
[issue 224](https://github.com/tommyri/sideband/issues/224).

## The thing a page is about

A page can describe an article, a clip in it and products beside it. Each
description scores points: its own address is the page (4), its name matches
the page's title (2), and it is more specific than an article (1, only on top
of a match). The highest wins, and the first one on a tie.

Without any match, a description is used only when it is the only one that
isn't a video, song, gallery or place, and the page isn't the front page. A
lone video doesn't turn a page that calls itself an article into a video.
Otherwise the card does without.

## Facts

| Kind            | Facts                                                                     |
| --------------- | ------------------------------------------------------------------------- |
| Recipe          | Total time, or preparation and cooking together. Servings                 |
| Product         | Brand, unless the title has it. Price, with “From” when there are several |
| Event           | Start time. “Cancelled”, “Postponed” or “New date”. Venue, or “Online”    |
| Book            | Year and pages. The app puts the author first                             |
| Film and series | Year, unless the title has it. First genre and length                     |

A price needs an amount above zero and a three-letter currency. Prices in
different currencies are left out. A start time with an offset is shown as
written, since doors open at the venue's time. Online events and times in UTC
are shown in the reader's time.

## No card

A page that only asks the visitor to sign in, or checks whether they are a
person, gets no card. That is judged by its title, and by being sent to an
address that ends in a login page. When the page refuses the server or is such
a page, a known oEmbed endpoint is asked instead: YouTube, X, Bluesky, TikTok,
Flickr, Vimeo, SoundCloud and Spotify. Only the public identifier is sent, so a
private share key never is.

To add a provider, check that its endpoint answers without a key, accept only
the public form of its links in `provider_endpoint`, and add a link to
`previews/public-links.txt`.

## Checking real sites

```sh
cargo test -p ss-server --lib live_preview_providers -- --ignored --nocapture
```

This contacts the sites in `previews/public-links.txt` and prints each card.
The last line counts cards and thumbnails separately. Sites change and some
refuse servers, so nothing fails on a miss.
