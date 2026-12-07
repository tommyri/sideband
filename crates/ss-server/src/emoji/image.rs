//! The emoji image check and metadata removal: PNG, JPEG or GIF, at most
//! [`MAX_SIDE`] pixels on each side and at least [`MIN_LONGER_SIDE`] on the
//! longer one as shown, a GIF with at most the frame limit, and the metadata
//! that could expose personal information removed.
//!
//! No pixel is decoded or re-encoded. The whole file is walked in memory by
//! its container structure (PNG chunks, JPEG marker segments, GIF blocks),
//! each step a bounds-checked slice, so the time is proportional to the
//! file; only a PNG colour profile is inflated, up to a fixed bound. The
//! pixel size comes from the header (`IHDR`, the JPEG frame header, the GIF
//! logical screen), so an image that declares a huge bitmap is refused
//! before anything else. At
//! most [`MAX_PARTS`] chunks, segments or extension blocks are walked (plus
//! two per allowed GIF frame).
//!
//! A file must end exactly at its end marker (`IEND`, `EOI`, the GIF
//! trailer): one cut short or with bytes after it is refused. A PNG needs
//! non-empty image data, and an `acTL`, `fcTL` or `fdAT` chunk marks an
//! animated PNG, which is refused.
//!
//! [`prepare`] returns the file with what could expose personal information
//! removed and everything that changes how it looks kept:
//!
//! - PNG keeps `IHDR`, `PLTE`, `IDAT`, `IEND`, `tRNS`, `gAMA`, `cHRM`,
//!   `sRGB`, `sBIT`, `cICP`, `mDCv`, `cLLi`, `pHYs` and `bKGD` byte for
//!   byte, `iCCP` rewritten (below), and an `eXIf` orientation. Every other
//!   ancillary chunk goes (`tEXt`, `zTXt`, `iTXt`, `tIME`, the rest of
//!   `eXIf`, private and unknown chunks), and so do an `iCCP` or `eXIf`
//!   with a bad CRC and a `tRNS` in an image with an alpha channel, which
//!   decoders ignore.
//! - JPEG keeps the frame, table, `DNL`, restart and scan segments byte for
//!   byte, the first `APP0` JFIF header with its density (its thumbnail
//!   cut), the `APP2` ICC profile rewritten (below), the first 12 bytes of
//!   the `APP14` Adobe segment, and an EXIF orientation. Every other `APPn`
//!   segment (the rest of EXIF with its location, camera, dates and `IFD1`
//!   thumbnail, XMP, JFXX thumbnails, FlashPix, MPF, IPTC in `APP13`), every
//!   comment and `TEM` go.
//! - GIF keeps the screen, colour tables, frames and graphic control
//!   extensions byte for byte, and the `NETSCAPE2.0` and `ANIMEXTS1.0`
//!   looping extensions as their one 3-byte loop count sub-block. Comment
//!   and plain text extensions (no decoder the apps use draws plain text, so
//!   it is a hidden text field), other application extensions (XMP, for one)
//!   and unknown extensions go.
//!
//! Every block kept byte for byte must have the length its own structure
//! gives it, or the file is malformed and refused: the fixed-size PNG chunks
//! their size, `PLTE`, `tRNS`, `sBIT` and `bKGD` what the colour type and
//! palette allow, `DQT` and `DHT` exactly their tables, `DRI` and `DNL` two
//! bytes, the frame and scan headers exactly their components, a graphic
//! control extension one 4-byte sub-block. The Adobe segment and a looping
//! extension are cut back to what decoders read of them instead. Nor may
//! kept blocks repeat to carry data: a second kept PNG chunk other than
//! `IDAT`, a second Adobe segment or looping extension is dropped when it
//! says the same and refused when it differs; of the graphic controls
//! before a frame only the last, which decoders apply, is written, just
//! before it, and one after the last frame goes. A looping extension in
//! which decoders could read different loop counts is refused.
//!
//! A colour profile is kept only as a matrix profile with its colour data
//! and nothing else ([`icc::sanitize`]): a PNG `iCCP` is inflated (at most
//! [`icc::MAX_PROFILE`]), rewritten, given a fixed neutral name and
//! compressed again; a JPEG profile is put together from its `APP2`
//! segments, rewritten and split again where the first one stood. A profile
//! built on lookup tables alone is removed and the image kept, in default
//! colours. A profile that cannot be read refuses the file; one after the
//! image data is ignored by decoders and dropped.
//!
//! An orientation other than the default is written back as a minimal EXIF
//! block of one `IFD0` entry, Orientation, where the original EXIF stood (an
//! `APP1` segment, or an `eXIf` chunk with its CRC). The EXIF is read with
//! every offset bounds-checked, in either byte order, the way the `image`
//! crate reads it: the first EXIF segment before the first scan in a JPEG,
//! an `eXIf` chunk with a good CRC before the image data in a PNG. A block
//! that cannot be read is dropped and the orientation taken as absent. The
//! width and height returned are as shown: swapped when the orientation
//! turns the image a quarter turn.
//!
//! Refused as unreadable, because the size or the end of the image cannot be
//! established, the attachment store cannot measure it, or what is shown
//! would be ambiguous: an unknown critical PNG chunk or a second `IHDR`; a
//! JPEG with no frame header, more than one, a scan before it, a second
//! `SOI`, a restart marker outside a scan, a frame other than baseline,
//! extended or progressive Huffman (lossless, differential, arithmetic and
//! its `DAC`, hierarchical `DHP` and `EXP`, `JPG` and `JPGn`), samples other
//! than 8-bit or a reserved marker; a JPEG or PNG with two EXIF blocks that
//! disagree on the orientation; a kept block of the wrong length or a
//! colour profile that cannot be read. A JPEG frame header with a height of
//! 0, left to a later `DNL`, is refused as [`ImageError::Dimensions`]: the
//! size cannot be checked before the scan.
//!
//! Pixel data is never decoded, so bytes hidden inside it (after the end of
//! the zlib stream, in LZW codes or a JPEG scan) stay; `docs/security.md`
//! lists this as a known gap with its mitigations.

use super::{MAX_SIDE, MIN_LONGER_SIDE, icc};

/// Memory the PNG header reader may use. It reads only `IHDR`.
const READER_MEMORY: usize = 1024 * 1024;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
/// Most chunks, segments or blocks walked in one image, besides two per
/// allowed GIF frame. A real emoji has a few dozen.
pub const MAX_PARTS: usize = 4096;

/// Name written into a kept `iCCP` chunk in place of the original.
const PNG_PROFILE_NAME: &[u8] = b"ICC profile";

/// PNG chunks kept as they are: the critical ones and those that change how
/// it looks, each held to its length. `iCCP` is rewritten.
const PNG_KEPT: [&[u8; 4]; 14] = [
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"sBIT", b"cICP",
    b"mDCv", b"cLLi", b"pHYs", b"bKGD",
];

/// GIF application extensions kept: animation looping.
const GIF_LOOPING: [&[u8; 11]; 2] = [b"NETSCAPE2.0", b"ANIMEXTS1.0"];

/// The EXIF orientation tag.
const ORIENTATION_TAG: u16 = 0x0112;

/// A sniffed image format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `image/png`.
    Png,
    /// `image/jpeg`.
    Jpeg,
    /// `image/gif`.
    Gif,
}

impl Format {
    /// The media type stored for the image.
    #[must_use]
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
        }
    }

    /// The file name extension.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
        }
    }
}

/// An image that passed the check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    /// The format, from the content.
    pub format: Format,
    /// Pixel width as shown, after the EXIF orientation.
    pub width: u32,
    /// Pixel height as shown, after the EXIF orientation.
    pub height: u32,
    /// Frames: 1 for PNG and JPEG.
    pub frames: u32,
    /// The EXIF orientation kept, 2 to 8; `None` for the default.
    pub orientation: Option<u16>,
}

impl Checked {
    /// A GIF with more than one frame.
    #[must_use]
    pub fn animated(&self) -> bool {
        self.frames > 1
    }
}

/// A checked image and the file to store: the upload without its metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    /// What the check found.
    pub checked: Checked,
    /// The file to store.
    pub bytes: Vec<u8>,
}

/// Why an image was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    /// Not PNG, JPEG or GIF by content (WebP, SVG and everything else).
    #[error("image must be PNG, JPEG or GIF")]
    Format,
    /// Over 128 pixels on a side, under 32 on the longer side, or empty.
    #[error("image must be at most 128 pixels on each side and at least 32 on the longer side")]
    Dimensions,
    /// A GIF with more frames than the limit.
    #[error("animated image has too many frames")]
    Frames,
    /// A PNG with animation chunks.
    #[error("animated PNG is not supported; use a GIF")]
    AnimatedPng,
    /// Truncated, bytes after the end marker, no image data, too many
    /// parts, or a structure whose size, end or orientation cannot be
    /// established.
    #[error("image could not be read")]
    Unreadable,
}

/// Checks `bytes` with `max_frames` as the GIF frame limit, and returns the
/// file without its metadata.
pub fn prepare(bytes: &[u8], max_frames: u32) -> Result<Prepared, ImageError> {
    match sniff(bytes).ok_or(ImageError::Format)? {
        Format::Png => png(bytes),
        Format::Jpeg => jpeg(bytes),
        Format::Gif => gif(bytes, max_frames),
    }
}

/// The format named by the leading bytes, if it is one of the three.
#[must_use]
pub fn sniff(head: &[u8]) -> Option<Format> {
    if head.starts_with(PNG_SIGNATURE) {
        Some(Format::Png)
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Format::Jpeg)
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some(Format::Gif)
    } else {
        None
    }
}

/// The size rule. It reads the same either way round, so header and shown
/// sizes pass or fail alike.
fn dimensions(width: u32, height: u32) -> Result<(), ImageError> {
    let fits = (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height);
    if fits && width.max(height) >= MIN_LONGER_SIDE {
        Ok(())
    } else {
        Err(ImageError::Dimensions)
    }
}

/// The size as shown: orientations 5 to 8 turn the image a quarter turn.
fn shown(width: u32, height: u32, orientation: Option<u16>) -> (u32, u32) {
    if orientation.is_some_and(|value| value >= 5) {
        (height, width)
    } else {
        (width, height)
    }
}

/// A position in the file. Every read is bounds-checked; running past the
/// end is [`ImageError::Unreadable`].
struct Walk<'a> {
    data: &'a [u8],
    at: usize,
    parts: usize,
    max_parts: usize,
}

impl<'a> Walk<'a> {
    fn new(data: &'a [u8], at: usize, max_parts: usize) -> Self {
        Self {
            data,
            at,
            parts: 0,
            max_parts,
        }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], ImageError> {
        let end = self.at.checked_add(len).ok_or(ImageError::Unreadable)?;
        let slice = self.data.get(self.at..end).ok_or(ImageError::Unreadable)?;
        self.at = end;
        Ok(slice)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ImageError> {
        self.take(N)?.try_into().map_err(|_| ImageError::Unreadable)
    }

    fn byte(&mut self) -> Result<u8, ImageError> {
        let [byte] = self.array()?;
        Ok(byte)
    }

    /// The bytes from `start` to the current position.
    fn since(&self, start: usize) -> &'a [u8] {
        self.data.get(start..self.at).unwrap_or_default()
    }

    fn at_end(&self) -> bool {
        self.at == self.data.len()
    }

    /// Counts one chunk, segment or block against the bound.
    fn part(&mut self) -> Result<(), ImageError> {
        self.parts += 1;
        if self.parts > self.max_parts {
            Err(ImageError::Unreadable)
        } else {
            Ok(())
        }
    }
}

/// The orientation in a TIFF block (the body of EXIF), read as the `image`
/// crate reads it: the `IFD0` entry for the tag, of type SHORT and count 1,
/// with a value from 1 to 8. `None` when the block cannot be read that far
/// or has no such entry. Every offset is bounds-checked.
fn tiff_orientation(tiff: &[u8]) -> Option<u16> {
    let big = match tiff.get(..4)? {
        [b'M', b'M', 0, 42] => true,
        [b'I', b'I', 42, 0] => false,
        _ => return None,
    };
    let u16_at = |at: usize| -> Option<u16> {
        let bytes: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if big {
            u16::from_be_bytes(bytes)
        } else {
            u16::from_le_bytes(bytes)
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let bytes: [u8; 4] = tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if big {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        })
    };
    let ifd = usize::try_from(u32_at(4)?).ok()?;
    let count = usize::from(u16_at(ifd)?);
    for index in 0..count {
        let entry = ifd.checked_add(2)?.checked_add(index.checked_mul(12)?)?;
        // The whole entry must be there, as the crate reads all of it.
        tiff.get(entry..entry.checked_add(12)?)?;
        if u16_at(entry)? == ORIENTATION_TAG && u16_at(entry + 2)? == 3 && u32_at(entry + 4)? == 1 {
            let value = u16_at(entry + 8)?;
            return (1..=8).contains(&value).then_some(value);
        }
    }
    None
}

/// A big-endian TIFF block holding only `IFD0` with one entry, the
/// orientation, and no next directory.
fn orientation_tiff(value: u16) -> [u8; 26] {
    let [high, low] = value.to_be_bytes();
    [
        b'M', b'M', 0, 42, 0, 0, 0, 8, // header, IFD0 at 8
        0, 1, // one entry
        0x01, 0x12, 0, 3, 0, 0, 0, 1, high, low, 0, 0, // Orientation, SHORT, 1
        0, 0, 0, 0, // no IFD1
    ]
}

/// The orientation of the first EXIF block, and whether a later one
/// disagrees. A block that cannot be read counts as the default.
#[derive(Default)]
struct Exif {
    seen: bool,
    orientation: Option<u16>,
}

impl Exif {
    /// Reads one more EXIF block. Returns the orientation to write if this
    /// is the first block and it is not the default.
    fn read(&mut self, tiff: &[u8]) -> Result<Option<u16>, ImageError> {
        let value = tiff_orientation(tiff).filter(|value| *value != 1);
        if self.seen {
            // Decoders differ on which of two blocks they honour.
            return if value == self.orientation {
                Ok(None)
            } else {
                Err(ImageError::Unreadable)
            };
        }
        self.seen = true;
        self.orientation = value;
        Ok(value)
    }
}

/// The CRC-32 a PNG chunk carries, over its type and data.
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            }
        })
    })
}

/// Holds a kept PNG chunk to the length the specification gives it for
/// the image's colour type (`palette`: the `PLTE` entries so far). A chunk
/// of another length is malformed, and the image is refused.
fn png_length_fits(kind: [u8; 4], length: usize, colour: u8, palette: Option<usize>) -> bool {
    match &kind {
        b"PLTE" => {
            matches!(colour, 2 | 3 | 6) && length.is_multiple_of(3) && (3..=768).contains(&length)
        }
        b"tRNS" => match colour {
            0 => length == 2,
            2 => length == 6,
            3 => palette.is_some_and(|entries| length <= entries),
            // Colour types with alpha: dropped before this.
            _ => true,
        },
        b"gAMA" | b"cICP" => length == 4,
        b"cHRM" => length == 32,
        b"sRGB" => length == 1,
        b"sBIT" => {
            length
                == match colour {
                    0 => 1,
                    4 => 2,
                    2 | 3 => 3,
                    _ => 4,
                }
        }
        b"bKGD" => {
            length
                == match colour {
                    3 => 1,
                    0 | 4 => 2,
                    _ => 6,
                }
        }
        b"mDCv" => length == 24,
        b"cLLi" => length == 8,
        b"pHYs" => length == 9,
        // IHDR (read by the png crate), IDAT and IEND.
        _ => true,
    }
}

/// Whether a chunk of `kind` came before: `true` when it said the same, so
/// this one goes; a refusal when it said something else, as decoders
/// disagree on which they honour. Records a first one.
fn repeat<'a>(
    seen: &mut Vec<([u8; 4], &'a [u8])>,
    kind: [u8; 4],
    body: &'a [u8],
) -> Result<bool, ImageError> {
    match seen.iter().find(|(earlier, _)| *earlier == kind) {
        Some((_, first)) if *first == body => Ok(true),
        Some(_) => Err(ImageError::Unreadable),
        None => {
            seen.push((kind, body));
            Ok(false)
        }
    }
}

/// One PNG chunk with its CRC.
fn png_chunk(kind: [u8; 4], body: &[u8]) -> Result<Vec<u8>, ImageError> {
    let mut out = u32::try_from(body.len())
        .map_err(|_| ImageError::Unreadable)?
        .to_be_bytes()
        .to_vec();
    out.extend_from_slice(&kind);
    out.extend_from_slice(body);
    let crc = crc32(&out[4..]);
    out.extend_from_slice(&crc.to_be_bytes());
    Ok(out)
}

/// An `iCCP` chunk's body with a neutral name and the profile sanitized
/// ([`icc::sanitize`]), or `None` when the profile is removed. The profile
/// is inflated to at most [`icc::MAX_PROFILE`] bytes.
fn png_profile(body: &[u8]) -> Result<Option<Vec<u8>>, ImageError> {
    let name_end = body
        .iter()
        .take(80)
        .position(|byte| *byte == 0)
        .filter(|end| *end > 0)
        .ok_or(ImageError::Unreadable)?;
    let Some([0, compressed @ ..]) = body.get(name_end + 1..) else {
        return Err(ImageError::Unreadable);
    };
    let profile =
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(compressed, icc::MAX_PROFILE)
            .map_err(|_| ImageError::Unreadable)?;
    let Some(profile) = icc::sanitize(&profile)? else {
        return Ok(None);
    };
    let mut out = PNG_PROFILE_NAME.to_vec();
    out.extend_from_slice(&[0, 0]);
    out.extend(miniz_oxide::deflate::compress_to_vec_zlib(&profile, 9));
    Ok(Some(out))
}

fn png(data: &[u8]) -> Result<Prepared, ImageError> {
    let (width, height, colour) = {
        let limits = png::Limits {
            bytes: READER_MEMORY,
        };
        let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(data), limits);
        let info = decoder
            .read_header_info()
            .map_err(|_| ImageError::Unreadable)?;
        let colour = match info.color_type {
            png::ColorType::Grayscale => 0,
            png::ColorType::Rgb => 2,
            png::ColorType::Indexed => 3,
            png::ColorType::GrayscaleAlpha => 4,
            png::ColorType::Rgba => 6,
        };
        (info.width, info.height, colour)
    };
    dimensions(width, height)?;
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(PNG_SIGNATURE);
    let mut walk = Walk::new(data, PNG_SIGNATURE.len(), MAX_PARTS);
    let mut header = false;
    let mut image_data = false;
    let mut palette = None;
    let mut exif = Exif::default();
    // Kept chunks seen, with their data: each but `IDAT` may appear once.
    // A repeat that says the same goes; one that differs is refused.
    let mut seen: Vec<([u8; 4], &[u8])> = Vec::new();
    loop {
        walk.part()?;
        let start = walk.at;
        let length = usize::try_from(u32::from_be_bytes(walk.array()?))
            .map_err(|_| ImageError::Unreadable)?;
        let typed_start = walk.at;
        let kind: [u8; 4] = walk.array()?;
        let body = walk.take(length)?;
        let typed = walk.since(typed_start);
        let crc = u32::from_be_bytes(walk.array()?);
        match &kind {
            b"acTL" | b"fcTL" | b"fdAT" => return Err(ImageError::AnimatedPng),
            b"IHDR" if header => return Err(ImageError::Unreadable),
            b"IHDR" => header = true,
            // An empty IDAT is not image data.
            b"IDAT" => image_data |= length > 0,
            b"IEND" => {
                if !image_data || length != 0 || !walk.at_end() {
                    return Err(ImageError::Unreadable);
                }
                out.extend_from_slice(walk.since(start));
                break;
            }
            // Read as decoders read it: before the image data, with a good
            // CRC. Anything else is dropped and never honoured.
            b"eXIf" if !image_data && crc32(typed) == crc => {
                if let Some(value) = exif.read(body)? {
                    let tiff = orientation_tiff(value);
                    let mut typed = b"eXIf".to_vec();
                    typed.extend_from_slice(&tiff);
                    out.extend_from_slice(&26_u32.to_be_bytes());
                    out.extend_from_slice(&typed);
                    out.extend_from_slice(&crc32(&typed).to_be_bytes());
                }
                continue;
            }
            // The colour profile, as decoders read it: before the image
            // data, with a good CRC. Anything else is dropped, never
            // honoured. A profile that is not kept leaves the image
            // without one.
            b"iCCP" if !image_data && crc32(typed) == crc => {
                if !repeat(&mut seen, kind, body)?
                    && let Some(profile) = png_profile(body)?
                {
                    out.extend(png_chunk(*b"iCCP", &profile)?);
                }
                continue;
            }
            // Transparency in an image with an alpha channel: decoders
            // ignore it.
            b"tRNS" if matches!(colour, 4 | 6) => continue,
            b"PLTE" => palette = Some(length / 3),
            _ => {}
        }
        let [first, ..] = kind;
        if PNG_KEPT.contains(&&kind) {
            if !png_length_fits(kind, length, colour, palette) {
                return Err(ImageError::Unreadable);
            }
            if &kind != b"IDAT" && repeat(&mut seen, kind, body)? {
                continue;
            }
            out.extend_from_slice(walk.since(start));
        } else if first & 0x20 == 0 {
            // An unknown critical chunk: no decoder would show the image.
            return Err(ImageError::Unreadable);
        }
    }
    let (width, height) = shown(width, height, exif.orientation);
    Ok(Prepared {
        checked: Checked {
            format: Format::Png,
            width,
            height,
            frames: 1,
            orientation: exif.orientation,
        },
        bytes: out,
    })
}

fn jpeg(data: &[u8]) -> Result<Prepared, ImageError> {
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut walk = Walk::new(data, 2, MAX_PARTS);
    let mut size = None;
    let mut scanned = false;
    let mut kept = JpegKept::default();
    loop {
        walk.part()?;
        if walk.byte()? != 0xFF {
            return Err(ImageError::Unreadable);
        }
        let mut code = walk.byte()?;
        // Fill bytes before a marker.
        while code == 0xFF {
            code = walk.byte()?;
        }
        match code {
            // EOI: it must end the file.
            0xD9 => {
                if !scanned || !walk.at_end() {
                    return Err(ImageError::Unreadable);
                }
                out.extend_from_slice(&[0xFF, 0xD9]);
                break;
            }
            // TEM has no length and no meaning: dropped.
            0x01 => continue,
            // A restart marker outside a scan, and a second SOI.
            0xD0..=0xD8 => return Err(ImageError::Unreadable),
            _ => {}
        }
        let length_bytes: [u8; 2] = walk.array()?;
        let length = usize::from(u16::from_be_bytes(length_bytes));
        let body = walk.take(length.checked_sub(2).ok_or(ImageError::Unreadable)?)?;
        // The segment without any fill bytes before its marker.
        let segment = [&[0xFF, code][..], &length_bytes, body].concat();
        let segment = segment.as_slice();
        match code {
            // Start of frame: baseline, extended and progressive Huffman.
            0xC0..=0xC2 => {
                if size.is_some() {
                    return Err(ImageError::Unreadable);
                }
                let (height, width) = match body {
                    // 8-bit samples, 1 to 4 components of 3 bytes each.
                    [8, h0, h1, w0, w1, components @ 1..=4, rest @ ..]
                        if rest.len() == 3 * usize::from(*components) =>
                    {
                        (
                            u32::from(u16::from_be_bytes([*h0, *h1])),
                            u32::from(u16::from_be_bytes([*w0, *w1])),
                        )
                    }
                    _ => return Err(ImageError::Unreadable),
                };
                // A height of 0 (set later by DNL) is refused here.
                dimensions(width, height)?;
                size = Some((width, height));
                out.extend_from_slice(segment);
            }
            // Huffman and quantization tables, DNL, restart interval.
            0xC4 | 0xDB | 0xDC | 0xDD => {
                if !jpeg_table_fits(code, body) {
                    return Err(ImageError::Unreadable);
                }
                out.extend_from_slice(segment);
            }
            0xDA => {
                // 1 to 4 components of 2 bytes each, then 3 bytes.
                let fits = matches!(body, [components @ 1..=4, rest @ ..] if rest.len() == 2 * usize::from(*components) + 3);
                if size.is_none() || !fits {
                    return Err(ImageError::Unreadable);
                }
                out.extend_from_slice(segment);
                let data_start = walk.at;
                skip_entropy_data(&mut walk)?;
                out.extend_from_slice(walk.since(data_start));
                scanned = true;
            }
            0xE0..=0xEF | 0xFE => kept.application(code, body, scanned, &mut out)?,
            // Lossless, differential and arithmetic frames, arithmetic
            // conditioning (DAC), the hierarchical DHP and EXP, the JPG and
            // JPGn extensions and reserved codes: the attachment store
            // cannot measure such a file.
            _ => return Err(ImageError::Unreadable),
        }
    }
    let (width, height) = size.ok_or(ImageError::Unreadable)?;
    kept.profile.write(&mut out)?;
    let (width, height) = shown(width, height, kept.exif.orientation);
    Ok(Prepared {
        checked: Checked {
            format: Format::Jpeg,
            width,
            height,
            frames: 1,
            orientation: kept.exif.orientation,
        },
        bytes: out,
    })
}

/// Whether a table segment's body is exactly what its own structure says:
/// quantization tables of 64 or 128 values, Huffman tables of 16 counts and
/// as many values, a 2-byte restart interval or line count.
fn jpeg_table_fits(code: u8, body: &[u8]) -> bool {
    let mut rest = body;
    match code {
        // DQT: precision and destination, then 64 values of 1 or 2 bytes.
        0xDB => {
            while let [kind, tail @ ..] = rest {
                let size = match kind >> 4 {
                    0 => 64,
                    1 => 128,
                    _ => return false,
                };
                if kind & 0x0F > 3 || tail.len() < size {
                    return false;
                }
                rest = &tail[size..];
            }
            !body.is_empty()
        }
        // DHT: class and destination, 16 counts, then the values.
        0xC4 => {
            while let [kind, tail @ ..] = rest {
                if kind >> 4 > 1 || kind & 0x0F > 3 || tail.len() < 16 {
                    return false;
                }
                let values: usize = tail[..16].iter().map(|count| usize::from(*count)).sum();
                if values > 256 || tail.len() < 16 + values {
                    return false;
                }
                rest = &tail[16 + values..];
            }
            !body.is_empty()
        }
        // DNL and DRI.
        _ => body.len() == 2,
    }
}

/// What a JPEG's application segments have given so far.
#[derive(Default)]
struct JpegKept {
    jfif: bool,
    /// The 12 bytes of the Adobe segment kept.
    adobe: Option<[u8; 12]>,
    exif: Exif,
    profile: JpegProfile,
}

/// A colour profile spread over `APP2` segments, each with its sequence
/// number and the count, collected before the first scan and written back
/// sanitized where the first segment stood.
#[derive(Default)]
struct JpegProfile {
    /// Where in the output the profile goes.
    at: Option<usize>,
    count: u8,
    chunks: Vec<Option<Vec<u8>>>,
    size: usize,
}

impl JpegProfile {
    /// Data per `APP2` segment: the segment's maximum less its length,
    /// `ICC_PROFILE\0`, sequence number and count.
    const CHUNK: usize = 65535 - 2 - 14;

    fn add(&mut self, body: &[u8], at: usize) -> Result<(), ImageError> {
        let [sequence, count, data @ ..] = body.get(12..).unwrap_or_default() else {
            return Err(ImageError::Unreadable);
        };
        if self.at.is_none() {
            self.at = Some(at);
            self.count = *count;
            self.chunks = vec![None; usize::from(*count)];
        }
        let slot = usize::from(*sequence)
            .checked_sub(1)
            .and_then(|index| self.chunks.get_mut(index))
            .filter(|slot| slot.is_none() && *count == self.count)
            .ok_or(ImageError::Unreadable)?;
        self.size += data.len();
        if self.size > icc::MAX_PROFILE {
            return Err(ImageError::Unreadable);
        }
        *slot = Some(data.to_vec());
        Ok(())
    }

    /// Splices the sanitized profile into `out`. A profile with a segment
    /// missing is refused.
    fn write(self, out: &mut Vec<u8>) -> Result<(), ImageError> {
        let Some(at) = self.at else {
            return Ok(());
        };
        let mut profile = Vec::with_capacity(self.size);
        for chunk in self.chunks {
            profile.extend(chunk.ok_or(ImageError::Unreadable)?);
        }
        let Some(profile) = icc::sanitize(&profile)? else {
            return Ok(());
        };
        let pieces: Vec<&[u8]> = profile.chunks(Self::CHUNK).collect();
        let count = u8::try_from(pieces.len()).map_err(|_| ImageError::Unreadable)?;
        let mut segments = Vec::with_capacity(profile.len() + 18 * pieces.len());
        for (index, piece) in pieces.into_iter().enumerate() {
            let length = u16::try_from(piece.len() + 16).map_err(|_| ImageError::Unreadable)?;
            segments.extend_from_slice(&[0xFF, 0xE2]);
            segments.extend_from_slice(&length.to_be_bytes());
            segments.extend_from_slice(b"ICC_PROFILE\0");
            segments.push(u8::try_from(index + 1).map_err(|_| ImageError::Unreadable)?);
            segments.push(count);
            segments.extend_from_slice(piece);
        }
        out.splice(at..at, segments);
        Ok(())
    }
}

impl JpegKept {
    /// Keeps, rewrites or drops one application or comment segment.
    fn application(
        &mut self,
        code: u8,
        body: &[u8],
        scanned: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), ImageError> {
        match code {
            // The first JFIF header, density included, without its
            // thumbnail. Decoders read one only when its 14 bytes are there.
            0xE0 if !self.jfif && body.starts_with(b"JFIF\0") => {
                if let Some(header) = body.get(..12).filter(|_| body.len() >= 14) {
                    self.jfif = true;
                    out.extend_from_slice(&[0xFF, 0xE0, 0, 16]);
                    out.extend_from_slice(header);
                    out.extend_from_slice(&[0, 0]);
                }
            }
            // EXIF before the first scan: only its orientation.
            0xE1 if !scanned && body.starts_with(b"Exif\0\0") => {
                let tiff = body.get(6..).unwrap_or_default();
                if let Some(value) = self.exif.read(tiff)? {
                    out.extend_from_slice(&[0xFF, 0xE1, 0, 34]);
                    out.extend_from_slice(b"Exif\0\0");
                    out.extend_from_slice(&orientation_tiff(value));
                }
            }
            // The colour profile before the first scan, as decoders read
            // it; written back at the end.
            0xE2 if !scanned && body.starts_with(b"ICC_PROFILE\0") => {
                self.profile.add(body, out.len())?;
            }
            // The Adobe segment's 12 bytes, all a decoder reads of it; one
            // shorter is not read, and goes. A repeat that says the same
            // goes; one that differs is refused, as decoders disagree on
            // which they honour.
            0xEE if body.starts_with(b"Adobe") => {
                if let Some(adobe) = body
                    .get(..12)
                    .and_then(|bytes| <[u8; 12]>::try_from(bytes).ok())
                {
                    match self.adobe {
                        None => {
                            self.adobe = Some(adobe);
                            out.extend_from_slice(&[0xFF, 0xEE, 0, 14]);
                            out.extend_from_slice(&adobe);
                        }
                        Some(first) if first == adobe => {}
                        Some(_) => return Err(ImageError::Unreadable),
                    }
                }
            }
            // Every other application segment and comments: metadata.
            _ => {}
        }
        Ok(())
    }
}

/// Moves past a scan's entropy-coded data to the next marker that is not a
/// restart marker or a stuffed zero.
fn skip_entropy_data(walk: &mut Walk<'_>) -> Result<(), ImageError> {
    loop {
        let rest = walk.data.get(walk.at..).unwrap_or_default();
        let offset = rest
            .iter()
            .position(|byte| *byte == 0xFF)
            .ok_or(ImageError::Unreadable)?;
        let marker = walk.at + offset;
        match walk.data.get(marker + 1) {
            None => return Err(ImageError::Unreadable),
            Some(0x00 | 0xD0..=0xD7) => walk.at = marker + 2,
            // A fill byte: the marker follows.
            Some(0xFF) => walk.at = marker + 1,
            Some(_) => {
                walk.at = marker;
                return Ok(());
            }
        }
    }
}

fn gif(data: &[u8], max_frames: u32) -> Result<Prepared, ImageError> {
    let max_parts = usize::try_from(max_frames)
        .unwrap_or(usize::MAX)
        .saturating_mul(2)
        .saturating_add(MAX_PARTS);
    let mut walk = Walk::new(data, 6, max_parts);
    let [w0, w1, h0, h1, packed, _background, _aspect] = walk.array()?;
    let width = u16::from_le_bytes([w0, w1]);
    let height = u16::from_le_bytes([h0, h1]);
    dimensions(u32::from(width), u32::from(height))?;
    if packed & 0x80 != 0 {
        walk.take(color_table(packed))?;
    }
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(walk.since(0));
    let mut frames = 0_u32;
    // The graphic control extension for the next frame: decoders apply the
    // last one before it, so only that one is written, just before it.
    let mut control: Option<&[u8]> = None;
    // The looping extension kept, written once.
    let mut looping: Option<Vec<u8>> = None;
    loop {
        walk.part()?;
        let start = walk.at;
        match walk.byte()? {
            0x3B => {
                if frames == 0 || !walk.at_end() {
                    return Err(ImageError::Unreadable);
                }
                out.push(0x3B);
                break;
            }
            0x2C => {
                let [l0, l1, t0, t1, fw0, fw1, fh0, fh1, frame_packed] = walk.array()?;
                let right = u32::from(u16::from_le_bytes([l0, l1]))
                    + u32::from(u16::from_le_bytes([fw0, fw1]));
                let bottom = u32::from(u16::from_le_bytes([t0, t1]))
                    + u32::from(u16::from_le_bytes([fh0, fh1]));
                // Every frame lies inside the logical screen checked above.
                if right > u32::from(width) || bottom > u32::from(height) {
                    return Err(ImageError::Unreadable);
                }
                if frame_packed & 0x80 != 0 {
                    walk.take(color_table(frame_packed))?;
                }
                // LZW minimum code size, then the data, never decoded.
                walk.byte()?;
                sub_blocks(&mut walk)?;
                frames += 1;
                if frames > max_frames {
                    return Err(ImageError::Frames);
                }
                if let Some(control) = control.take() {
                    out.extend_from_slice(control);
                }
                out.extend_from_slice(walk.since(start));
            }
            0x21 => match walk.byte()? {
                // Graphic control: exactly one 4-byte block (disposal,
                // delay, transparency).
                0xF9 => {
                    let [size, _, _, _, _, end] = walk.array()?;
                    if size != 4 || end != 0 {
                        return Err(ImageError::Unreadable);
                    }
                    control = Some(walk.since(start));
                }
                // One looping extension; a repeat with the same loop count
                // goes, one with another count is refused.
                0xFF => match (gif_looping(&mut walk)?, &looping) {
                    (Some(found), None) => {
                        out.extend_from_slice(&found);
                        looping = Some(found);
                    }
                    // Both are `21 FF 0B`, the identifier, `03 01`, the
                    // count and `00`: compare the counts.
                    (Some(found), Some(first)) if found.get(16..18) != first.get(16..18) => {
                        return Err(ImageError::Unreadable);
                    }
                    _ => {}
                },
                // Comments, plain text (which no decoder the app uses
                // draws, so a hidden text field) and unknown extensions.
                _ => sub_blocks(&mut walk)?,
            },
            _ => return Err(ImageError::Unreadable),
        }
    }
    Ok(Prepared {
        checked: Checked {
            format: Format::Gif,
            width: u32::from(width),
            height: u32::from(height),
            frames,
            orientation: None,
        },
        bytes: out,
    })
}

/// Reads an application extension after its label. A looping extension
/// (`NETSCAPE2.0`, `ANIMEXTS1.0`) comes back in its canonical form: the
/// identifier and the one 3-byte sub-block with the loop count, which is all
/// a decoder reads of it; extra sub-blocks go. Any other application
/// extension, or a looping one without a loop count, comes back as `None`.
/// An extension whose identifier block is empty ends there, as decoders read
/// it.
///
/// Decoders disagree on which sub-block holds the count: the `gif` crate
/// takes one whose first byte is 1, WebKit the last whose first byte has 1
/// in its low three bits. A looping extension where they could read
/// different counts (such a sub-block with another first byte or under 3
/// bytes, or two that differ) is refused.
fn gif_looping(walk: &mut Walk<'_>) -> Result<Option<Vec<u8>>, ImageError> {
    let size = usize::from(walk.byte()?);
    if size == 0 {
        return Ok(None);
    }
    let identifier = walk.take(size)?;
    let looping = GIF_LOOPING.iter().any(|name| identifier == &name[..]);
    let mut count = None;
    loop {
        let length = usize::from(walk.byte()?);
        if length == 0 {
            break;
        }
        let block = walk.take(length)?;
        if !looping || block[0] & 0x07 != 1 {
            continue;
        }
        let [1, low, high, ..] = block else {
            return Err(ImageError::Unreadable);
        };
        if count.is_some_and(|earlier| earlier != [*low, *high]) {
            return Err(ImageError::Unreadable);
        }
        count = Some([*low, *high]);
    }
    Ok(count.map(|[low, high]| {
        let mut out = vec![0x21, 0xFF, 11];
        out.extend_from_slice(identifier);
        out.extend_from_slice(&[3, 1, low, high, 0]);
        out
    }))
}

/// The size of the colour table a GIF packed field announces.
fn color_table(packed: u8) -> usize {
    3 << ((packed & 0x07) + 1)
}

/// Moves past data sub-blocks up to their zero terminator.
fn sub_blocks(walk: &mut Walk<'_>) -> Result<(), ImageError> {
    loop {
        let length = usize::from(walk.byte()?);
        if length == 0 {
            return Ok(());
        }
        walk.take(length)?;
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::metadata::Orientation;

    use super::{Checked, Format, ImageError, prepare};
    use crate::emoji::icc::{
        self,
        tests::{
            PERSONAL as PROFILE_PERSONAL, assemble, contains as icc_contains, personal_profile,
            tags_of,
        },
    };

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            let pixels = vec![0_u8; usize::try_from(width * height * 4).unwrap()];
            writer.write_image_data(&pixels).unwrap();
        }
        out
    }

    fn apng(frames: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, 32, 32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_animated(frames, 0).unwrap();
            let mut writer = encoder.write_header().unwrap();
            for _ in 0..frames {
                writer.write_image_data(&[0_u8; 32 * 32 * 4]).unwrap();
            }
        }
        out
    }

    /// A PNG whose `IHDR` declares `width` x `height`, with one tiny `IDAT`
    /// that inflates to far less: the header alone must refuse it.
    fn png_header_only(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_chunk(png::chunk::IDAT, &[0x78, 0x9c, 0x03, 0x00])
                .unwrap();
            // The writer insists on the full image on drop; leak it instead.
            std::mem::forget(writer);
        }
        out
    }

    fn gif_with(width: u16, height: u16, frames: u32, frame: (u16, u16)) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder =
                gif::Encoder::new(&mut out, width, height, &[0, 0, 0, 255, 255, 255]).unwrap();
            for _ in 0..frames {
                let pixels = vec![0_u8; usize::from(frame.0) * usize::from(frame.1)];
                let mut image = gif::Frame::from_indexed_pixels(frame.0, frame.1, pixels, None);
                image.delay = 2;
                encoder.write_frame(&image).unwrap();
            }
        }
        out
    }

    /// A GIF of `frames` 1x1 frames whose LZW data is garbage: counting must
    /// not decode it.
    fn gif_garbage_frames(frames: u32) -> Vec<u8> {
        let mut out = b"GIF89a".to_vec();
        out.extend_from_slice(&64_u16.to_le_bytes());
        out.extend_from_slice(&64_u16.to_le_bytes());
        // Global color table of 2 entries.
        out.extend_from_slice(&[0x80, 0, 0, 0, 0, 0, 255, 255, 255]);
        for _ in 0..frames {
            out.push(0x2C);
            out.extend_from_slice(&[0, 0, 0, 0, 1, 0, 1, 0, 0]);
            // Minimum code size 2, then a block of bytes no LZW decoder takes.
            out.extend_from_slice(&[2, 4, 0xFF, 0xFF, 0xFF, 0xFF, 0]);
        }
        out.push(0x3B);
        out
    }

    fn jpeg(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let pixels = vec![128_u8; usize::try_from(width * height * 3).unwrap()];
        image::codecs::jpeg::JpegEncoder::new(&mut out)
            .encode(&pixels, width, height, image::ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    fn run(bytes: &[u8]) -> Result<Checked, ImageError> {
        prepare(bytes, 50).map(|prepared| prepared.checked)
    }

    #[test]
    fn still_images_within_the_box_pass() {
        let checked = run(&png(128, 128)).unwrap();
        assert_eq!(
            (
                checked.format,
                checked.width,
                checked.height,
                checked.frames
            ),
            (Format::Png, 128, 128, 1)
        );
        assert!(!checked.animated());
        assert_eq!(run(&png(32, 1)).unwrap().width, 32);
        let photo = run(&jpeg(64, 48)).unwrap();
        assert_eq!(
            (photo.format, photo.width, photo.height),
            (Format::Jpeg, 64, 48)
        );
        let still = run(&gif_with(40, 40, 1, (40, 40))).unwrap();
        assert_eq!((still.format, still.frames), (Format::Gif, 1));
        assert!(!still.animated());
    }

    #[test]
    fn sizes_outside_the_box_are_refused() {
        for bytes in [
            png(129, 64),
            png(64, 129),
            png(31, 31),
            jpeg(200, 100),
            jpeg(16, 16),
        ] {
            assert_eq!(run(&bytes), Err(ImageError::Dimensions));
        }
        assert_eq!(
            run(&gif_with(400, 400, 1, (1, 1))),
            Err(ImageError::Dimensions)
        );
    }

    #[test]
    fn a_gif_declaring_huge_dimensions_is_refused_from_its_header() {
        let mut bytes = gif_with(64, 64, 1, (1, 1));
        // Logical screen 65535 x 65535: a 16 GiB bitmap if decoded.
        bytes.get_mut(6..10).unwrap().copy_from_slice(&[0xFF; 4]);
        assert_eq!(run(&bytes), Err(ImageError::Dimensions));
    }

    #[test]
    fn a_png_declaring_a_huge_bitmap_is_refused_without_inflating_it() {
        let bytes = png_header_only(100_000, 100_000);
        assert!(bytes.len() < 100, "{}", bytes.len());
        assert_eq!(run(&bytes), Err(ImageError::Dimensions));
    }

    #[test]
    fn animated_gifs_count_frames_up_to_the_limit() {
        let animated = run(&gif_with(64, 64, 50, (64, 64))).unwrap();
        assert_eq!(animated.frames, 50);
        assert!(animated.animated());
        assert_eq!(run(&gif_with(64, 64, 51, (8, 8))), Err(ImageError::Frames));
    }

    #[test]
    fn a_gif_with_far_more_frames_stops_at_the_limit_without_decoding() {
        // Garbage LZW data in every frame: a decoder would fail on the
        // first one; the count only reads frame headers.
        let few = gif_garbage_frames(3);
        let mut options = gif::DecodeOptions::new();
        options.check_lzw_end_code(true);
        let mut decoder = options.read_info(Cursor::new(&few)).unwrap();
        assert!(
            decoder.read_next_frame().is_err(),
            "the fixture's frames must not decode"
        );
        assert_eq!(run(&few).unwrap().frames, 3);
        let many = gif_garbage_frames(100_000);
        assert_eq!(run(&many), Err(ImageError::Frames));
    }

    #[test]
    fn a_frame_outside_the_logical_screen_is_refused() {
        assert_eq!(
            run(&gif_with(32, 32, 1, (64, 64))),
            Err(ImageError::Unreadable)
        );
    }

    #[test]
    fn animated_pngs_are_refused() {
        assert_eq!(run(&apng(2)), Err(ImageError::AnimatedPng));
        assert_eq!(run(&apng(1)), Err(ImageError::AnimatedPng));
    }

    #[test]
    fn other_formats_are_refused_by_content() {
        let webp = b"RIFF\x1a\x00\x00\x00WEBPVP8L\x0d\x00\x00\x00\x2f\x00\x00\x00\x10\x07\x10\x11\x11\x88\x88\xfe\x07\x00";
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"></svg>"#;
        for bytes in [&webp[..], &svg[..], b"", b"BM\x00\x00", b"GIF8"] {
            assert_eq!(run(bytes), Err(ImageError::Format), "{bytes:?}");
        }
    }

    /// One PNG chunk: length, type, data and its CRC-32.
    fn chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
        out.extend_from_slice(&kind);
        out.extend_from_slice(data);
        let crc = !out[4..].iter().fold(u32::MAX, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                }
            })
        });
        out.extend_from_slice(&crc.to_be_bytes());
        out
    }

    /// The signature and `IHDR` of `png(width, height)`.
    fn png_head(width: u32, height: u32) -> Vec<u8> {
        png(width, height)[..33].to_vec()
    }

    #[test]
    fn a_png_without_image_data_is_refused() {
        let mut bytes = png_head(64, 64);
        bytes.extend(chunk(*b"IEND", &[]));
        assert_eq!(bytes.len(), 45);
        assert_eq!(run(&bytes), Err(ImageError::Unreadable));
    }

    #[test]
    fn bytes_after_the_end_marker_are_refused() {
        for (name, mut bytes) in [
            ("png", png(64, 64)),
            ("jpeg", jpeg(64, 48)),
            ("gif", gif_with(40, 40, 1, (40, 40))),
        ] {
            assert!(run(&bytes).is_ok(), "{name}");
            bytes.extend_from_slice(b"hidden payload");
            assert_eq!(run(&bytes), Err(ImageError::Unreadable), "{name}");
        }
    }

    #[test]
    fn a_jpeg_cut_short_is_refused() {
        let bytes = jpeg(64, 48);
        assert_eq!(&bytes[bytes.len() - 2..], &[0xFF, 0xD9]);
        assert_eq!(run(&bytes[..bytes.len() - 2]), Err(ImageError::Unreadable));
        assert_eq!(run(&bytes[..bytes.len() - 40]), Err(ImageError::Unreadable));
        let gif = gif_with(40, 40, 1, (40, 40));
        assert_eq!(run(&gif[..gif.len() - 1]), Err(ImageError::Unreadable));
    }

    #[test]
    fn a_png_of_many_tiny_chunks_is_refused_at_the_chunk_bound() {
        let full = png(64, 64);
        let mut bytes = png_head(64, 64);
        for _ in 0..5000 {
            bytes.extend(chunk(*b"tEXt", &[]));
        }
        bytes.extend_from_slice(&full[33..]);
        assert_eq!(run(&bytes), Err(ImageError::Unreadable));
    }

    fn segment(code: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![0xFF, code];
        out.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
        out.extend_from_slice(body);
        out
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    /// The same pixels must come out of the stripped file.
    fn same_pixels(before: &[u8], after: &[u8]) {
        let before = image::load_from_memory(before).unwrap().to_rgba8();
        let after = image::load_from_memory(after).unwrap().to_rgba8();
        assert_eq!(before, after);
    }

    /// The orientation the `image` crate reads from a file.
    fn read_orientation(bytes: &[u8]) -> image::metadata::Orientation {
        let reader = image::ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .unwrap();
        let mut decoder = reader.into_decoder().unwrap();
        image::ImageDecoder::orientation(&mut decoder).unwrap()
    }

    /// A TIFF block (the body of EXIF) as a camera writes it: make, model,
    /// `orientation` if given, a date, an EXIF directory with a user
    /// comment, a GPS directory with a latitude, and an `IFD1` thumbnail.
    fn camera_tiff(orientation: Option<u16>, little: bool) -> Vec<u8> {
        let w16 = |value: u16| {
            if little {
                value.to_le_bytes()
            } else {
                value.to_be_bytes()
            }
        };
        let w32 = |value: usize| {
            let value = u32::try_from(value).unwrap();
            if little {
                value.to_le_bytes()
            } else {
                value.to_be_bytes()
            }
        };
        let entry = |out: &mut Vec<u8>, tag: u16, kind: u16, count: usize, value: [u8; 4]| {
            out.extend_from_slice(&w16(tag));
            out.extend_from_slice(&w16(kind));
            out.extend_from_slice(&w32(count));
            out.extend_from_slice(&value);
        };
        let ifd0_entries = if orientation.is_some() { 6 } else { 5 };
        let make = 8 + 2 + 12 * ifd0_entries + 4;
        let model = make + 10;
        let date = model + 10;
        let exif_ifd = date + 20;
        let comment = exif_ifd + 18;
        let gps_ifd = comment + 22;
        let latitude = gps_ifd + 18;
        let ifd1 = latitude + 24;
        let thumbnail = ifd1 + 30;
        let mut out = if little {
            b"II*\0".to_vec()
        } else {
            b"MM\0*".to_vec()
        };
        out.extend_from_slice(&w32(8));
        out.extend_from_slice(&w16(u16::try_from(ifd0_entries).unwrap()));
        entry(&mut out, 0x010F, 2, 10, w32(make));
        entry(&mut out, 0x0110, 2, 10, w32(model));
        if let Some(value) = orientation {
            let [a, b] = w16(value);
            entry(&mut out, 0x0112, 3, 1, [a, b, 0, 0]);
        }
        entry(&mut out, 0x0132, 2, 20, w32(date));
        entry(&mut out, 0x8769, 4, 1, w32(exif_ifd));
        entry(&mut out, 0x8825, 4, 1, w32(gps_ifd));
        out.extend_from_slice(&w32(ifd1));
        out.extend_from_slice(b"SecretCam\0SecretPro\x002026:12:06 12:00:00\0");
        assert_eq!(out.len(), exif_ifd);
        out.extend_from_slice(&w16(1));
        entry(&mut out, 0x9286, 7, 22, w32(comment));
        out.extend_from_slice(&w32(0));
        out.extend_from_slice(b"ASCII\0\0\0secret comment");
        out.extend_from_slice(&w16(1));
        entry(&mut out, 0x0002, 5, 3, w32(latitude));
        out.extend_from_slice(&w32(0));
        for value in [59, 1, 54, 1, 50, 1] {
            out.extend_from_slice(&w32(value));
        }
        out.extend_from_slice(&w16(2));
        entry(&mut out, 0x0201, 4, 1, w32(thumbnail));
        entry(&mut out, 0x0202, 4, 1, w32(13));
        out.extend_from_slice(&w32(0));
        out.extend_from_slice(b"THUMBNAILDATA");
        out
    }

    /// `plain` with `segments` in place of its own `APP0`.
    fn jpeg_with(plain: &[u8], segments: &[Vec<u8>]) -> Vec<u8> {
        assert_eq!(&plain[..4], &[0xFF, 0xD8, 0xFF, 0xE0]);
        let rest = 4 + usize::from(u16::from_be_bytes([plain[4], plain[5]]));
        let mut out = vec![0xFF, 0xD8];
        for segment in segments {
            out.extend_from_slice(segment);
        }
        out.extend_from_slice(&plain[rest..]);
        out
    }

    /// `profile` as `pieces` `APP2` segments.
    fn icc_segments(profile: &[u8], pieces: usize) -> Vec<Vec<u8>> {
        let size = profile.len().div_ceil(pieces);
        let count = u8::try_from(pieces).unwrap();
        profile
            .chunks(size)
            .enumerate()
            .map(|(index, piece)| {
                let mut body = b"ICC_PROFILE\0".to_vec();
                body.extend_from_slice(&[u8::try_from(index + 1).unwrap(), count]);
                body.extend_from_slice(piece);
                segment(0xE2, &body)
            })
            .collect()
    }

    /// An `iCCP` chunk body: `name`, then `profile` compressed.
    fn iccp(name: &[u8], profile: &[u8]) -> Vec<u8> {
        let mut body = name.to_vec();
        body.extend_from_slice(&[0, 0]);
        body.extend(miniz_oxide::deflate::compress_to_vec_zlib(profile, 6));
        body
    }

    /// The colour profile the `image` crate reads from a file.
    fn read_profile(bytes: &[u8]) -> Option<Vec<u8>> {
        let reader = image::ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .unwrap();
        let mut decoder = reader.into_decoder().unwrap();
        image::ImageDecoder::icc_profile(&mut decoder).unwrap()
    }

    const PERSONAL: [&[u8]; 9] = [
        b"SecretCam",
        b"SecretPro",
        b"2026:12:06",
        b"secret comment",
        b"THUMBNAILDATA",
        b"xmpmeta",
        b"a comment",
        b"IPTC",
        b"THUMBS",
    ];

    #[test]
    fn jpeg_metadata_is_removed_and_orientation_and_rendering_are_kept() {
        let plain = jpeg(64, 48);
        let mut jfif = b"JFIF\0\x01\x02\x01\x00\x48\x00\x48".to_vec();
        // A 2 x 1 thumbnail.
        jfif.extend_from_slice(b"\x02\x01THUMBS");
        let profile = personal_profile(4);
        for little in [false, true] {
            let mut exif = b"Exif\0\0".to_vec();
            exif.extend(camera_tiff(Some(6), little));
            let mut segments = vec![
                segment(0xE0, &jfif),
                segment(0xE1, &exif),
                segment(0xE1, b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta/>"),
                segment(0xE0, b"JFXX\0\x10THUMBS"),
            ];
            // The profile in two pieces, the second first.
            let mut pieces = icc_segments(&profile, 2);
            pieces.reverse();
            segments.extend(pieces);
            segments.extend([
                segment(0xE2, b"FPXR\0flashpix"),
                segment(0xE2, b"MPF\0II*\0"),
                segment(0xED, b"Photoshop 3.0\0IPTC byline"),
                segment(0xEE, b"Adobe\0\x64\0\0\0\0\x01hidden text after it"),
                segment(0xEF, b"private"),
                segment(0xFE, b"a comment"),
            ]);
            let bytes = jpeg_with(&plain, &segments);
            assert!(contains(&bytes, b"SecretCam"));
            assert_eq!(read_orientation(&bytes), Orientation::Rotate90);
            let prepared = prepare(&bytes, 50).unwrap();
            let out = &prepared.bytes;
            for gone in PERSONAL.iter().chain(&PROFILE_PERSONAL).chain(&[
                &b"FPXR"[..],
                b"MPF",
                b"JFXX",
                b"private",
                b"hidden text",
            ]) {
                assert!(
                    !icc_contains(out, gone),
                    "{:?}",
                    String::from_utf8_lossy(gone)
                );
            }
            // The profile, sanitized, in one segment where it began.
            let decoded = read_profile(out).unwrap();
            assert_eq!(Some(decoded), icc::sanitize(&profile).unwrap());
            assert_eq!(
                out.windows(12).filter(|w| *w == b"ICC_PROFILE\0").count(),
                1
            );
            assert!(contains(out, &segment(0xEE, b"Adobe\0\x64\0\0\0\0\x01")));
            // Only the orientation is left of EXIF.
            let mut minimal = vec![0xFF, 0xE1, 0, 34];
            minimal.extend_from_slice(
                b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0",
            );
            assert!(contains(out, &minimal));
            // The JFIF header with its density, without the thumbnail.
            assert!(contains(out, b"JFIF\0\x01\x02\x01\x00\x48\x00\x48\x00\x00"));
            assert_eq!(read_orientation(out), Orientation::Rotate90);
            let checked = prepared.checked;
            assert_eq!(
                (checked.width, checked.height, checked.orientation),
                (48, 64, Some(6))
            );
            same_pixels(&plain, out);
            // Stripping again changes nothing.
            assert_eq!(prepare(out, 50).unwrap(), prepared);
        }
        // A plain encoder output passes through unchanged.
        assert_eq!(prepare(&plain, 50).unwrap().bytes, plain);
    }

    #[test]
    fn jpeg_exif_without_an_orientation_or_unreadable_leaves_no_exif() {
        let plain = jpeg(64, 48);
        let mut cases = Vec::new();
        for tiff in [
            camera_tiff(None, false),
            camera_tiff(Some(1), true),
            // Orientation 9 does not exist.
            camera_tiff(Some(9), false),
        ] {
            let mut exif = b"Exif\0\0".to_vec();
            exif.extend(tiff);
            cases.push(exif);
        }
        let mut broken = b"Exif\0\0".to_vec();
        broken.extend(camera_tiff(Some(6), false));
        // IFD0 points past the end of the block.
        broken[10..14].copy_from_slice(&[0x7F, 0, 0, 0]);
        cases.push(broken);
        let mut cut = b"Exif\0\0".to_vec();
        // The orientation entry is cut in half.
        cut.extend_from_slice(&camera_tiff(Some(6), false)[..8 + 2 + 12 * 2 + 6]);
        cases.push(cut);
        cases.push(b"Exif\0\0XX\0*garbage".to_vec());
        for exif in cases {
            let bytes = jpeg_with(&plain, &[segment(0xE1, &exif), segment(0xFE, b"a comment")]);
            let prepared = prepare(&bytes, 50).unwrap();
            assert!(!contains(&prepared.bytes, b"Exif"));
            assert_eq!(
                prepared.bytes,
                plain[..2]
                    .iter()
                    .chain(&plain[20..])
                    .copied()
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                (
                    prepared.checked.width,
                    prepared.checked.height,
                    prepared.checked.orientation
                ),
                (64, 48, None)
            );
            assert_eq!(read_orientation(&prepared.bytes), Orientation::NoTransforms);
        }
    }

    #[test]
    fn two_exif_blocks_that_disagree_are_refused() {
        let plain = jpeg(64, 48);
        let exif = |value| {
            let mut out = b"Exif\0\0".to_vec();
            out.extend(camera_tiff(Some(value), false));
            segment(0xE1, &out)
        };
        assert_eq!(
            prepare(&jpeg_with(&plain, &[exif(6), exif(3)]), 50).map(|p| p.checked),
            Err(ImageError::Unreadable)
        );
        let agreeing = prepare(&jpeg_with(&plain, &[exif(6), exif(6)]), 50).unwrap();
        assert_eq!(agreeing.checked.orientation, Some(6));
        assert_eq!(
            agreeing.bytes.windows(4).filter(|w| *w == b"Exif").count(),
            1
        );
    }

    /// A PNG chunk list with `chunks` before the image data of `plain`.
    fn png_with(plain: &[u8], chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut out = plain[..33].to_vec();
        for chunk in chunks {
            out.extend_from_slice(chunk);
        }
        out.extend_from_slice(&plain[33..]);
        out
    }

    #[test]
    fn png_metadata_is_removed_and_orientation_and_rendering_are_kept() {
        let plain = png(64, 40);
        let profile = personal_profile(2);
        let bytes = png_with(
            &plain,
            &[
                chunk(*b"gAMA", &[0, 0, 0xB1, 0x8F]),
                chunk(*b"sRGB", &[0]),
                chunk(*b"tEXt", b"Author\0SecretCam"),
                chunk(*b"zTXt", b"Comment\0\0x"),
                chunk(*b"iTXt", b"Place\0\0\0\0\0secret comment"),
                chunk(*b"eXIf", &camera_tiff(Some(8), true)),
                chunk(*b"tIME", &[7, 234, 12, 6, 12, 0, 0]),
                chunk(*b"pHYs", &[0, 0, 11, 19, 0, 0, 11, 19, 1]),
                chunk(*b"bKGD", &[0, 1, 0, 2, 0, 3]),
                chunk(*b"prVt", b"private"),
                chunk(*b"zzZz", b"unknown"),
                chunk(*b"iCCP", &iccp(b"Ada's camera", &profile)),
            ],
        );
        assert_eq!(read_orientation(&bytes), Orientation::Rotate270);
        let prepared = prepare(&bytes, 50).unwrap();
        let out = &prepared.bytes;
        for gone in [
            &b"tEXt"[..],
            b"zTXt",
            b"iTXt",
            b"tIME",
            b"prVt",
            b"zzZz",
            b"SecretCam",
            b"SecretPro",
            b"2026:12:06",
            b"secret comment",
            b"THUMBNAILDATA",
        ] {
            assert!(!contains(out, gone), "{:?}", String::from_utf8_lossy(gone));
        }
        for kept in [&b"gAMA"[..], b"sRGB", b"pHYs", b"bKGD"] {
            assert!(contains(out, kept), "{:?}", String::from_utf8_lossy(kept));
        }
        let mut minimal = 26_u32.to_be_bytes().to_vec();
        minimal.extend_from_slice(
            b"eXIfMM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x08\0\0\0\0\0\0",
        );
        assert!(contains(out, &minimal));
        assert_eq!(read_orientation(out), Orientation::Rotate270);
        assert_eq!((prepared.checked.width, prepared.checked.height), (40, 64));
        // The colour profile keeps its colours and loses its name, date,
        // device and text.
        assert!(!contains(out, b"Ada's camera") && contains(out, b"ICC profile\0\0"));
        let kept = read_profile(out).unwrap();
        assert_eq!(Some(kept.clone()), icc::sanitize(&profile).unwrap());
        for personal in PROFILE_PERSONAL {
            assert!(!icc_contains(&kept, personal));
        }
        same_pixels(&plain, out);
        assert_eq!(prepare(out, 50).unwrap(), prepared);
        assert_eq!(prepare(&plain, 50).unwrap().bytes, plain);
        // An unknown critical chunk is refused, as a decoder would.
        let critical = png_with(&plain, &[chunk(*b"XyZw", b"?")]);
        assert_eq!(run(&critical), Err(ImageError::Unreadable));
    }

    #[test]
    fn a_png_exif_that_decoders_ignore_is_dropped_and_not_honoured() {
        let plain = png(64, 40);
        let mut bad_crc = chunk(*b"eXIf", &camera_tiff(Some(6), false));
        let last = bad_crc.len() - 1;
        bad_crc[last] ^= 1;
        let after = {
            let mut out = plain[..plain.len() - 12].to_vec();
            out.extend(chunk(*b"eXIf", &camera_tiff(Some(6), false)));
            out.extend_from_slice(&plain[plain.len() - 12..]);
            out
        };
        for bytes in [png_with(&plain, &[bad_crc]), after] {
            assert_eq!(read_orientation(&bytes), Orientation::NoTransforms);
            let prepared = prepare(&bytes, 50).unwrap();
            assert_eq!(prepared.bytes, plain);
            assert_eq!((prepared.checked.width, prepared.checked.height), (64, 40));
        }
    }

    #[test]
    fn gif_metadata_and_plain_text_are_removed_and_looping_is_kept() {
        let plain = {
            let mut out = Vec::new();
            {
                let mut encoder =
                    gif::Encoder::new(&mut out, 40, 40, &[0, 0, 0, 255, 255, 255]).unwrap();
                encoder.set_repeat(gif::Repeat::Infinite).unwrap();
                for _ in 0..2 {
                    let mut frame = gif::Frame::from_indexed_pixels(40, 40, vec![1; 1600], None);
                    frame.delay = 5;
                    encoder.write_frame(&frame).unwrap();
                }
            }
            out
        };
        assert!(contains(&plain, b"NETSCAPE2.0"));
        let first = plain
            .windows(2)
            .position(|pair| pair == [0x21, 0xF9])
            .unwrap();
        let text = [
            0x21, 0x01, 12, 0, 0, 0, 0, 8, 0, 8, 0, 8, 8, 0, 1, 2, b'h', b'i', 0,
        ];
        // A second looping extension with the same count as the encoder's,
        // and an XMP packet in sub-blocks after the count.
        let padded = [
            &[0x21, 0xFF, 11][..],
            b"ANIMEXTS1.0",
            &[3, 1, 0, 0, 5],
            b"<xmp>",
            &[0],
        ]
        .concat();
        let mut bytes = plain[..first].to_vec();
        bytes.extend_from_slice(&[0x21, 0xFE, 9]);
        bytes.extend_from_slice(b"a comment");
        bytes.push(0);
        bytes.extend_from_slice(&[0x21, 0xFF, 11]);
        bytes.extend_from_slice(b"XMP DataXMP");
        bytes.extend_from_slice(&[5]);
        bytes.extend_from_slice(b"<xmp>");
        bytes.push(0);
        bytes.extend_from_slice(&[0x21, 0x77, 3, 1, 2, 3, 0]);
        bytes.extend_from_slice(&padded);
        bytes.extend_from_slice(&text);
        bytes.extend_from_slice(&plain[first..]);
        let prepared = prepare(&bytes, 50).unwrap();
        assert_eq!(prepared.checked.frames, 2);
        let out = &prepared.bytes;
        assert!(!contains(out, b"a comment") && !contains(out, b"XMP"));
        assert!(!contains(out, &[0x21, 0x77]) && !contains(out, b"<xmp>"));
        // The first looping extension stays; the repeat says the same, and
        // goes.
        assert!(contains(out, b"NETSCAPE2.0") && !contains(out, b"ANIMEXTS1.0"));
        // Plain text is a hidden text field: no decoder the app uses draws it.
        assert!(!contains(out, &text));
        // Exactly the comment, XMP, unknown, repeated looping and plain text
        // blocks are gone.
        assert_eq!(out, &plain);
        let frames = |bytes: &[u8]| {
            let mut options = gif::DecodeOptions::new();
            options.set_color_output(gif::ColorOutput::RGBA);
            let mut decoder = options.read_info(Cursor::new(bytes)).unwrap();
            let mut all = Vec::new();
            while let Some(frame) = decoder.read_next_frame().unwrap() {
                all.push((frame.delay, frame.buffer.to_vec()));
            }
            all
        };
        // The gif crate stops at the unknown label, so compare without it.
        let unknown = bytes.windows(2).position(|w| w == [0x21, 0x77]).unwrap();
        let mut readable = bytes.clone();
        readable.drain(unknown..unknown + 7);
        assert_eq!(frames(&readable), frames(out));
        assert_eq!(prepare(out, 50).unwrap(), prepared);
    }

    /// A colour profile is rebuilt only from a whole, consistent set of
    /// parts, and never inflated or reassembled past the profile bound.
    #[test]
    fn colour_profiles_are_rebuilt_only_within_bounds() {
        let profile = personal_profile(4);
        let plain = jpeg(48, 32);
        let pieces = icc_segments(&profile, 3);
        let renumbered = |sequence: u8, count: u8| {
            let mut piece = pieces[1].clone();
            piece[16] = sequence;
            piece[17] = count;
            piece
        };
        for (name, segments) in [
            ("missing", vec![pieces[0].clone(), pieces[2].clone()]),
            (
                "repeated",
                vec![
                    pieces[0].clone(),
                    pieces[1].clone(),
                    pieces[1].clone(),
                    pieces[2].clone(),
                ],
            ),
            (
                "zero",
                vec![pieces[0].clone(), renumbered(0, 3), pieces[2].clone()],
            ),
            (
                "past the count",
                vec![pieces[0].clone(), renumbered(4, 3), pieces[2].clone()],
            ),
            (
                "another count",
                vec![pieces[0].clone(), renumbered(2, 4), pieces[2].clone()],
            ),
            ("count zero", vec![renumbered(1, 0)]),
        ] {
            assert_eq!(
                run(&jpeg_with(&plain, &segments)),
                Err(ImageError::Unreadable),
                "{name}"
            );
        }
        assert!(run(&jpeg_with(&plain, &pieces)).is_ok());
        // Past the bound, reassembled or inflated: 255 segments of 64 KiB,
        // and a zlib stream of 2 MiB of zeros.
        let filler = vec![0_u8; 65_000];
        let big: Vec<Vec<u8>> = (1..=255_u8)
            .map(|sequence| {
                let body = [&b"ICC_PROFILE\0"[..], &[sequence, 255], &filler].concat();
                segment(0xE2, &body)
            })
            .collect();
        assert_eq!(run(&jpeg_with(&plain, &big)), Err(ImageError::Unreadable));
        let zeros = vec![0_u8; 2 * 1024 * 1024];
        let bomb = png_with(&png(64, 40), &[chunk(*b"iCCP", &iccp(b"big", &zeros))]);
        assert_eq!(run(&bomb), Err(ImageError::Unreadable));
    }

    /// A profile of lookup tables, alone or beside the matrix of
    /// `personal_profile(4)`, with text inside its table.
    fn table_profile(with_matrix: bool) -> Vec<u8> {
        let profile = personal_profile(4);
        let mut table = b"mft2\0\0\0\0".to_vec();
        table.extend_from_slice(&[3, 3, 2, 0]);
        table.extend(std::iter::repeat_n(b"Ada Lovelace ", 2000).flatten());
        let mut tags: Vec<_> = tags_of(&profile)
            .into_iter()
            .filter(|(tag, _)| {
                with_matrix
                    || !matches!(
                        tag,
                        b"rXYZ" | b"gXYZ" | b"bXYZ" | b"rTRC" | b"gTRC" | b"bTRC"
                    )
            })
            .collect();
        tags.push((*b"A2B0", table.clone()));
        tags.push((*b"B2A0", table));
        assemble(&profile[..128], &tags)
    }

    /// A profile without a matrix (lookup tables only) is removed and the
    /// image kept, showing in default colours; one with a matrix beside its
    /// tables keeps the matrix only.
    #[test]
    fn colour_profiles_without_a_matrix_are_removed_and_the_image_kept() {
        let plain_png = png(64, 40);
        let plain_jpeg = jpeg(48, 32);
        for with_matrix in [false, true] {
            let profile = table_profile(with_matrix);
            let expected = icc::sanitize(&profile).unwrap();
            assert_eq!(expected.is_some(), with_matrix);
            let uploads = [
                png_with(&plain_png, &[chunk(*b"iCCP", &iccp(b"camera", &profile))]),
                jpeg_with(&plain_jpeg, &icc_segments(&profile, 2)),
            ];
            for upload in uploads {
                let prepared = prepare(&upload, 50).unwrap();
                let out = &prepared.bytes;
                assert!(!icc_contains(out, b"Ada Lovelace"));
                assert_eq!(read_profile(out), expected, "{with_matrix}");
                if !with_matrix {
                    assert!(!contains(out, b"iCCP") && !contains(out, b"ICC_PROFILE"));
                }
                assert_eq!(prepare(out, 50).unwrap(), prepared);
            }
        }
    }

    /// An `iCCP` chunk with a bad CRC, which decoders ignore, is dropped
    /// rather than written back with a good one.
    #[test]
    fn a_png_profile_with_a_bad_crc_is_dropped() {
        let plain = png(64, 40);
        let mut bad = chunk(*b"iCCP", &iccp(b"camera", &personal_profile(4)));
        let last = bad.len() - 1;
        bad[last] ^= 1;
        let upload = png_with(&plain, &[bad]);
        let prepared = prepare(&upload, 50).unwrap();
        assert_eq!(prepared.bytes, plain);
        assert_eq!(read_profile(&prepared.bytes), None);
    }

    /// A 32x32 PNG of `colour` with `chunks` just before its image data.
    fn png_of(colour: png::ColorType, chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, 32, 32);
            encoder.set_color(colour);
            encoder.set_depth(png::BitDepth::Eight);
            if colour == png::ColorType::Indexed {
                encoder.set_palette(vec![0, 0, 0, 255, 255, 255]);
            }
            let mut writer = encoder.write_header().unwrap();
            let pixels = vec![0_u8; 32 * 32 * colour.samples()];
            writer.write_image_data(&pixels).unwrap();
        }
        let data = out.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
        let mut with = out[..data].to_vec();
        for chunk in chunks {
            with.extend_from_slice(chunk);
        }
        with.extend_from_slice(&out[data..]);
        with
    }

    /// A PNG chunk kept byte for byte must have the length its structure
    /// and the colour type give it; any other length is refused as
    /// malformed.
    #[test]
    fn png_chunks_kept_must_have_their_own_length() {
        use png::ColorType::{Grayscale, Indexed, Rgb, Rgba};
        // PNG: each wrong length is refused; each right one passes.
        let wrong = [
            (Rgba, chunk(*b"pHYs", &vec![1; 100_000])),
            (Rgba, chunk(*b"gAMA", &[0, 0, 0xB1, 0x8F, 0])),
            (Rgba, chunk(*b"cHRM", &[0; 33])),
            (Rgba, chunk(*b"sRGB", &[0, 0])),
            (Rgba, chunk(*b"cICP", &[1, 13, 0, 1, 0])),
            (Rgba, chunk(*b"mDCv", &[0; 25])),
            (Rgba, chunk(*b"cLLi", &[0; 9])),
            (Rgba, chunk(*b"sBIT", &[8, 8, 8])),
            (Rgba, chunk(*b"bKGD", &[0, 0])),
            (Rgb, chunk(*b"tRNS", &[0; 8])),
            (Rgb, chunk(*b"sBIT", &[8, 8, 8, 8])),
            (Grayscale, chunk(*b"tRNS", &[0, 0, 0])),
            (Grayscale, chunk(*b"bKGD", &[0, 0, 0, 0, 0, 0])),
            (Grayscale, chunk(*b"PLTE", &[0, 0, 0])),
            (Indexed, chunk(*b"tRNS", &[0, 255, 7])),
            (Indexed, chunk(*b"bKGD", &[0, 0])),
        ];
        for (colour, bad) in wrong {
            let kind = String::from_utf8_lossy(&bad[4..8]).into_owned();
            assert_eq!(
                run(&png_of(colour, &[bad])),
                Err(ImageError::Unreadable),
                "{kind} in {colour:?}"
            );
        }
        let right = [
            (Rgba, chunk(*b"pHYs", &[0, 0, 11, 19, 0, 0, 11, 19, 1])),
            (Rgba, chunk(*b"gAMA", &[0, 0, 0xB1, 0x8F])),
            (Rgba, chunk(*b"sBIT", &[8, 8, 8, 8])),
            (Rgba, chunk(*b"bKGD", &[0; 6])),
            (Rgb, chunk(*b"tRNS", &[0; 6])),
            (Grayscale, chunk(*b"tRNS", &[0, 0])),
            (Grayscale, chunk(*b"sBIT", &[8])),
            (Indexed, chunk(*b"tRNS", &[0, 255])),
            (Indexed, chunk(*b"bKGD", &[1])),
        ];
        for (colour, good) in right {
            let kind = String::from_utf8_lossy(&good[4..8]).into_owned();
            let bytes = png_of(colour, std::slice::from_ref(&good));
            let prepared = prepare(&bytes, 50).unwrap_or_else(|e| panic!("{kind}: {e:?}"));
            assert!(contains(&prepared.bytes, &good), "{kind} in {colour:?}");
            // Each is written once: a repeat that says the same goes, and
            // one that differs is refused, so repeats cannot carry data.
            let twice = png_of(colour, &[good.clone(), good.clone()]);
            assert_eq!(prepare(&twice, 50).unwrap(), prepared, "{kind} twice");
            let mut other = good.clone();
            let last_data = other.len() - 5;
            other[last_data] ^= 1;
            let other = chunk(other[4..8].try_into().unwrap(), &other[8..other.len() - 4]);
            let differ = png_of(colour, &[good.clone(), other]);
            assert_eq!(run(&differ), Err(ImageError::Unreadable), "{kind} differs");
        }
        // Transparency in an image with an alpha channel, which decoders
        // ignore, is dropped and the image accepted.
        for colour in [Rgba, png::ColorType::GrayscaleAlpha] {
            let with = png_of(colour, &[chunk(*b"tRNS", &[0, 0, 0, 0, 0, 0])]);
            assert_eq!(prepare(&with, 50).unwrap().bytes, png_of(colour, &[]));
        }
        // Image data may come in several chunks.
        let plain = png_of(Rgba, &[]);
        let data = plain.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
        let split = [&plain[..data], &chunk(*b"IDAT", &[])[..], &plain[data..]].concat();
        assert!(run(&split).is_ok());
    }

    /// The Adobe segment is cut back to the 12 bytes decoders read; tables
    /// and headers of any length but the one their fields add up to are
    /// refused as malformed.
    #[test]
    fn jpeg_segments_kept_are_held_to_their_structure() {
        // JPEG: the Adobe segment keeps its 12 bytes and loses 60 KB of text
        // after them.
        let plain = jpeg(48, 32);
        let mut adobe = b"Adobe d    ".to_vec();
        adobe.extend(std::iter::repeat_n(b'x', 60_000));
        let prepared = prepare(&jpeg_with(&plain, &[segment(0xEE, &adobe)]), 50).unwrap();
        assert!(contains(&prepared.bytes, &segment(0xEE, &adobe[..12])));
        assert!(!contains(&prepared.bytes, b"xxxx"));
        same_pixels(&plain, &prepared.bytes);
        // A repeat that says the same goes; one that differs is refused.
        let same = jpeg_with(
            &plain,
            &[segment(0xEE, &adobe), segment(0xEE, &adobe[..12])],
        );
        assert_eq!(prepare(&same, 50).unwrap(), prepared);
        let mut other = adobe[..12].to_vec();
        other[11] = 2;
        let differ = jpeg_with(&plain, &[segment(0xEE, &adobe), segment(0xEE, &other)]);
        assert_eq!(run(&differ), Err(ImageError::Unreadable));
        // Tables and headers whose length is not what their own fields add
        // up to are refused.
        let frame = |extra: &[u8]| {
            segment(
                0xC0,
                &[&[8, 0, 48, 0, 64, 1, 1, 0x11, 0][..], extra].concat(),
            )
        };
        let scan = |extra: &[u8]| segment(0xDA, &[&[1, 1, 0, 0, 63, 0][..], extra].concat());
        let build = |tables: &[Vec<u8>], frame: &[u8], scan: &[u8]| {
            let mut out = vec![0xFF, 0xD8];
            for table in tables {
                out.extend_from_slice(table);
            }
            out.extend_from_slice(frame);
            out.extend_from_slice(scan);
            out.extend_from_slice(&[0x12, 0x34, 0xFF, 0xD9]);
            out
        };
        let quantization = [&[0][..], &[1; 64]].concat();
        let mut huffman = vec![0x00, 1];
        huffman.extend_from_slice(&[0; 15]);
        huffman.push(5);
        let tables = [
            segment(0xDB, &quantization),
            segment(0xDB, &[&[0x10][..], &[1; 128]].concat()),
            segment(0xC4, &huffman),
            segment(0xDD, &[0, 4]),
        ];
        let good = build(&tables, &frame(&[]), &scan(&[]));
        assert_eq!(prepare(&good, 50).unwrap().bytes, good);
        let bad_tables = [
            segment(0xDB, &[&quantization[..], &[9]].concat()),
            segment(0xDB, &quantization[..64]),
            segment(0xDB, &[&[0x20][..], &[1; 64]].concat()),
            segment(0xDB, &[&[0x04][..], &[1; 64]].concat()),
            segment(0xDB, &[]),
            segment(0xC4, &[&huffman[..], &[6]].concat()),
            segment(0xC4, &huffman[..17]),
            segment(0xC4, &[&[0x20][..], &huffman[1..]].concat()),
            segment(0xC4, &[&[0x04][..], &huffman[1..]].concat()),
            segment(0xDD, &[0, 4, 0]),
            segment(0xDD, &[0]),
        ];
        for bad in bad_tables {
            let bytes = build(std::slice::from_ref(&bad), &frame(&[]), &scan(&[]));
            assert_eq!(run(&bytes), Err(ImageError::Unreadable), "{bad:02x?}");
        }
        for bytes in [
            build(&[], &frame(&[0]), &scan(&[])),
            build(&[], &frame(&[]), &scan(&[0])),
        ] {
            assert_eq!(run(&bytes), Err(ImageError::Unreadable));
        }
        let mut dnl = build(&[], &frame(&[]), &scan(&[]));
        dnl.truncate(dnl.len() - 2);
        dnl.extend(segment(0xDC, &[0, 48, 0]));
        dnl.extend_from_slice(&[0xFF, 0xD9]);
        assert_eq!(run(&dnl), Err(ImageError::Unreadable));
    }

    /// A graphic control extension of any length but 4 is refused; a
    /// looping extension is cut back to its loop count.
    #[test]
    fn gif_extensions_kept_are_held_to_their_structure() {
        // GIF: a graphic control extension of any length but 4 is refused.
        let gif = gif_with(40, 40, 1, (40, 40));
        let with = |block: &[u8]| [&gif[..19], block, &gif[19..]].concat();
        for bad in [
            &[0x21, 0xF9, 5, 0, 0, 0, 0, 0, 0][..],
            &[0x21, 0xF9, 3, 0, 0, 0, 0],
            &[0x21, 0xF9, 4, 0, 0, 0, 0, 3, b'a', b'b', b'c', 0],
        ] {
            assert_eq!(run(&with(bad)), Err(ImageError::Unreadable), "{bad:?}");
        }
        assert!(run(&with(&[0x21, 0xF9, 4, 0, 5, 0, 0, 0])).is_ok());
        // A looping extension is written back as its one 3-byte sub-block:
        // the loop count. A longer first sub-block and any after it go.
        let netscape = [
            &[0x21, 0xFF, 11][..],
            b"NETSCAPE2.0",
            &[12, 1, 7, 0],
            b"secret+12",
            &[6],
            b"<xmp/>",
            &[0],
        ]
        .concat();
        let out = prepare(&with(&netscape), 50).unwrap().bytes;
        let canonical = [&[0x21, 0xFF, 11][..], b"NETSCAPE2.0", &[3, 1, 7, 0, 0]].concat();
        assert_eq!(out, with(&canonical));
        // One without a loop count says nothing and goes.
        let countless = [&[0x21, 0xFF, 11][..], b"NETSCAPE2.0", &[3, 2, 0, 0, 0]].concat();
        assert_eq!(prepare(&with(&countless), 50).unwrap().bytes, gif);
        // An application extension with an empty identifier block ends
        // there, as decoders read it, and goes.
        assert_eq!(prepare(&with(&[0x21, 0xFF, 0]), 50).unwrap().bytes, gif);
        // Where decoders could read different loop counts the file is
        // refused: a count sub-block whose first byte is 1 only in its low
        // bits, one too short, or two that differ.
        for ambiguous in [
            [&[0x21, 0xFF, 11][..], b"NETSCAPE2.0", &[3, 9, 7, 0, 0]].concat(),
            [&[0x21, 0xFF, 11][..], b"NETSCAPE2.0", &[1, 1, 0]].concat(),
            [
                &[0x21, 0xFF, 11][..],
                b"NETSCAPE2.0",
                &[3, 1, 7, 0, 3, 1, 8, 0, 0],
            ]
            .concat(),
        ] {
            assert_eq!(
                run(&with(&ambiguous)),
                Err(ImageError::Unreadable),
                "{ambiguous:?}"
            );
        }
        // Two that agree are one.
        let agreeing = [
            &[0x21, 0xFF, 11][..],
            b"NETSCAPE2.0",
            &[3, 1, 7, 0, 3, 1, 7, 0, 0],
        ]
        .concat();
        assert_eq!(
            prepare(&with(&agreeing), 50).unwrap().bytes,
            with(&canonical)
        );
        // A repeat with the same count goes; one with another is refused.
        let again = [&[0x21, 0xFF, 11][..], b"ANIMEXTS1.0", &[3, 1, 7, 0, 0]].concat();
        let twice = with(&[&netscape[..], &again].concat());
        assert_eq!(prepare(&twice, 50).unwrap().bytes, with(&canonical));
        let other = [&[0x21, 0xFF, 11][..], b"ANIMEXTS1.0", &[3, 1, 8, 0, 0]].concat();
        let differ = with(&[&netscape[..], &other].concat());
        assert_eq!(run(&differ), Err(ImageError::Unreadable));
        // Of graphic controls before one frame, decoders apply the last (here
        // the frame's own, which the encoder wrote); it alone is written,
        // and one after the last frame goes.
        assert!(contains(&gif[19..], &[0x21, 0xF9]));
        let early = [0x21, 0xF9, 4, 0, 9, 0, 0, 0];
        let late = [0x21, 0xF9, 4, 0, 3, 0, 0, 0];
        let controls = with(&[&early[..], &late].concat());
        assert_eq!(prepare(&controls, 50).unwrap().bytes, gif);
        let trailer = gif.len() - 1;
        let dangling = [&gif[..trailer], &late[..], &gif[trailer..]].concat();
        assert_eq!(prepare(&dangling, 50).unwrap().bytes, gif);
    }

    #[test]
    fn jpeg_scans_with_stuffing_restarts_fill_and_a_second_scan_pass_unchanged() {
        // A structural JPEG (never decoded): a frame, two scans whose data
        // holds a stuffed 0xFF 0x00, a restart marker and a fill byte before
        // the next marker, and a DNL segment.
        let mut bytes = vec![0xFF, 0xD8];
        bytes.extend(segment(0xC2, &[8, 0, 48, 0, 64, 1, 1, 0x11, 0]));
        bytes.extend(segment(0xDD, &[0, 4]));
        bytes.extend(segment(0xDA, &[1, 1, 0, 0, 0, 0]));
        bytes.extend_from_slice(&[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD3, 0x56]);
        bytes.extend(segment(0xDC, &[0, 48]));
        bytes.extend(segment(0xDA, &[1, 1, 0, 1, 63, 0]));
        bytes.extend_from_slice(&[0x78, 0xFF, 0xD0, 0x9A]);
        bytes.extend_from_slice(&[0xFF, 0xD9]);
        let prepared = prepare(&bytes, 50).unwrap();
        assert_eq!((prepared.checked.width, prepared.checked.height), (64, 48));
        assert_eq!(prepared.bytes, bytes);
        // A fill byte before a marker is dropped, and so is TEM.
        let mut filled = bytes[..2].to_vec();
        filled.extend_from_slice(&[0xFF, 0x01, 0xFF]);
        filled.extend_from_slice(&bytes[2..]);
        assert_eq!(prepare(&filled, 50).unwrap().bytes, bytes);
        // A scan before the frame is refused.
        let mut early = vec![0xFF, 0xD8];
        early.extend(segment(0xDA, &[1, 1, 0, 0, 0, 0]));
        early.extend_from_slice(&[0x12, 0xFF, 0xD9]);
        assert_eq!(run(&early), Err(ImageError::Unreadable));
    }

    #[test]
    fn jpeg_forms_without_a_readable_size_or_end_are_refused() {
        let frame = segment(0xC0, &[8, 0, 48, 0, 64, 1, 1, 0x11, 0]);
        let scan = |out: &mut Vec<u8>| {
            out.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
            out.extend_from_slice(&[0x12, 0x34]);
        };
        let mut good = vec![0xFF, 0xD8];
        good.extend_from_slice(&frame);
        scan(&mut good);
        good.extend_from_slice(&[0xFF, 0xD9]);
        assert!(run(&good).is_ok());
        // Hierarchical (DHP, EXP), JPG, arithmetic conditioning (DAC),
        // JPGn, reserved codes and a second SOI, each before the frame
        // header.
        for code in [0xDE, 0xDF, 0xC8, 0xCC, 0xF0, 0xF7, 0xFD, 0x02, 0xBF, 0xD8] {
            let mut bytes = vec![0xFF, 0xD8];
            bytes.extend(segment(code, &[0, 0]));
            bytes.extend_from_slice(&good[2..]);
            assert_eq!(run(&bytes), Err(ImageError::Unreadable), "{code:#x}");
        }
        // A restart marker outside a scan.
        for code in [0xD0, 0xD7] {
            let mut bytes = vec![0xFF, 0xD8, 0xFF, code];
            bytes.extend_from_slice(&good[2..]);
            assert_eq!(run(&bytes), Err(ImageError::Unreadable), "{code:#x}");
        }
        // Lossless, differential and arithmetic frames, and 12-bit samples.
        for code in [0xC3, 0xC5, 0xC7, 0xC9, 0xCB, 0xCD, 0xCF] {
            let mut bytes = good.clone();
            bytes[3] = code;
            assert_eq!(run(&bytes), Err(ImageError::Unreadable), "{code:#x}");
        }
        let mut twelve = good.clone();
        twelve[6] = 12;
        assert_eq!(run(&twelve), Err(ImageError::Unreadable));
        // Two frame headers.
        let mut twice = vec![0xFF, 0xD8];
        twice.extend_from_slice(&frame);
        twice.extend_from_slice(&good[2..]);
        assert_eq!(run(&twice), Err(ImageError::Unreadable));
        // A frame header with a height of 0 (to be set by DNL).
        let mut later = vec![0xFF, 0xD8];
        later.extend(segment(0xC0, &[8, 0, 0, 0, 64, 1, 1, 0x11, 0]));
        scan(&mut later);
        later.extend(segment(0xDC, &[0, 48]));
        later.extend_from_slice(&[0xFF, 0xD9]);
        assert_eq!(run(&later), Err(ImageError::Dimensions));
        // No scan before the end.
        let mut empty = vec![0xFF, 0xD8];
        empty.extend_from_slice(&frame);
        empty.extend_from_slice(&[0xFF, 0xD9]);
        assert_eq!(run(&empty), Err(ImageError::Unreadable));
    }

    /// Mutated and arbitrary inputs never panic, and whatever passes comes
    /// out in a form that passes again unchanged. The seeds carry EXIF, so
    /// the mutations reach its parser too.
    #[test]
    fn mutated_images_never_panic_and_stripping_is_stable() {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let jpeg_exif = {
            let mut exif = b"Exif\0\0".to_vec();
            exif.extend(camera_tiff(Some(6), false));
            jpeg_with(&jpeg(48, 32), &[segment(0xE1, &exif)])
        };
        let png_exif = png_with(
            &png(40, 40),
            &[chunk(*b"eXIf", &camera_tiff(Some(5), true))],
        );
        let profile = personal_profile(4);
        let jpeg_icc = jpeg_with(&jpeg(48, 32), &icc_segments(&profile, 2));
        let png_icc = png_with(&png(40, 40), &[chunk(*b"iCCP", &iccp(b"camera", &profile))]);
        let seeds = [
            png(40, 40),
            jpeg(48, 32),
            gif_with(40, 40, 3, (20, 20)),
            apng(2),
            jpeg_exif,
            png_exif,
            jpeg_icc,
            png_icc,
        ];
        let mut passed = 0;
        for seed in &seeds {
            for _ in 0..400 {
                let mut bytes = seed.clone();
                for _ in 0..=(next() % 4) {
                    let len = u64::try_from(bytes.len()).unwrap();
                    let at = usize::try_from(next() % len.max(1)).unwrap();
                    match next() % 4 {
                        0 => bytes[at] = u8::try_from(next() % 256).unwrap(),
                        1 => bytes.truncate(at.max(3)),
                        2 => bytes.insert(at, u8::try_from(next() % 256).unwrap()),
                        _ => {
                            bytes.remove(at.min(bytes.len() - 1));
                        }
                    }
                    if bytes.is_empty() {
                        break;
                    }
                }
                if let Ok(prepared) = prepare(&bytes, 50) {
                    passed += 1;
                    assert_eq!(prepare(&prepared.bytes, 50).unwrap(), prepared);
                }
            }
        }
        // Mutations inside the EXIF block alone, which stays well framed.
        let exif_at = seeds[4].windows(4).position(|w| w == b"Exif").unwrap() + 6;
        for _ in 0..2000 {
            let mut bytes = seeds[4].clone();
            for _ in 0..=(next() % 3) {
                let at = exif_at + usize::try_from(next() % 120).unwrap();
                bytes[at] = u8::try_from(next() % 256).unwrap();
            }
            let prepared = prepare(&bytes, 50).unwrap();
            assert_eq!(prepare(&prepared.bytes, 50).unwrap(), prepared);
        }
        for prefix in [&b"\x89PNG\r\n\x1a\n"[..], &[0xFF, 0xD8, 0xFF], b"GIF89a"] {
            for _ in 0..300 {
                let mut bytes = prefix.to_vec();
                let len = next() % 200;
                bytes.extend((0..len).map(|_| u8::try_from(next() % 256).unwrap()));
                let _ = prepare(&bytes, 50);
            }
        }
        for _ in 0..3000 {
            let len = next() % 120;
            let tiff: Vec<u8> = [b"MM\0*", b"II*\0"][usize::from(next() % 2 == 0)]
                .iter()
                .copied()
                .chain((0..len).map(|_| u8::try_from(next() % 256).unwrap()))
                .collect();
            let _ = super::tiff_orientation(&tiff);
        }
        // Some single-byte changes (inside pixel data) still pass.
        assert!(passed > 0);
    }

    #[test]
    fn truncated_images_are_unreadable() {
        let mut bytes = png(64, 64);
        bytes.truncate(bytes.len() - 12);
        assert_eq!(run(&bytes), Err(ImageError::Unreadable));
        assert_eq!(run(&png(64, 64)[..20]), Err(ImageError::Unreadable));
    }

    /// The attachment store measures every form the check accepts, as
    /// shown, so none passes here only to be refused when stored.
    #[test]
    fn accepted_forms_are_ones_the_store_measures() {
        let measure = |bytes: &[u8]| crate::storage::decode_image_size(std::io::Cursor::new(bytes));
        let plain = jpeg(64, 48);
        let frame = plain
            .windows(2)
            .position(|pair| pair == [0xFF, 0xC0])
            .unwrap();
        let mut forms = Vec::new();
        for code in [0xC0, 0xC1, 0xC2] {
            let mut bytes = plain.clone();
            bytes[frame + 1] = code;
            forms.push((format!("frame {code:#x}"), bytes));
        }
        let mut apps = plain[..2].to_vec();
        for code in 0xE1..=0xEF {
            apps.extend(segment(code, b"anything"));
        }
        apps.extend(segment(0xFE, b"a comment"));
        apps.push(0xFF);
        apps.extend_from_slice(&plain[2..]);
        forms.push(("application segments and fill".into(), apps));
        let mut dnl = plain[..plain.len() - 2].to_vec();
        dnl.extend(segment(0xDC, &[0, 48]));
        dnl.extend_from_slice(&[0xFF, 0xD9]);
        forms.push(("DNL after the scan".into(), dnl));
        let square = png(64, 64);
        let mut chunks = png_head(64, 64);
        for kind in [*b"tEXt", *b"iTXt", *b"prVt", *b"zzZz"] {
            chunks.extend(chunk(kind, b"a\0b"));
        }
        chunks.extend_from_slice(&square[33..]);
        forms.push(("PNG ancillary chunks".into(), chunks));
        let gif = gif_with(40, 40, 1, (40, 40));
        let mut extensions = gif[..19].to_vec();
        extensions.extend_from_slice(&[
            0x21, 0x01, 12, 0, 0, 0, 0, 8, 0, 8, 0, 8, 8, 0, 1, 1, b'h', 0,
        ]);
        extensions.extend_from_slice(&[0x21, 0xFE, 1, b'c', 0]);
        extensions.extend_from_slice(&[0x21, 0xFF, 11]);
        extensions.extend_from_slice(b"XMP DataXMP");
        extensions.extend_from_slice(&[1, b'x', 0]);
        extensions.extend_from_slice(&gif[19..]);
        forms.push(("GIF extensions".into(), extensions));
        for (name, bytes) in &forms {
            let prepared = prepare(bytes, 50).unwrap_or_else(|error| panic!("{name}: {error:?}"));
            let checked = prepared.checked;
            assert_eq!(
                measure(&prepared.bytes),
                Some((checked.width, checked.height)),
                "{name}"
            );
        }
        // Images turned a quarter turn are checked and measured as shown.
        for (bytes, shown) in [
            (
                png_with(
                    &png(64, 40),
                    &[chunk(*b"eXIf", &camera_tiff(Some(6), false))],
                ),
                (40, 64),
            ),
            (
                {
                    let mut exif = b"Exif\0\0".to_vec();
                    exif.extend(camera_tiff(Some(7), true));
                    jpeg_with(&plain, &[segment(0xE1, &exif)])
                },
                (48, 64),
            ),
        ] {
            let prepared = prepare(&bytes, 50).unwrap();
            assert_eq!((prepared.checked.width, prepared.checked.height), shown);
            assert_eq!(measure(&prepared.bytes), Some(shown));
        }
    }
}
