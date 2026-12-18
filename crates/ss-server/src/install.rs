//! Optional public build identity supplied by the paired alpha workflow.
//! Never construct this link from a request, a server setting or an invite.

pub(crate) struct Release<'a> {
    pub url: &'a str,
    pub revision: &'a str,
}

pub(crate) fn release() -> Option<Release<'static>> {
    parse(option_env!("SIDEBAND_INSTALL_URL")?)
}

// Keep the HTML attribute value safe even for locally supplied build flags.
fn parse(url: &str) -> Option<Release<'_>> {
    let (host, path) = url.strip_prefix("https://")?.split_once("/download/")?;
    let revision = path.strip_suffix('/')?;
    let (_, tld) = host.rsplit_once('.')?;
    if host.len() > 253
        || tld.len() < 2
        || !tld.bytes().all(|b| b.is_ascii_lowercase())
        || matches!(
            tld,
            "localhost" | "local" | "localdomain" | "lan" | "internal" | "home" | "arpa" | "onion"
        )
        || host.split('.').any(|label| {
            !(1..=63).contains(&label.len())
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        || revision.len() != 40
        || !revision
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return None;
    }
    Some(Release { url, revision })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fixed_public_revision_path_can_enter_an_invitation() {
        let revision = "1234567890abcdef1234567890abcdef12345678";
        let url = format!("https://get.example/download/{revision}/");
        assert_eq!(parse(&url).unwrap().revision, revision);
        for invalid in [
            String::new(),
            url.replace("https:", "http:"),
            url.replace("get.", "other.example@get."),
            url.replace("get.example", "127.0.0.1"),
            url.replace("get.example", "host.local"),
            url.replace("get.example", "host:8443"),
            url.replace("get.example", "unqualified"),
            url.replace("get.", "get.\""),
            url.replace(revision, "abcd"),
            url.replace(revision, &revision.to_uppercase()),
            url.replace("/download/", "/other/download/"),
            format!("{url}?code=x"),
            format!("{url}#fragment"),
        ] {
            assert!(parse(&invalid).is_none());
        }
    }
}
