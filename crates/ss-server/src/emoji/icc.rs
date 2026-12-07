//! Colour profiles in emoji images: the colour data kept, what could
//! identify a person or device removed.
//!
//! An ICC profile is a 128-byte header, a tag table and tag data. Only a
//! profile that a few simple tags describe whole is kept: a display, input
//! or colour space profile, RGB through a colourant matrix and three tone
//! curves or grey through one tone curve, to the XYZ connection space. Its
//! colour tags ([`KEPT_TAGS`]) are rewritten from what they hold, each of
//! the one type and length its tag takes: the white and black point,
//! colourants and luminance one `XYZ ` number, `chad` an `sf32` matrix,
//! `cicp` its four code points, the tone curves a `curv` (at most
//! [`MAX_CURVE`] points) or `para`, with reserved bytes zeroed and padding
//! cut. `desc` and `cprt`, which the specification requires, are written as
//! fixed neutral text. Every other tag goes: lookup tables (`A2Bn`, `B2An`,
//! `D2Bn`, `B2Dn`, whose interiors could carry anything), device
//! descriptions, `mmod`, measurement and viewing conditions, calibration
//! dates, vendor tags and any tag not recognised.
//!
//! The header is rewritten too: only the version's first two bytes, the
//! device class, colour space and connection space and the rendering intent
//! (0 to 3) are kept; the connection space illuminant is D50, as the
//! specification fixes it; every other byte (preferred CMM, platform,
//! flags, date, device manufacturer, model and attributes, creator, profile
//! ID, reserved bytes) is zero.
//!
//! A profile with lookup tables beside a complete matrix keeps the matrix
//! and loses the tables; a CMM that preferred the tables then converts by
//! the matrix, as every CMM can. A profile without a complete matrix (a
//! table-only, CMYK, Lab or device link profile, or a curve past
//! [`MAX_CURVE`]) is not kept at all: [`sanitize`] returns `None` and the
//! image is stored without it, so it shows in default colours.
//!
//! A profile that cannot be read with every offset in bounds, one over
//! [`MAX_PROFILE`], one whose kept tag shares data with any other tag in
//! part, or one that gives a kept tag twice with different data is refused.
//! The rebuilt profile holds only the kept tags' own bytes, so its size is
//! bounded by their count and types, and rebuilding it gives the same bytes.

use super::image::ImageError;

/// Largest profile read, after a PNG's decompression or a JPEG's
/// reassembly. Real profiles are a few kilobytes; printer profiles with
/// large tables reach some hundreds.
pub const MAX_PROFILE: usize = 1024 * 1024;
/// Most points in a kept tone curve. Real curves have up to 4096.
pub const MAX_CURVE: usize = 4096;
/// Most tags read from one profile.
const MAX_TAGS: usize = 256;
const HEADER: usize = 128;

/// Every colour tag a kept profile may carry, in the order the rebuilt
/// profile writes them.
pub const KEPT_TAGS: [&[u8; 4]; 12] = [
    b"wtpt", b"bkpt", b"rXYZ", b"gXYZ", b"bXYZ", b"rTRC", b"gTRC", b"bTRC", b"kTRC", b"chad",
    b"cicp", b"lumi",
];

/// The tags an RGB profile needs.
const RGB_NEEDED: [&[u8; 4]; 7] = [
    b"wtpt", b"rXYZ", b"gXYZ", b"bXYZ", b"rTRC", b"gTRC", b"bTRC",
];
/// The tags a grey profile needs.
const GRAY_NEEDED: [&[u8; 4]; 2] = [b"wtpt", b"kTRC"];
/// Kept beside either when present.
const OPTIONAL: [&[u8; 4]; 4] = [b"bkpt", b"chad", b"cicp", b"lumi"];

/// The connection space illuminant the specification fixes: D50.
const D50: [u8; 12] = [0, 0, 0xF6, 0xD6, 0, 1, 0, 0, 0, 0, 0xD3, 0x2D];

/// Text written in place of the profile description.
const DESCRIPTION: &str = "Colour profile";
/// Text written in place of the copyright notice.
const COPYRIGHT: &str = "Removed";

/// One entry of the tag table.
struct Tag {
    signature: [u8; 4],
    start: usize,
    end: usize,
}

/// The profile in `profile` with what could identify a person or device
/// removed and its colour data unchanged, or `None` when it is not a
/// matrix profile and is to be removed from the image.
pub fn sanitize(profile: &[u8]) -> Result<Option<Vec<u8>>, ImageError> {
    let u32_at = |at: usize| -> Result<usize, ImageError> {
        let bytes: [u8; 4] = profile
            .get(at..at + 4)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(ImageError::Unreadable)?;
        usize::try_from(u32::from_be_bytes(bytes)).map_err(|_| ImageError::Unreadable)
    };
    let declared = u32_at(0)?;
    if !(HEADER + 4..=MAX_PROFILE).contains(&declared)
        || declared > profile.len()
        || profile.get(36..40) != Some(&b"acsp"[..])
    {
        return Err(ImageError::Unreadable);
    }
    let profile = &profile[..declared];
    let count = u32_at(HEADER)?;
    if count > MAX_TAGS {
        return Err(ImageError::Unreadable);
    }
    let table_end = HEADER + 4 + 12 * count;
    if table_end > declared {
        return Err(ImageError::Unreadable);
    }
    let mut tags = Vec::with_capacity(count);
    for index in 0..count {
        let entry = HEADER + 4 + 12 * index;
        let start = u32_at(entry + 4)?;
        let end = start
            .checked_add(u32_at(entry + 8)?)
            .ok_or(ImageError::Unreadable)?;
        if start < table_end || end > declared {
            return Err(ImageError::Unreadable);
        }
        let mut signature = [0; 4];
        signature.copy_from_slice(&profile[entry..entry + 4]);
        tags.push(Tag {
            signature,
            start,
            end,
        });
    }

    let needed: &[&[u8; 4]] = match (&profile[16..20], &profile[20..24]) {
        (b"RGB ", b"XYZ ") => &RGB_NEEDED,
        (b"GRAY", b"XYZ ") => &GRAY_NEEDED,
        _ => return Ok(None),
    };
    if !matches!(&profile[12..16], b"mntr" | b"scnr" | b"spac")
        || !matches!(profile[8], 2 | 4)
        || needed
            .iter()
            .any(|signature| !tags.iter().any(|tag| &tag.signature == *signature))
    {
        return Ok(None);
    }

    let keeps = |signature: &[u8; 4]| needed.contains(&signature) || OPTIONAL.contains(&signature);
    let mut kept: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for signature in KEPT_TAGS {
        if !keeps(signature) {
            continue;
        }
        let mut found = tags.iter().filter(|tag| &tag.signature == signature);
        let Some(tag) = found.next() else {
            continue;
        };
        let data = &profile[tag.start..tag.end];
        // A tag given twice must say the same both times.
        if found.any(|other| profile[other.start..other.end] != *data) {
            return Err(ImageError::Unreadable);
        }
        // Its data is its own, or shared whole with another kept tag; never
        // any part of a removed tag's data, which could be text.
        if tags.iter().any(|other| {
            other.start < tag.end
                && tag.start < other.end
                && ((other.start, other.end) != (tag.start, tag.end) || !keeps(&other.signature))
        }) {
            return Err(ImageError::Unreadable);
        }
        match colour_tag(*signature, data)? {
            Some(bytes) => kept.push((*signature, bytes)),
            None => return Ok(None),
        }
    }
    let major = profile[8];
    kept.push((*b"desc", text(major, *b"desc", DESCRIPTION)));
    kept.push((*b"cprt", text(major, *b"cprt", COPYRIGHT)));
    rebuild(profile, &kept).map(Some)
}

/// A profile of `kept` tags under a header rebuilt from `profile`'s: only
/// what colour conversion reads is copied.
fn rebuild(profile: &[u8], kept: &[([u8; 4], Vec<u8>)]) -> Result<Vec<u8>, ImageError> {
    let data_start = HEADER + 4 + 12 * kept.len();
    let mut table = Vec::with_capacity(12 * kept.len());
    let mut data: Vec<u8> = Vec::new();
    // Tags with the same bytes share them, as profiles commonly do for the
    // three tone curves.
    let mut placed: Vec<(usize, usize)> = Vec::new();
    for (index, (signature, bytes)) in kept.iter().enumerate() {
        let shared = placed
            .iter()
            .find(|(earlier, _)| kept[*earlier].1 == *bytes)
            .map(|(_, at)| *at);
        let at = if let Some(at) = shared {
            at
        } else {
            let at = data_start + data.len();
            data.extend_from_slice(bytes);
            data.resize(data.len().next_multiple_of(4), 0);
            placed.push((index, at));
            at
        };
        table.extend_from_slice(signature);
        table.extend_from_slice(&be32(at)?);
        table.extend_from_slice(&be32(bytes.len())?);
    }

    let mut out = vec![0_u8; HEADER];
    out[0..4].copy_from_slice(&be32(data_start + data.len())?);
    out[8..10].copy_from_slice(&profile[8..10]);
    out[12..24].copy_from_slice(&profile[12..24]);
    out[36..40].copy_from_slice(b"acsp");
    out[67] = profile[67] & 0x03;
    out[68..80].copy_from_slice(&D50);
    out.extend_from_slice(&be32(kept.len())?);
    out.extend_from_slice(&table);
    out.extend_from_slice(&data);
    Ok(out)
}

/// A kept tag rewritten from what it holds: its type's bytes only, reserved
/// bytes zeroed. A refusal when the type is not the one its tag takes or
/// the data is shorter than the type needs; `None` for a curve past
/// [`MAX_CURVE`].
fn colour_tag(signature: [u8; 4], data: &[u8]) -> Result<Option<Vec<u8>>, ImageError> {
    let kind = data.get(..4).ok_or(ImageError::Unreadable)?;
    let length = match (&signature, kind) {
        (b"wtpt" | b"bkpt" | b"rXYZ" | b"gXYZ" | b"bXYZ" | b"lumi", b"XYZ ") => 20,
        (b"chad", b"sf32") => 44,
        (b"cicp", b"cicp") => 12,
        (b"rTRC" | b"gTRC" | b"bTRC" | b"kTRC", b"curv") => {
            let count = data
                .get(8..12)
                .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
                .ok_or(ImageError::Unreadable)?;
            let count = usize::try_from(count).map_err(|_| ImageError::Unreadable)?;
            if count > MAX_CURVE {
                return Ok(None);
            }
            12 + 2 * count
        }
        (b"rTRC" | b"gTRC" | b"bTRC" | b"kTRC", b"para") => {
            match data.get(8..10).map(|bytes| [bytes[0], bytes[1]]) {
                Some([0, 0]) => 16,
                Some([0, 1]) => 24,
                Some([0, 2]) => 28,
                Some([0, 3]) => 32,
                Some([0, 4]) => 40,
                _ => return Err(ImageError::Unreadable),
            }
        }
        _ => return Err(ImageError::Unreadable),
    };
    let mut out = data.get(..length).ok_or(ImageError::Unreadable)?.to_vec();
    out[4..8].fill(0);
    if &out[..4] == b"para" {
        out[10..12].fill(0);
    }
    Ok(Some(out))
}

fn be32(value: usize) -> Result<[u8; 4], ImageError> {
    u32::try_from(value)
        .map(u32::to_be_bytes)
        .map_err(|_| ImageError::Unreadable)
}

/// `value` as tag data of the type a version `major` profile uses for
/// `signature`: `mluc` from version 4, otherwise `desc` (text description)
/// for the description and `text` for the copyright.
fn text(major: u8, signature: [u8; 4], value: &str) -> Vec<u8> {
    let mut out = Vec::new();
    if major >= 4 {
        let utf16: Vec<u8> = value.encode_utf16().flat_map(u16::to_be_bytes).collect();
        out.extend_from_slice(b"mluc\0\0\0\0");
        out.extend_from_slice(&1_u32.to_be_bytes());
        out.extend_from_slice(&12_u32.to_be_bytes());
        out.extend_from_slice(b"enUS");
        out.extend_from_slice(&u32::try_from(utf16.len()).unwrap_or(0).to_be_bytes());
        out.extend_from_slice(&28_u32.to_be_bytes());
        out.extend_from_slice(&utf16);
    } else if &signature == b"desc" {
        out.extend_from_slice(b"desc\0\0\0\0");
        out.extend_from_slice(&u32::try_from(value.len() + 1).unwrap_or(0).to_be_bytes());
        out.extend_from_slice(value.as_bytes());
        out.push(0);
        // No Unicode or ScriptCode description.
        out.extend_from_slice(&[0; 4 + 4 + 2 + 1 + 67]);
    } else {
        out.extend_from_slice(b"text\0\0\0\0");
        out.extend_from_slice(value.as_bytes());
        out.push(0);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};

    use super::{D50, ImageError, KEPT_TAGS, MAX_CURVE, sanitize, text};

    /// The tags of `profile`, in table order, each with its data.
    pub(crate) fn tags_of(profile: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
        let u32_at = |at: usize| {
            usize::try_from(u32::from_be_bytes(profile[at..at + 4].try_into().unwrap())).unwrap()
        };
        (0..u32_at(128))
            .map(|index| {
                let entry = 132 + 12 * index;
                let offset = u32_at(entry + 4);
                (
                    profile[entry..entry + 4].try_into().unwrap(),
                    profile[offset..offset + u32_at(entry + 8)].to_vec(),
                )
            })
            .collect()
    }

    /// A profile of `header` and `tags`; tags with the same data share it.
    pub(crate) fn assemble(header: &[u8], tags: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
        let start = 132 + 12 * tags.len();
        let mut table = Vec::new();
        let mut data: Vec<u8> = Vec::new();
        let mut placed: Vec<(&[u8], usize)> = Vec::new();
        for (signature, bytes) in tags {
            let at = if let Some((_, at)) = placed.iter().find(|(seen, _)| *seen == &bytes[..]) {
                *at
            } else {
                let at = start + data.len();
                data.extend_from_slice(bytes);
                data.resize(data.len().next_multiple_of(4), 0);
                placed.push((bytes, at));
                at
            };
            table.extend_from_slice(signature);
            table.extend_from_slice(&u32::try_from(at).unwrap().to_be_bytes());
            table.extend_from_slice(&u32::try_from(bytes.len()).unwrap().to_be_bytes());
        }
        let mut out = header[..128].to_vec();
        out[0..4].copy_from_slice(&u32::try_from(start + data.len()).unwrap().to_be_bytes());
        out.extend_from_slice(&u32::try_from(tags.len()).unwrap().to_be_bytes());
        out.extend_from_slice(&table);
        out.extend_from_slice(&data);
        out
    }

    /// What a camera or editor writes into a profile that could identify
    /// someone.
    pub(crate) const PERSONAL: [&[u8]; 6] = [
        b"Ada's MacBook",
        b"Ada Lovelace",
        b"Acme Devices",
        b"Serial 7731",
        b"secret vendor",
        b"MX01",
    ];

    /// A Display P3 profile, as version 4 or 2, carrying a creation date,
    /// device manufacturer, model and attributes, a creator and profile ID,
    /// text in the reserved header bytes,
    /// text in `desc` and `cprt`, device descriptions, `mmod`, a
    /// measurement, a calibration date and an unknown vendor tag.
    pub(crate) fn personal_profile(major: u8) -> Vec<u8> {
        let base = ColorProfile::new_display_p3().encode().unwrap();
        let mut header = base[..128].to_vec();
        header[8..10].copy_from_slice(if major >= 4 { &[4, 0x30] } else { &[2, 0x10] });
        header[24..36].copy_from_slice(&[0x07, 0xEA, 0, 12, 0, 6, 0, 13, 0, 37, 0, 12]);
        header[48..52].copy_from_slice(b"ACME");
        header[52..56].copy_from_slice(b"MX01");
        header[56..64].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        header[80..84].copy_from_slice(b"adaL");
        header[84..100].copy_from_slice(&[0xAB; 16]);
        // The reserved bytes after the profile ID, which nothing reads.
        header[100..113].copy_from_slice(b"Ada's MacBook");
        // Its colour tags; the text tags are written below.
        let mut tags: Vec<_> = tags_of(&base)
            .into_iter()
            .filter(|(signature, _)| KEPT_TAGS.contains(&signature))
            .collect();
        assert!(tags.len() >= 6);
        let mut mmod = b"mmod\0\0\0\0".to_vec();
        mmod.extend_from_slice(b"MX01Serial 7731\0\0\0\0\0");
        tags.extend([
            (*b"desc", text(major, *b"desc", "Ada's MacBook display")),
            (*b"cprt", text(major, *b"cprt", "Copyright Ada Lovelace")),
            (*b"dmnd", text(major, *b"desc", "Acme Devices")),
            (*b"dmdd", text(major, *b"desc", "Serial 7731")),
            (*b"mmod", mmod),
            (*b"meas", [&b"meas\0\0\0\0"[..], &[0; 28]].concat()),
            (
                *b"calt",
                b"dtim\0\0\0\0\x07\xea\0\x0c\0\x06\0\x0d\0\x25\0\x0c".to_vec(),
            ),
            (*b"zvnd", b"secret vendor data".to_vec()),
        ]);
        assemble(&header, &tags)
    }

    /// Whether `needle` is in `haystack` as ASCII or as UTF-16 (`mluc`).
    pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        let utf16: Vec<u8> = needle.iter().flat_map(|byte| [0, *byte]).collect();
        [needle, &utf16[..]].iter().any(|needle| {
            haystack
                .windows(needle.len())
                .any(|window| window == *needle)
        })
    }

    /// Every 8-bit colour on a 9-step grid, through `profile` to sRGB.
    fn converted(profile: &[u8]) -> Vec<u8> {
        let source = ColorProfile::new_from_slice(profile).unwrap();
        let steps = [0_u8, 17, 40, 64, 100, 128, 170, 220, 255];
        let mut pixels = Vec::new();
        for r in steps {
            for g in steps {
                for b in steps {
                    pixels.extend_from_slice(&[r, g, b]);
                }
            }
        }
        let (layout, pixels) = if source.color_space == DataColorSpace::Gray {
            (Layout::Gray, pixels.iter().step_by(3).copied().collect())
        } else {
            (Layout::Rgb, pixels)
        };
        let transform = source
            .create_transform_8bit(
                layout,
                &ColorProfile::new_srgb(),
                Layout::Rgb,
                TransformOptions::default(),
            )
            .unwrap();
        let samples = if layout == Layout::Gray {
            pixels.len()
        } else {
            pixels.len() / 3
        };
        let mut out = vec![0; samples * 3];
        transform.transform(&pixels, &mut out).unwrap();
        out
    }

    /// The profile kept from `profile`, which must be kept.
    fn kept(profile: &[u8]) -> Vec<u8> {
        sanitize(profile)
            .unwrap()
            .expect("a matrix profile is kept")
    }

    /// Whether `profile` has any lookup table tag.
    fn has_tables(profile: &[u8]) -> bool {
        tags_of(profile)
            .iter()
            .any(|(tag, _)| matches!(tag, [b'A' | b'B' | b'D', b'2', b'A' | b'B' | b'D', _]))
    }

    #[test]
    fn identifying_fields_go_and_colours_stay() {
        for major in [4, 2] {
            let profile = personal_profile(major);
            for field in PERSONAL {
                assert!(contains(&profile, field), "{major}");
            }
            let clean = kept(&profile);
            for field in PERSONAL {
                assert!(
                    !contains(&clean, field),
                    "{major}: {:?}",
                    String::from_utf8_lossy(field)
                );
            }
            assert!(!contains(&clean, b"Ada"));
            // Of the header only the version, classes and spaces, the
            // rendering intent and the D50 illuminant are left.
            assert_eq!(clean[8..10], profile[8..10]);
            assert_eq!(clean[12..24], profile[12..24]);
            assert_eq!(&clean[36..40], b"acsp");
            assert_eq!(clean[67], profile[67] & 3);
            assert_eq!(clean[68..80], D50);
            assert!(
                clean[4..8]
                    .iter()
                    .chain(&clean[10..12])
                    .chain(&clean[24..36])
                    .chain(&clean[40..67])
                    .chain(&clean[80..128])
                    .all(|byte| *byte == 0)
            );
            // Every colour tag is the same; desc and cprt are neutral text;
            // nothing else is left.
            let before = tags_of(&profile);
            let after = tags_of(&clean);
            let mut colour: Vec<_> = before
                .iter()
                .filter(|(tag, _)| KEPT_TAGS.contains(&tag))
                .collect();
            let mut kept_tags: Vec<_> = after
                .iter()
                .filter(|(tag, _)| KEPT_TAGS.contains(&tag))
                .collect();
            colour.sort();
            kept_tags.sort();
            assert_eq!(colour, kept_tags, "{major}");
            let signatures: Vec<_> = after.iter().map(|(tag, _)| *tag).collect();
            assert!(signatures.contains(b"desc") && signatures.contains(b"cprt"));
            assert_eq!(signatures.len(), kept_tags.len() + 2);
            // A decoder that applies the profile gives the same colours.
            assert_eq!(converted(&profile), converted(&clean), "{major}");
            // A second pass changes nothing.
            assert_eq!(kept(&clean), clean);
            assert!(clean.len() < profile.len());
        }
    }

    /// Text or other bytes in the header fields no conversion reads go.
    #[test]
    fn header_fields_that_name_software_or_carry_text_are_cleared() {
        let mut profile = personal_profile(4);
        profile[4..8].copy_from_slice(b"ADA ");
        profile[10..12].copy_from_slice(b"Ad");
        profile[40..44].copy_from_slice(b"ADA!");
        profile[44..48].copy_from_slice(b"Ada.");
        profile[64..68].copy_from_slice(&[b'A', b'd', b'a', 1]);
        profile[68..80].copy_from_slice(b"Ada Lovelace");
        let clean = kept(&profile);
        assert!(!contains(&clean, b"ADA") && !contains(&clean, b"Ada"));
        assert_eq!(clean[64..68], [0, 0, 0, 1]);
        assert_eq!(converted(&personal_profile(4)), converted(&clean));
    }

    /// The profiles that come with macOS, where present. Matrix profiles
    /// convert the same before and after; one with lookup tables beside its
    /// matrix keeps the matrix, which the CMM reads; one without a matrix is
    /// removed.
    #[test]
    fn system_profiles_convert_the_same_or_are_removed() {
        let Ok(entries) = std::fs::read_dir("/System/Library/ColorSync/Profiles") else {
            return;
        };
        let (mut compared, mut matrix_kept, mut removed) = (0, 0, 0);
        for entry in entries.flatten() {
            let Ok(profile) = std::fs::read(entry.path()) else {
                continue;
            };
            let name = entry.path().display().to_string();
            let clean = sanitize(&profile).unwrap_or_else(|error| panic!("{name}: {error:?}"));
            let Some(clean) = clean else {
                removed += 1;
                continue;
            };
            assert!(!has_tables(&clean), "{name}");
            assert_eq!(kept(&clean), clean, "{name}");
            let source = ColorProfile::new_from_slice(&clean)
                .unwrap_or_else(|error| panic!("{name}: {error:?}"));
            assert!(matches!(
                source.color_space,
                DataColorSpace::Rgb | DataColorSpace::Gray
            ));
            if has_tables(&profile) {
                converted(&clean);
                matrix_kept += 1;
            } else if std::panic::catch_unwind(|| converted(&profile)).is_ok() {
                assert_eq!(converted(&profile), converted(&clean), "{name}");
                compared += 1;
            }
        }
        eprintln!("{compared} compared, {matrix_kept} kept their matrix, {removed} removed");
    }

    #[test]
    fn profiles_that_cannot_be_read_are_refused() {
        let profile = personal_profile(4);
        let mut cases = vec![
            profile[..100].to_vec(),
            profile[..profile.len() - 4].to_vec(),
        ];
        let mut signature = profile.clone();
        signature[36..40].copy_from_slice(b"xxxx");
        cases.push(signature);
        let mut far = profile.clone();
        // The first tag's offset past the end.
        far[136..140].copy_from_slice(&u32::MAX.to_be_bytes());
        cases.push(far);
        let mut many = profile.clone();
        many[128..132].copy_from_slice(&100_000_u32.to_be_bytes());
        cases.push(many);
        let mut huge = profile;
        huge[0..4].copy_from_slice(&(2 * 1024 * 1024_u32).to_be_bytes());
        cases.push(huge);
        for case in cases {
            assert_eq!(sanitize(&case), Err(ImageError::Unreadable));
        }
    }

    /// `profile` with the tag `signature` given `data`, added if missing.
    fn replaced(profile: &[u8], signature: [u8; 4], data: Vec<u8>) -> Vec<u8> {
        let mut tags = tags_of(profile);
        match tags.iter_mut().find(|(tag, _)| *tag == signature) {
            Some(tag) => tag.1 = data,
            None => tags.push((signature, data)),
        }
        assemble(&profile[..128], &tags)
    }

    /// A colour tag must be of the type its tag takes, and of that type's
    /// length: a kept signature cannot carry text, and bytes after the
    /// data a type gives are cut.
    #[test]
    fn colour_tags_carry_only_their_own_data() {
        let profile = personal_profile(4);
        let tags = tags_of(&profile);
        let text = |value: &[u8]| [&b"text\0\0\0\0"[..], value, b"\0"].concat();
        for (signature, data) in [
            (b"lumi", text(b"Ada Lovelace")),
            (b"wtpt", text(b"Ada Lovelace")),
            (b"rTRC", [&b"XYZ \0\0\0\0"[..], &[0; 12]].concat()),
            (b"chad", [&b"sf32\0\0\0\0"[..], &[0; 20]].concat()),
            // A curve longer than its data, and a parametric curve of an
            // unknown function type.
            (
                b"gTRC",
                [&b"curv\0\0\0\0"[..], &[0, 0, 1, 0], &[0; 8]].concat(),
            ),
            (
                b"bTRC",
                [&b"para\0\0\0\0"[..], &[0, 9, 0, 0], &[0; 4]].concat(),
            ),
            (b"wtpt", b"XYZ".to_vec()),
        ] {
            let bad = replaced(&profile, *signature, data);
            assert_eq!(
                sanitize(&bad),
                Err(ImageError::Unreadable),
                "{}",
                String::from_utf8_lossy(signature)
            );
        }
        // A white point with text in its reserved bytes and after its one XYZ
        // number keeps the number.
        let (_, white) = tags.iter().find(|(tag, _)| tag == b"wtpt").unwrap();
        let mut marked = white.clone();
        marked[4..8].copy_from_slice(b"Ada!");
        let padded = replaced(&profile, *b"wtpt", [&marked[..], b"Ada Lovelace"].concat());
        let clean = kept(&padded);
        assert!(!contains(&clean, b"Ada"));
        let after = tags_of(&clean);
        assert_eq!(
            &after.iter().find(|(tag, _)| tag == b"wtpt").unwrap().1,
            white
        );
        assert_eq!(converted(&padded), converted(&clean));
        // A curve past the bound is not kept: the profile is removed.
        let long = [
            &b"curv\0\0\0\0"[..],
            &u32::try_from(MAX_CURVE + 1).unwrap().to_be_bytes(),
            &vec![0; 2 * (MAX_CURVE + 1)],
        ]
        .concat();
        assert_eq!(sanitize(&replaced(&profile, *b"rTRC", long)), Ok(None));
    }

    /// A kept tag given twice must say the same both times.
    #[test]
    fn a_colour_tag_given_twice_must_agree() {
        let profile = personal_profile(4);
        let mut tags = tags_of(&profile);
        let (_, red) = tags.iter().find(|(tag, _)| tag == b"rTRC").unwrap().clone();
        tags.push((*b"rTRC", red.clone()));
        assert_eq!(kept(&assemble(&profile[..128], &tags)), kept(&profile));
        let other = [&b"para\0\0\0\0"[..], &[0, 0, 0, 0], &[0, 2, 0, 0]].concat();
        assert_ne!(other, red);
        tags.push((*b"rTRC", other));
        assert_eq!(
            sanitize(&assemble(&profile[..128], &tags)),
            Err(ImageError::Unreadable)
        );
    }

    /// A kept tag whose data covers part of another tag's (here a curve
    /// over the description's text) is refused, so removed text cannot
    /// come back as curve points.
    #[test]
    fn a_colour_tag_over_another_tags_data_is_refused() {
        let profile = personal_profile(2);
        let u32_at = |bytes: &[u8], at: usize| {
            usize::try_from(u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())).unwrap()
        };
        let count = u32_at(&profile, 128);
        let entry = |signature: &[u8; 4]| {
            (0..count)
                .map(|index| 132 + 12 * index)
                .find(|entry| &profile[*entry..*entry + 4] == signature)
                .unwrap()
        };
        // The description's data: a `desc` with the text after 12 bytes.
        let desc = u32_at(&profile, entry(b"desc") + 4);
        // Make it hold a curve header and count its text as points.
        let mut crafted = profile.clone();
        crafted[desc..desc + 4].copy_from_slice(b"curv");
        crafted[desc + 8..desc + 12].copy_from_slice(&40_u32.to_be_bytes());
        let red = entry(b"rTRC");
        crafted[red + 4..red + 8].copy_from_slice(&u32::try_from(desc).unwrap().to_be_bytes());
        crafted[red + 8..red + 12].copy_from_slice(&92_u32.to_be_bytes());
        assert_eq!(sanitize(&crafted), Err(ImageError::Unreadable));
        // Nor may it share the description's range whole: the text would
        // come back as curve points.
        let desc_size = crafted[entry(b"desc") + 8..entry(b"desc") + 12].to_vec();
        crafted[red + 8..red + 12].copy_from_slice(&desc_size);
        assert_eq!(sanitize(&crafted), Err(ImageError::Unreadable));
    }

    /// Lookup tables are never kept, so their contents cannot ride along:
    /// a profile of tables alone is removed; one with a matrix beside them
    /// keeps the matrix. Table tags over overlapping ranges add nothing.
    #[test]
    fn lookup_tables_are_removed() {
        let profile = personal_profile(4);
        let mut table = b"mft2\0\0\0\0".to_vec();
        table.extend_from_slice(&[3, 3, 2, 0]);
        table.extend(std::iter::repeat_n(b"Ada Lovelace ", 70_000).flatten());
        // Tables beside the matrix: the matrix is kept, the tables go.
        let both = replaced(&profile, *b"A2B0", table.clone());
        assert!(both.len() > 900_000);
        let clean = kept(&both);
        assert!(!has_tables(&clean) && !contains(&clean, b"Ada"));
        assert_eq!(clean, kept(&profile));
        // Tables alone: the profile is removed.
        let tags: Vec<_> = tags_of(&both)
            .into_iter()
            .filter(|(tag, _)| {
                !matches!(
                    tag,
                    b"rXYZ" | b"gXYZ" | b"bXYZ" | b"rTRC" | b"gTRC" | b"bTRC"
                )
            })
            .collect();
        assert_eq!(sanitize(&assemble(&profile[..128], &tags)), Ok(None));
        // Table tags filling the tag table, over one 64 KiB range, each a
        // different length.
        let extra = 200;
        let tags = tags_of(&profile);
        let start = 132 + 12 * (tags.len() + extra);
        let size = 64 * 1024;
        let mut many = assemble(&profile[..128], &tags);
        let data_at = 132 + 12 * tags.len();
        let data = many.split_off(data_at);
        many[128..132].copy_from_slice(&u32::try_from(tags.len() + extra).unwrap().to_be_bytes());
        // Shift the existing tags' offsets past the 256 new entries.
        for index in 0..tags.len() {
            let at = 132 + 12 * index + 4;
            let offset =
                usize::try_from(u32::from_be_bytes(many[at..at + 4].try_into().unwrap())).unwrap();
            many[at..at + 4]
                .copy_from_slice(&u32::try_from(offset + 12 * extra).unwrap().to_be_bytes());
        }
        let blob = start + data.len();
        for index in 0..extra {
            many.extend_from_slice(b"A2B0");
            many.extend_from_slice(&u32::try_from(blob).unwrap().to_be_bytes());
            many.extend_from_slice(&u32::try_from(size - 4 * index).unwrap().to_be_bytes());
        }
        many.extend_from_slice(&data);
        many.extend_from_slice(b"mft2");
        many.resize(blob + size, 7);
        let total = many.len();
        many[0..4].copy_from_slice(&u32::try_from(total).unwrap().to_be_bytes());
        let clean = kept(&many);
        assert_eq!(clean, kept(&profile));
        assert!(clean.len() < 2048, "{}", clean.len());
    }

    /// Mutated profiles never panic, stay small, and come out in a form
    /// that passes again unchanged.
    #[test]
    fn mutated_profiles_never_panic_and_rebuilding_is_stable() {
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        // The bound by construction: the kept tags at their largest, and
        // the two text tags.
        let bound = 132 + 14 * 12 + 4 * (12 + 2 * MAX_CURVE) + 8 * 44 + 2 * 120;
        let seeds = [personal_profile(4), personal_profile(2)];
        for seed in &seeds {
            for _ in 0..3000 {
                let mut bytes = seed.clone();
                for _ in 0..=(next() % 4) {
                    let at = usize::try_from(next() % u64::try_from(bytes.len()).unwrap()).unwrap();
                    bytes[at] = u8::try_from(next() % 256).unwrap();
                }
                if let Ok(Some(clean)) = sanitize(&bytes) {
                    assert!(clean.len() <= bound);
                    assert_eq!(kept(&clean), clean);
                }
            }
        }
    }
}
