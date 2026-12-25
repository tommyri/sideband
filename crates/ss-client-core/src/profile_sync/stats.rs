//! Encrypted parts of a member's stats, kept next to their profile copy.
//!
//! A part is a format byte, a random 96-bit nonce and ChaCha20-Poly1305
//! ciphertext with its tag. Inside are the length of the compressed part, the
//! part and zeros up to a step of 4 KiB, so its exact size does not show. The
//! key is made from the membership root for this purpose and server only, and
//! the server sees a keyed hash instead of the computer and the month.

use super::{RelayAccess, RelayCopy, RelayKey, relay_error, revision};
use crate::{
    Error,
    http::read_bounded,
    stats::{Month, MonthError, PartId, pack, unpack},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Method, StatusCode, header};
use ring::{aead, hmac};
use serde::Deserialize;
use ss_net::pins::ServerId;

const PATH: &str = "api/v1/profile-sync/stats";
const PURPOSE: &[u8] = b"Sideband/v1/encrypted-stats\0";
const NAMES: &[u8] = b"Sideband/v1/stats-part-names\0";
const FORMAT: u8 = 1;
const STEP: usize = 4096;
const MAX_PART: usize = 512 * 1024;
/// Format byte, nonce, length and tag.
const OVERHEAD: usize = 1 + 12 + 4 + 16;
/// More than the names of every part that fits on a server.
const MAX_LIST: usize = 512 * 1024;

/// The server has no room for another part.
pub const STATS_FULL: &str = "This sync server has no room for more stats.";

/// The keys for one server. The root is not retained.
pub(super) struct StatsKey {
    key: aead::LessSafeKey,
    names: hmac::Key,
}

impl StatsKey {
    pub(super) fn new(root: &[u8; 32], server: &ServerId) -> Result<Self, Error> {
        let root = hmac::Key::new(hmac::HMAC_SHA256, root);
        let derive = |purpose: &[u8]| {
            let mut mac = hmac::Context::with_key(&root);
            mac.update(purpose);
            mac.update(server.as_str().as_bytes());
            mac.sign()
        };
        let key = aead::UnboundKey::new(&aead::CHACHA20_POLY1305, derive(PURPOSE).as_ref())
            .map_err(|_| Error::Protocol("could not derive the stats encryption key"))?;
        Ok(Self {
            key: aead::LessSafeKey::new(key),
            names: hmac::Key::new(hmac::HMAC_SHA256, derive(NAMES).as_ref()),
        })
    }
}

/// Bind a part to its name, so that a server cannot swap two.
fn context(name: &str) -> Vec<u8> {
    [PURPOSE, name.as_bytes()].concat()
}

/// One part as a server lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ListedPart {
    /// Keyed hash of the computer and the month.
    pub name: String,
    /// Names the exact version for a conditional write.
    pub etag: String,
}

impl RelayKey {
    /// What this server calls a part.
    pub fn part_name(&self, id: &PartId) -> String {
        let id = format!("{} {}", id.computer(), id.month());
        URL_SAFE_NO_PAD.encode(hmac::sign(&self.stats.names, id.as_bytes()).as_ref())
    }

    /// Compress and encrypt a part.
    pub fn seal_part(&self, id: &PartId, month: &Month) -> Result<Vec<u8>, Error> {
        let packed =
            pack(id, month).map_err(|_| Error::Protocol("could not compress the stats"))?;
        let size = (packed.len() + OVERHEAD).next_multiple_of(STEP);
        if size > MAX_PART {
            return Err(Error::Protocol("a month of stats is too large to sync"));
        }
        let length = u32::try_from(packed.len()).expect("checked against MAX_PART");
        let mut nonce = [0; 12];
        getrandom::fill(&mut nonce)
            .map_err(|_| Error::Protocol("could not generate encryption nonce"))?;
        let mut bytes = Vec::with_capacity(size);
        bytes.push(FORMAT);
        bytes.extend_from_slice(&nonce);
        bytes.extend_from_slice(&length.to_le_bytes());
        bytes.extend_from_slice(&packed);
        bytes.resize(size - 16, 0);
        let tag = self
            .stats
            .key
            .seal_in_place_separate_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(context(&self.part_name(id))),
                &mut bytes[13..],
            )
            .map_err(|_| Error::Protocol("could not encrypt the stats"))?;
        bytes.extend_from_slice(tag.as_ref());
        Ok(bytes)
    }

    /// Authenticate and read a downloaded part.
    pub fn open_part(&self, name: &str, mut bytes: Vec<u8>) -> Result<(PartId, Month), MonthError> {
        if bytes.len() < OVERHEAD || bytes[0] != FORMAT {
            return Err(MonthError::Damaged);
        }
        let nonce = aead::Nonce::try_assume_unique_for_key(&bytes[1..13])
            .map_err(|_| MonthError::Damaged)?;
        let plain = self
            .stats
            .key
            .open_in_place(nonce, aead::Aad::from(context(name)), &mut bytes[13..])
            .map_err(|_| MonthError::Damaged)?;
        let (length, rest) = plain.split_first_chunk::<4>().ok_or(MonthError::Damaged)?;
        let packed = usize::try_from(u32::from_le_bytes(*length))
            .ok()
            .and_then(|length| rest.get(..length))
            .ok_or(MonthError::Damaged)?;
        unpack(packed)
    }
}

impl RelayAccess {
    fn part(
        &self,
        key: &RelayKey,
        method: Method,
        name: &str,
    ) -> Result<reqwest::RequestBuilder, Error> {
        self.request_at(key, method, &format!("{PATH}/{name}"))
    }

    /// Every part this member keeps on the server.
    pub async fn stats_parts(&self, key: &RelayKey) -> Result<Vec<ListedPart>, Error> {
        let response = self.request_at(key, Method::GET, PATH)?.send().await?;
        if response.status() != StatusCode::OK {
            return Err(relay_error(response.status()));
        }
        let list: Vec<ListedPart> =
            serde_json::from_slice(&read_bounded(response, MAX_LIST).await?)
                .map_err(|_| Error::Protocol("invalid list of stats"))?;
        // The name becomes part of an address.
        let hash = |s: &str| {
            s.len() == 43
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        };
        if list.iter().any(|part| !hash(&part.name)) {
            return Err(Error::Protocol("invalid list of stats"));
        }
        Ok(list)
    }

    /// Download one part. `None` when it is gone.
    pub async fn read_part(&self, key: &RelayKey, name: &str) -> Result<Option<RelayCopy>, Error> {
        let response = self.part(key, Method::GET, name)?.send().await?;
        if response.status() == StatusCode::NO_CONTENT {
            return Ok(None);
        }
        if response.status() != StatusCode::OK {
            return Err(relay_error(response.status()));
        }
        let etag = revision(&response)?;
        let ciphertext = read_bounded(response, MAX_PART).await?;
        Ok(Some(RelayCopy { etag, ciphertext }))
    }

    /// Write one part if `previous` still names the server's version. Returns
    /// the new version.
    pub async fn write_part(
        &self,
        key: &RelayKey,
        name: &str,
        previous: Option<&str>,
        ciphertext: Vec<u8>,
    ) -> Result<String, Error> {
        let digest = ring::digest::digest(&ring::digest::SHA256, &ciphertext);
        let request = self.part(key, Method::PUT, name)?;
        let request = match previous {
            Some(etag) => request.header(header::IF_MATCH, etag),
            None => request.header(header::IF_NONE_MATCH, "*"),
        };
        let response = request
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .body(ciphertext)
            .send()
            .await?;
        match response.status() {
            StatusCode::NO_CONTENT => {
                Ok(format!("\"{}\"", URL_SAFE_NO_PAD.encode(digest.as_ref())))
            }
            StatusCode::PAYLOAD_TOO_LARGE => Err(Error::Protocol(STATS_FULL)),
            status => Err(relay_error(status)),
        }
    }

    /// Delete the version of a part that this computer has read.
    pub async fn delete_part(&self, key: &RelayKey, name: &str, etag: &str) -> Result<(), Error> {
        let response = self
            .part(key, Method::DELETE, name)?
            .header(header::IF_MATCH, etag)
            .send()
            .await?;
        if response.status() == StatusCode::NO_CONTENT {
            Ok(())
        } else {
            Err(relay_error(response.status()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_hide_what_they_hold_and_cannot_be_swapped() {
        let server = |host| ServerId::new(host, 443).unwrap();
        let key = RelayKey::new(&[1; 32], server("one.example")).unwrap();
        let computer = "ab".repeat(32);
        let january = PartId::new(&computer, "2027-01").unwrap();
        let february = PartId::new(&computer, "2027-02").unwrap();
        let month = Month::default();
        let sealed = key.seal_part(&january, &month).unwrap();
        assert_eq!(sealed.len(), STEP);
        assert_ne!(sealed, key.seal_part(&january, &month).unwrap());
        let name = key.part_name(&january);
        assert_eq!(
            key.open_part(&name, sealed.clone()),
            Ok((january.clone(), month))
        );
        assert_ne!(name, key.part_name(&february));
        assert_eq!(
            key.open_part(&key.part_name(&february), sealed.clone()),
            Err(MonthError::Damaged)
        );
        for other in [
            RelayKey::new(&[2; 32], server("one.example")).unwrap(),
            RelayKey::new(&[1; 32], server("two.example")).unwrap(),
        ] {
            assert_ne!(other.part_name(&january), name);
            assert_eq!(
                other.open_part(&name, sealed.clone()),
                Err(MonthError::Damaged)
            );
        }
        // The profile copy has another key.
        assert!(key.open(&mut sealed.clone()).is_err());
        for i in [0, 1, 13, sealed.len() - 1] {
            let mut corrupt = sealed.clone();
            corrupt[i] ^= 1;
            assert_eq!(key.open_part(&name, corrupt), Err(MonthError::Damaged));
        }
    }
}
