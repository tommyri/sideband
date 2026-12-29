# Link metadata

What the server reads to fill a link card, and which source wins. The code is
in `crates/ss-server/src/previews/`: `parse.rs` for the page, `structured.rs`
for JSON-LD, `worker.rs` for oEmbed and known providers. Maps, documents, code,
papers and events have [modules of their own](#maps-documents-code-papers-and-events).
Limits, address checks and privacy are in [Security](../../security.md#9-link-previews-ssrf).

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
their own cards. The title and pages inside a PDF aren't read.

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

## Maps, documents, code, papers and events

These modules run after the general fields are read, and only correct or add
to them. Text and pictures that a site gives every page are dropped, since they
say nothing about the link.

| Module             | Reads                                                                                                       | Card has                                                                                   |
| ------------------ | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| `apple_maps.rs`    | The page and the address                                                                                    | Place and address, or a route. A map when it marks the place or lies where the link points |
| `openstreetmap.rs` | The page title and the address                                                                              | Place name or position, or a route. No picture                                             |
| `documents.rs`     | The page of Google Docs, Sheets, Slides, Forms and Drive, Dropbox and Notion. The oEmbed endpoint for Figma | Title, type and the public cover                                                           |
| `code.rs`          | The page of GitLab, Codeberg and other Forgejo sites, GitHub Gist and Pastebin                              | Title, number and project, author, and a short excerpt                                     |
| `papers.rs`        | The arXiv page, also for a link to its PDF. Citation data for a DOI, and the publisher's page               | Title, authors, journal, date and a short abstract                                         |
| `events.rs`        | The page of a public Google Calendar event. The address of a link that adds an event to a calendar          | Title, start time and place                                                                |

- Whether an issue is open or a merge request is merged is left out. A card is
  made once and would keep saying what was true that day.
- An excerpt of code has at most 8 lines of 120 characters, with its line
  breaks. It is plain text like every other description. A full card shows the
  lines in a block and cuts long ones at the edge. A small card has the file
  name instead.
- A DOI is looked up at `doi.org`, which sends the request on to the agency
  that registered it, such as Crossref or DataCite. That works without a key
  and also when the publisher turns servers away. Crossref can be slow, so this
  request has 10 seconds. The publisher's page adds a description and picture
  when it has the same title.
- An event keeps its time zone in `starts`, and the card adds it to the time,
  such as “20:00 UTC+2”. A time in UTC, or of something online, is shown in
  the reader's own zone. When a calendar link names a zone
  instead of an offset, the city is a fact, such as “Oslo time”.
- Text after `?` in the addresses of a Google Calendar description is cut,
  because it can be the password of a meeting.

### What providers don't give

Seen on 29 December 2026, without an account or a key.

| Provider                                       | Limit                                                                                                                                  |
| ---------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| OpenStreetMap                                  | No picture of a place. A view shared as `#map=` gets the card of the front page, because the server never sees that part of a link     |
| Apple Maps, Google Maps                        | A search without a position has a map of the area around the server, which is dropped                                                  |
| OneDrive                                       | More redirects than allowed, then a page drawn by a script. No card                                                                    |
| Notion                                         | The same words for a public, private or missing page. No card                                                                          |
| Google Docs and Drive                          | A private file asks for sign-in or answers with an error. No card. A cover can be gone while its address is still in the page          |
| Dropbox                                        | A file without its key, or one that was deleted, has no card. A folder has only a name                                                 |
| Figma                                          | Community files refuse servers, and oEmbed doesn't know them. No card                                                                  |
| GitLab                                         | A private project looks like one that doesn't exist. Snippets give no code                                                             |
| Codeberg                                       | Its picture is a drawing of the title and that day's number of comments, which is dropped                                              |
| Pastebin                                       | A raw paste has no title. No card. An expired one answers with an error                                                                |
| Nature, Science, ACM, Springer, Elsevier, IEEE | The page refuses servers or has nothing usable. The DOI still gives title, authors, journal and year. An abstract only when registered |
| arXiv, Zenodo                                  | No picture of the paper, only a logo                                                                                                   |
| Google Calendar                                | A private event asks for sign-in. A booking page has a title and the host's portrait                                                   |

## No card

A page that only asks the visitor to sign in, or checks whether they are a
person, gets no card. That is judged by its title, and by being sent to an
address that ends in a login page. When the page refuses the server or is such
a page, a known oEmbed endpoint is asked instead: YouTube, X, Bluesky, TikTok,
Flickr, Vimeo, SoundCloud, Spotify and Figma. Only the public identifier is
sent, so a private share key never is.

Neither does a link that could answer an invitation or read someone's calendar.
The server never requests one: `events.rs` checks every address, also after a
redirect. A calendar file that is served from an ordinary address is left
unread.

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
