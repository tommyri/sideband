//! A part is one computer's month. It is what computers exchange and what a
//! backup carries: only that computer adds to it, so putting a member's stats
//! together is collecting the parts.

use std::io::{self, Read, Write};

use flate2::{Compression, read::GzDecoder, write::GzEncoder};

use super::{Month, MonthError};

/// Far more than a month can hold. A small packed part must not fill the memory.
const MAX_MONTH: u64 = 32 * 1024 * 1024;

/// Which computer and month a part is from. Both are safe in a file name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PartId {
    computer: String,
    month: String,
}

impl PartId {
    /// `computer` is the profile's actor there and `month` is like `2027-01`.
    pub fn new(computer: &str, month: &str) -> Option<Self> {
        let lower_hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        let valid = computer.len() == 64
            && computer.bytes().all(lower_hex)
            && month.len() == 7
            && month.bytes().enumerate().all(|(i, b)| {
                if i == 4 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            });
        valid.then(|| Self {
            computer: computer.into(),
            month: month.into(),
        })
    }

    /// The computer that recorded it.
    pub fn computer(&self) -> &str {
        &self.computer
    }

    /// Such as `2027-01`.
    pub fn month(&self) -> &str {
        &self.month
    }
}

/// Compress a part.
pub fn pack(id: &PartId, month: &Month) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    writeln!(encoder, "{} {}", id.computer, id.month)?;
    encoder.write_all(&month.to_bytes()?)?;
    encoder.finish()
}

/// Read a compressed part.
pub fn unpack(bytes: &[u8]) -> Result<(PartId, Month), MonthError> {
    let mut plain = Vec::new();
    GzDecoder::new(bytes)
        .take(MAX_MONTH)
        .read_to_end(&mut plain)
        .map_err(|_| MonthError::Damaged)?;
    let (id, month) = plain
        .iter()
        .position(|&b| b == b'\n')
        .map(|end| (&plain[..end], &plain[end + 1..]))
        .ok_or(MonthError::Damaged)?;
    let id = std::str::from_utf8(id)
        .ok()
        .and_then(|id| id.split_once(' '))
        .and_then(|(computer, month)| PartId::new(computer, month))
        .ok_or(MonthError::Damaged)?;
    Ok((id, Month::parse(month)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_keeps_its_name_and_records() {
        let id = PartId::new(&"0a".repeat(32), "2027-01").unwrap();
        let mut month = Month::default();
        month.revision = 7;
        let packed = pack(&id, &month).unwrap();
        assert_eq!(unpack(&packed), Ok((id, month)));
        assert_eq!(
            unpack(&packed[..packed.len() - 9]),
            Err(MonthError::Damaged)
        );
        assert_eq!(unpack(b"{}"), Err(MonthError::Damaged));
    }

    #[test]
    fn only_plain_names_become_file_names() {
        let computer = "0a".repeat(32);
        for (computer, month) in [
            ("../../etc/passwd", "2027-01"),
            (computer.to_uppercase().as_str(), "2027-01"),
            (computer.as_str(), "../2027"),
            (computer.as_str(), "2027-1"),
            (computer.as_str(), "2027/01"),
            ("", ""),
        ] {
            assert_eq!(PartId::new(computer, month), None, "{computer} {month}");
        }
    }
}
