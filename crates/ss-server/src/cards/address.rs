//! Addresses in a card.
//!
//! The rewritten address is what is stored, so the site a reader sees next to
//! a button is the one the browser opens: the host is in ASCII and there is
//! one way to read it.

use std::net::IpAddr;

use reqwest::Url;

/// Longest address, as written and as stored.
const MAX: usize = 2048;
/// Names that only mean something on a private network.
const PRIVATE: [&str; 5] = [".localhost", ".local", ".internal", ".home.arpa", ".lan"];

/// A button's address: https on any port, private networks included.
pub(super) fn link(raw: &str) -> Result<String, String> {
    parse(raw).map(String::from)
}

/// A picture's address: https on port 443 and not visibly private. The
/// fetch checks what the name resolves to.
pub(super) fn picture(raw: &str) -> Result<String, String> {
    let url = parse(raw)?;
    if url.port_or_known_default() != Some(443) {
        return Err("must use the usual port, 443".into());
    }
    if url.host_str().is_none_or(private) {
        return Err("is a private address. Pictures must be on the public internet".into());
    }
    Ok(url.into())
}

fn parse(raw: &str) -> Result<Url, String> {
    const INVALID: &str = "is not a valid address";
    if raw.chars().count() > MAX {
        return Err(format!("must be at most {MAX} characters"));
    }
    let Some(rest) = raw
        .get(..8)
        .filter(|scheme| scheme.eq_ignore_ascii_case("https://"))
        .and(raw.get(8..))
    else {
        return Err("must start with https://".into());
    };
    // A browser drops some of these and reads a backslash as a slash.
    if raw
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
        || rest.starts_with('/')
    {
        return Err(INVALID.into());
    }
    let site = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if site.contains('@') {
        return Err("can't have a username or password in it".into());
    }
    let url = Url::parse(raw).map_err(|_| INVALID)?;
    if url.host_str().is_none_or(str::is_empty) {
        return Err(INVALID.into());
    }
    if url.as_str().len() > MAX {
        return Err(format!(
            "is {} characters once it is encoded. It can have {MAX}",
            url.as_str().len()
        ));
    }
    Ok(url)
}

fn private(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<IpAddr>() {
        return !ss_net::public_address::is_public(ip);
    }
    let name = host.trim_end_matches('.');
    !name.contains('.') || PRIVATE.iter().any(|end| name.ends_with(end))
}
