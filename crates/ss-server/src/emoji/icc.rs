//! Colour profiles in emoji images: the colour data kept, what could
//! identify a person or device removed.
//!
//! An ICC profile is a 128-byte header, a tag table and tag data. The header
//! keeps everything a colour transform reads (size, preferred CMM, version,
//! device class, colour spaces, platform, flags, rendering intent, PCS
//! illuminant); the creation date, device manufacturer, model and attributes,
//! creator and profile ID are zeroed (a zero profile ID means "not
//! computed"). Of the tags, those that take part in colour conversion
//! ([`KEPT_TAGS`]) are copied byte for byte. `desc` and `cprt`, which the
//! specification requires, are replaced by fixed neutral text of the type
//! the profile's version uses. Every other tag goes: device manufacturer
//! and model descriptions (`dmnd`, `dmdd`), `mmod`, measurement and viewing
//! conditions, calibration dates, characterisation targets, vendor tags and
//! any tag not recognised.
//!
//! The profile is rebuilt with its tags in their table order and each tag's
//! data 4-byte aligned; tags that shared data still share it. Rebuilding a
//! rebuilt profile gives the same bytes. A profile that cannot be read with
//! every offset in bounds is refused, as is one over [`MAX_PROFILE`].

use super::image::ImageError;

/// Largest profile read, after a PNG's decompression or a JPEG's
/// reassembly. Real profiles are a few kilobytes; printer profiles with
/// large tables reach some hundreds.
pub const MAX_PROFILE: usize = 1024 * 1024;
/// Most tags read from one profile.
const MAX_TAGS: usize = 256;
const HEADER: usize = 128;

/// Tags that take part in colour conversion: colorant and white point
/// matrices, tone curves, chromatic adaptation, the black point, the
/// device-to-PCS and PCS-to-device tables (integer and floating point),
/// coding-independent code points and luminance.
pub const KEPT_TAGS: [&[u8; 4]; 26] = [
    b"wtpt", b"bkpt", b"rXYZ", b"gXYZ", b"bXYZ", b"rTRC", b"gTRC", b"bTRC", b"kTRC", b"chad",
    b"A2B0", b"A2B1", b"A2B2", b"B2A0", b"B2A1", b"B2A2", b"D2B0", b"D2B1", b"D2B2", b"D2B3",
    b"B2D0", b"B2D1", b"B2D2", b"B2D3", b"cicp", b"lumi",
];

/// Header ranges zeroed: creation date and time, device manufacturer, model
/// and attributes, creator, profile ID.
const BLANKED: [std::ops::Range<usize>; 3] = [24..36, 48..64, 80..100];

/// Text written in place of the profile description.
const DESCRIPTION: &str = "Colour profile";
/// Text written in place of the copyright notice.
const COPYRIGHT: &str = "Removed";

/// The profile in `profile` with what could identify a person or device
/// removed and its colour data unchanged.
pub fn sanitize(profile: &[u8]) -> Result<Vec<u8>, ImageError> {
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
    let major = profile[8];
    let mut kept = Vec::new();
    for index in 0..count {
        let entry = HEADER + 4 + 12 * index;
        let signature: [u8; 4] = profile[entry..entry + 4]
            .try_into()
            .map_err(|_| ImageError::Unreadable)?;
        let offset = u32_at(entry + 4)?;
        let size = u32_at(entry + 8)?;
        let end = offset.checked_add(size).ok_or(ImageError::Unreadable)?;
        if offset < table_end || end > declared {
            return Err(ImageError::Unreadable);
        }
        let content = if KEPT_TAGS.contains(&&signature) {
            Content::Copied(offset, &profile[offset..end])
        } else if &signature == b"desc" {
            Content::Written(text(major, signature, DESCRIPTION))
        } else if &signature == b"cprt" {
            Content::Written(text(major, signature, COPYRIGHT))
        } else {
            continue;
        };
        kept.push((signature, content));
    }

    let data_start = HEADER + 4 + 12 * kept.len();
    let mut table = Vec::with_capacity(12 * kept.len());
    let mut data = Vec::new();
    // Where copied data went, by its original offset and length, so tags
    // that shared data still share it.
    let mut placed: Vec<((usize, usize), usize)> = Vec::new();
    for (signature, content) in &kept {
        let bytes = content.bytes();
        let shared = match content {
            Content::Copied(offset, bytes) => placed
                .iter()
                .find(|(key, _)| *key == (*offset, bytes.len()))
                .map(|(_, at)| *at),
            Content::Written(_) => None,
        };
        let at = if let Some(at) = shared {
            at
        } else {
            let at = data_start + data.len();
            data.extend_from_slice(bytes);
            data.resize(data.len().next_multiple_of(4), 0);
            if let Content::Copied(offset, bytes) = content {
                placed.push(((*offset, bytes.len()), at));
            }
            at
        };
        table.extend_from_slice(signature);
        table.extend_from_slice(&be32(at)?);
        table.extend_from_slice(&be32(bytes.len())?);
    }

    let mut out = profile[..HEADER].to_vec();
    for range in BLANKED {
        out[range].fill(0);
    }
    out[0..4].copy_from_slice(&be32(data_start + data.len())?);
    out.extend_from_slice(&be32(kept.len())?);
    out.extend_from_slice(&table);
    out.extend_from_slice(&data);
    Ok(out)
}

enum Content<'a> {
    /// Original tag data, by its offset in the profile.
    Copied(usize, &'a [u8]),
    /// Replacement text.
    Written(Vec<u8>),
}

impl Content<'_> {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Copied(_, bytes) => bytes,
            Self::Written(bytes) => bytes,
        }
    }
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

    use super::{ImageError, KEPT_TAGS, sanitize, text};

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

    #[test]
    fn identifying_fields_go_and_colours_stay() {
        for major in [4, 2] {
            let profile = personal_profile(major);
            for field in PERSONAL {
                assert!(contains(&profile, field), "{major}");
            }
            let clean = sanitize(&profile).unwrap();
            for field in PERSONAL {
                assert!(
                    !contains(&clean, field),
                    "{major}: {:?}",
                    String::from_utf8_lossy(field)
                );
            }
            assert!(!contains(&clean, b"Ada"));
            // Date, device fields, creator and profile ID are zero; the rest
            // of the header is as it was, its size apart.
            assert!(
                clean[24..36]
                    .iter()
                    .chain(&clean[48..64])
                    .chain(&clean[80..100])
                    .all(|byte| *byte == 0)
            );
            assert_eq!(clean[4..24], profile[4..24]);
            assert_eq!(clean[36..48], profile[36..48]);
            assert_eq!(clean[64..80], profile[64..80]);
            // Every colour tag is byte for byte the same; desc and cprt are
            // neutral text; nothing else is left.
            let before = tags_of(&profile);
            let after = tags_of(&clean);
            let colour: Vec<_> = before
                .iter()
                .filter(|(tag, _)| KEPT_TAGS.contains(&tag))
                .collect();
            let kept: Vec<_> = after
                .iter()
                .filter(|(tag, _)| KEPT_TAGS.contains(&tag))
                .collect();
            assert_eq!(colour, kept, "{major}");
            let signatures: Vec<_> = after.iter().map(|(tag, _)| *tag).collect();
            assert!(signatures.contains(b"desc") && signatures.contains(b"cprt"));
            assert_eq!(signatures.len(), kept.len() + 2);
            // A decoder that applies the profile gives the same colours.
            assert_eq!(converted(&profile), converted(&clean), "{major}");
            // A second pass changes nothing, and shared data stays shared.
            assert_eq!(sanitize(&clean).unwrap(), clean);
            assert!(clean.len() < profile.len());
        }
    }

    /// The profiles that come with macOS, where present: each converts the
    /// same before and after, when the CMM reads it at all.
    #[test]
    fn system_profiles_convert_the_same() {
        let Ok(entries) = std::fs::read_dir("/System/Library/ColorSync/Profiles") else {
            return;
        };
        let mut compared = 0;
        for entry in entries.flatten() {
            let Ok(profile) = std::fs::read(entry.path()) else {
                continue;
            };
            let name = entry.path().display().to_string();
            let Ok(source) = ColorProfile::new_from_slice(&profile) else {
                continue;
            };
            if !matches!(
                source.color_space,
                DataColorSpace::Rgb | DataColorSpace::Gray
            ) {
                continue;
            }
            let clean = sanitize(&profile).unwrap_or_else(|error| panic!("{name}: {error:?}"));
            if std::panic::catch_unwind(|| converted(&profile)).is_err() {
                continue;
            }
            assert_eq!(converted(&profile), converted(&clean), "{name}");
            compared += 1;
        }
        eprintln!("{compared} system profiles compared");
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
}
