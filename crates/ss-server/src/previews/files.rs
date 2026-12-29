//! What a link to a file says about it. Only the response's headers are used,
//! so a file is never downloaded for its card.

use reqwest::{
    Url,
    header::{
        CONTENT_DISPOSITION, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, HeaderMap, HeaderName,
    },
};

use super::text::clip;

const NAME_CHARS: usize = 180;

/// Format, what it is, its media types and its endings. The first ending is
/// the usual one. A vague media type leaves the choice to the ending.
type Row = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);
#[rustfmt::skip]
const KNOWN: &[Row] = &[
    ("PDF", "PDF document", &["application/pdf", "application/x-pdf"], &["pdf"]),
    ("MP3", "Audio", &["audio/mpeg", "audio/mp3"], &["mp3"]),
    ("OGG", "Audio", &["audio/ogg", "application/ogg"], &["ogg", "oga"]),
    ("OPUS", "Audio", &["audio/opus"], &["opus"]),
    ("WAV", "Audio", &["audio/wav", "audio/x-wav", "audio/wave", "audio/vnd.wave"], &["wav"]),
    ("FLAC", "Audio", &["audio/flac", "audio/x-flac"], &["flac"]),
    ("M4A", "Audio", &["audio/mp4", "audio/x-m4a"], &["m4a"]),
    ("AAC", "Audio", &["audio/aac"], &["aac"]),
    ("JPG", "JPEG image", &["image/jpeg"], &["jpg", "jpeg"]),
    ("PNG", "PNG image", &["image/png"], &["png"]),
    ("GIF", "GIF image", &["image/gif"], &["gif"]),
    ("WEBP", "WebP image", &["image/webp"], &["webp"]),
    ("SVG", "SVG image", &["image/svg+xml"], &["svg"]),
    ("AVIF", "Image", &["image/avif"], &["avif"]),
    ("HEIC", "Image", &["image/heic", "image/heif"], &["heic", "heif"]),
    ("TIFF", "Image", &["image/tiff"], &["tiff", "tif"]),
    ("MP4", "Video", &["video/mp4"], &["mp4", "m4v"]),
    ("WEBM", "Video", &["video/webm"], &["webm"]),
    ("MOV", "Video", &["video/quicktime"], &["mov"]),
    ("MKV", "Video", &["video/x-matroska", "video/matroska"], &["mkv"]),
    ("ZIP", "Zip archive", &["application/zip", "application/x-zip-compressed"], &["zip"]),
    ("7Z", "Archive", &["application/x-7z-compressed"], &["7z"]),
    ("RAR", "Archive", &["application/vnd.rar", "application/x-rar-compressed"], &["rar"]),
    ("TAR", "Archive", &["application/x-tar"], &["tar"]),
    ("GZ", "Archive", &["application/gzip", "application/x-gzip"], &["gz", "tgz"]),
    ("XZ", "Archive", &["application/x-xz"], &["xz"]),
    ("DOCX", "Document", &["application/vnd.openxmlformats-officedocument.wordprocessingml.document"], &["docx"]),
    ("DOC", "Document", &["application/msword"], &["doc"]),
    ("ODT", "Document", &["application/vnd.oasis.opendocument.text"], &["odt"]),
    ("RTF", "Document", &["application/rtf", "text/rtf"], &["rtf"]),
    ("XLSX", "Spreadsheet", &["application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"], &["xlsx"]),
    ("XLS", "Spreadsheet", &["application/vnd.ms-excel"], &["xls"]),
    ("ODS", "Spreadsheet", &["application/vnd.oasis.opendocument.spreadsheet"], &["ods"]),
    ("CSV", "Spreadsheet", &["text/csv"], &["csv"]),
    ("PPTX", "Presentation", &["application/vnd.openxmlformats-officedocument.presentationml.presentation"], &["pptx"]),
    ("PPT", "Presentation", &["application/vnd.ms-powerpoint"], &["ppt"]),
    ("ODP", "Presentation", &["application/vnd.oasis.opendocument.presentation"], &["odp"]),
    ("EPUB", "E-book", &["application/epub+zip"], &["epub"]),
    ("ISO", "Disk image", &["application/x-iso9660-image"], &["iso"]),
    ("DMG", "Installer", &["application/x-apple-diskimage"], &["dmg"]),
    ("PKG", "Installer", &["application/vnd.apple.installer+xml"], &["pkg"]),
    ("EXE", "Installer", &["application/x-msdownload", "application/vnd.microsoft.portable-executable"], &["exe"]),
    ("MSI", "Installer", &["application/x-msi"], &["msi"]),
    ("DEB", "Installer", &["application/vnd.debian.binary-package"], &["deb"]),
    ("RPM", "Installer", &["application/x-rpm"], &["rpm"]),
    ("APK", "Installer", &["application/vnd.android.package-archive"], &["apk"]),
];

/// A file a link leads to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LinkedFile {
    /// `image` or `video` when the app can show it, and `file` otherwise.
    pub shown: &'static str,
    /// What it is called.
    pub name: String,
    /// Short name of the format, such as `PDF`.
    pub format: String,
    /// What it is, in words.
    pub about: &'static str,
    /// Bytes, when the site says.
    pub size: Option<u64>,
}

/// What a response holds.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Content {
    /// Text to read.
    Page,
    /// JSON to read.
    Json,
    /// A file, which stays where it is.
    File(LinkedFile),
    /// Something without a card.
    Other,
}

/// Tells a page from a file by its headers and address.
pub(super) fn content(headers: &HeaderMap, url: &Url) -> Content {
    let value = |name: HeaderName| headers.get(name).and_then(|value| value.to_str().ok());
    let mime = value(CONTENT_TYPE)
        .and_then(|value| value.split(';').next())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if mime.contains("json") {
        return Content::Json;
    }
    if matches!(
        mime.as_str(),
        "text/html" | "application/xhtml+xml" | "text/xml" | "application/xml"
    ) {
        return Content::Page;
    }
    // Someone's calendar. Only its owner can say who should see it.
    if mime == "text/calendar" {
        return Content::Other;
    }
    // Header values are bytes, and some sites send a name as plain UTF-8.
    let disposition = headers
        .get(CONTENT_DISPOSITION)
        .map(|value| String::from_utf8_lossy(value.as_bytes()));
    let given = disposition.as_deref().and_then(filename);
    let name = given.clone().or_else(|| last_part(url));
    let ending = name.as_deref().and_then(ending);
    let known = KNOWN
        .iter()
        .find(|(_, _, mimes, _)| mimes.contains(&mime.as_str()));
    let unclear = matches!(
        mime.as_str(),
        "" | "text/plain"
            | "application/octet-stream"
            | "application/binary"
            | "binary/octet-stream"
            | "application/download"
            | "application/force-download"
            | "application/x-download"
    );
    let known = known.or_else(|| {
        let ending = ending.as_deref().filter(|_| unclear)?;
        KNOWN.iter().find(|(.., endings)| endings.contains(&ending))
    });
    let upper = || ending.as_deref().map(str::to_ascii_uppercase);
    let (format, about) = if let Some((format, about, ..)) = known {
        ((*format).to_owned(), *about)
    } else if mime == "text/plain" || mime.is_empty() || mime.starts_with("text/") {
        match upper() {
            // A page that is sent as text.
            None => return Content::Page,
            Some(ending) if matches!(ending.as_str(), "HTML" | "HTM" | "PHP" | "JSON") => {
                return Content::Page;
            }
            Some(_) if mime.is_empty() => return Content::Page,
            Some(ending) => (ending, "Text file"),
        }
    } else {
        let about = match mime.split('/').next() {
            Some("audio") => "Audio",
            Some("video") => "Video",
            Some("image") => "Image",
            _ if given.is_some() || ending.is_some() => "File",
            _ => return Content::Other,
        };
        (upper().unwrap_or_else(|| "FILE".into()), about)
    };
    let size = value(CONTENT_LENGTH)
        .filter(|_| !headers.contains_key(CONTENT_ENCODING))
        .and_then(|value| value.trim().parse().ok())
        .filter(|size| *size > 0);
    Content::File(LinkedFile {
        shown: match mime.as_str() {
            "image/jpeg" | "image/png" | "image/webp" | "image/gif" => "image",
            "video/mp4" | "video/webm" => "video",
            _ => "file",
        },
        name: name.unwrap_or_else(|| about.to_owned()),
        format,
        about,
        size,
    })
}

/// The format of a file and what it is, from its name alone.
pub(super) fn named(name: &str) -> Option<(&'static str, &'static str)> {
    let ending = ending(name)?;
    KNOWN
        .iter()
        .find(|(.., endings)| endings.contains(&ending.as_str()))
        .map(|(format, about, ..)| (*format, *about))
}

/// The name in a `Content-Disposition`. The encoded form wins, since the other
/// one is a fallback for old browsers.
fn filename(value: &str) -> Option<String> {
    let mut plain = None;
    for part in parameters(value) {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "filename*" => {
                if let Some((charset, rest)) = value.split_once('\'')
                    && charset.eq_ignore_ascii_case("utf-8")
                    && let Some((_, name)) = rest.split_once('\'')
                    && let Some(name) = tidy(&decoded(name))
                {
                    return Some(name);
                }
            }
            "filename" => plain = tidy(&value.trim_matches('"').replace("\\\"", "\"")),
            _ => {}
        }
    }
    plain
}

/// Splits at each `;` outside quotes.
fn parameters(value: &str) -> impl Iterator<Item = &str> {
    let (mut quoted, mut escaped) = (false, false);
    value.split(move |c| {
        let inside = quoted;
        if c == '"' && !escaped {
            quoted = !quoted;
        }
        escaped = c == '\\' && !escaped;
        c == ';' && !inside
    })
}

/// The last part of an address that has a name.
fn last_part(url: &Url) -> Option<String> {
    url.path_segments()?
        .rev()
        .find(|part| !part.is_empty())
        .and_then(|part| tidy(&decoded(part)))
}

fn decoded(value: &str) -> String {
    percent_encoding::percent_decode_str(value)
        .decode_utf8_lossy()
        .into_owned()
}

/// A name without folders or characters that reorder text.
fn tidy(name: &str) -> Option<String> {
    let name = name.rsplit(['/', '\\']).next()?;
    clip(Some(name.to_owned()), NAME_CHARS)
}

/// `pdf` in `report.PDF`. Version numbers such as `v1.2` have no ending.
fn ending(name: &str) -> Option<String> {
    let (stem, ending) = name.rsplit_once('.')?;
    (!stem.is_empty()
        && (1..=5).contains(&ending.len())
        && ending.bytes().all(|c| c.is_ascii_alphanumeric())
        && ending.bytes().any(|c| c.is_ascii_alphabetic()))
    .then(|| ending.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

    use super::{Content, LinkedFile, Url, content, filename};

    fn read(path: &str, headers: &[(&str, &str)]) -> Content {
        let mut map = HeaderMap::new();
        for (name, value) in headers {
            map.insert(
                HeaderName::from_bytes(name.as_bytes()).unwrap(),
                HeaderValue::from_bytes(value.as_bytes()).unwrap(),
            );
        }
        content(
            &map,
            &Url::parse(&format!("https://files.example/{path}")).unwrap(),
        )
    }

    fn file(path: &str, headers: &[(&str, &str)]) -> LinkedFile {
        match read(path, headers) {
            Content::File(file) => file,
            other => panic!("{path}: {other:?}"),
        }
    }

    #[test]
    fn the_type_comes_from_the_site_and_the_ending_only_fills_in() {
        for (path, mime, format, about, shown) in [
            ("a/r.pdf", "application/pdf", "PDF", "PDF document", "file"),
            (
                "get?id=4",
                "Application/PDF; x=y",
                "PDF",
                "PDF document",
                "file",
            ),
            ("song.ogg", "application/ogg", "OGG", "Audio", "file"),
            ("song", "audio/x-new", "FILE", "Audio", "file"),
            ("logo.svg", "image/svg+xml", "SVG", "SVG image", "file"),
            ("pier.jpg", "image/jpeg", "JPG", "JPEG image", "image"),
            ("clip.mp4", "video/mp4", "MP4", "Video", "video"),
            (
                "setup.dmg",
                "application/octet-stream",
                "DMG",
                "Installer",
                "file",
            ),
            (
                "data.blend",
                "application/octet-stream",
                "BLEND",
                "File",
                "file",
            ),
            ("rfc2549.txt", "text/plain", "TXT", "Text file", "file"),
            ("notes.md", "text/markdown", "MD", "Text file", "file"),
            // A name can't make a program look like a document.
            (
                "invoice.pdf",
                "application/x-msdownload",
                "EXE",
                "Installer",
                "file",
            ),
        ] {
            let file = file(path, &[("content-type", mime)]);
            assert_eq!(
                (file.format.as_str(), file.about, file.shown),
                (format, about, shown),
                "{path} {mime}"
            );
        }
    }

    #[test]
    fn pages_and_answers_are_not_files() {
        for (path, mime, wanted) in [
            ("report.pdf", "text/html", Content::Page),
            ("page", "text/plain", Content::Page),
            ("page.html", "text/plain", Content::Page),
            ("v1.2", "text/plain", Content::Page),
            ("oembed.json", "text/plain", Content::Page),
            ("feed.xml", "application/xml", Content::Page),
            ("data", "application/ld+json", Content::Json),
            ("data", "application/octet-stream", Content::Other),
            ("app", "application/wasm", Content::Other),
        ] {
            assert_eq!(
                read(path, &[("content-type", mime)]),
                wanted,
                "{path} {mime}"
            );
        }
        assert_eq!(read("archive.zip2", &[]), Content::Page);
    }

    #[test]
    fn names_are_readable_and_cannot_mislead() {
        let name = |path: &str, disposition: Option<&str>| {
            let mut headers = vec![("content-type", "application/zip")];
            headers.extend(disposition.map(|value| ("content-disposition", value)));
            file(path, &headers).name
        };
        assert_eq!(name("a/Fjord%20photos.zip?x=1", None), "Fjord photos.zip");
        assert_eq!(name("folder/", None), "folder");
        assert_eq!(name("", None), "Zip archive");
        // GitHub names the file only here.
        let given = Some("attachment; filename=Hello-World-master.zip");
        assert_eq!(
            name("zip/refs/heads/master", given),
            "Hello-World-master.zip"
        );
        let given = Some(r#"attachment; filename="../../etc/a;b.zip""#);
        assert_eq!(name("x", given), "a;b.zip");
        assert_eq!(name("%E2%80%AEpiz.exe.zip", None), "piz.exe.zip");
        assert_eq!(
            filename("attachment; filename=\"b.zip\"; filename*=UTF-8''bl%C3%A5.zip").as_deref(),
            Some("blå.zip")
        );
        for broken in [
            "",
            "attachment",
            "filename",
            "filename*=x",
            "filename=\"\"",
            ";;;=",
        ] {
            assert_eq!(filename(broken), None, "{broken}");
        }
    }

    #[test]
    fn a_size_is_given_only_when_it_is_the_size_of_the_file() {
        let size = |headers: &[(&str, &str)]| {
            let all = [&[("content-type", "application/pdf")], headers].concat();
            file("a.pdf", &all).size
        };
        assert_eq!(size(&[("content-length", "2400000")]), Some(2_400_000));
        assert_eq!(size(&[]), None);
        assert_eq!(size(&[("content-length", "0")]), None);
        assert_eq!(size(&[("content-length", "-4")]), None);
        assert_eq!(
            size(&[("content-length", "90"), ("content-encoding", "gzip")]),
            None
        );
    }
}
