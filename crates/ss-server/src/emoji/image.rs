//! The emoji image check: PNG, JPEG or GIF, at most [`MAX_SIDE`] pixels on
//! each side and at least [`MIN_LONGER_SIDE`] on the longer one, a GIF with
//! at most the frame limit, and the image's metadata removed.
//!
//! Nothing is decoded and nothing is re-encoded. The whole file is walked in
//! memory by its container structure (PNG chunks, JPEG marker segments, GIF
//! blocks), each step a bounds-checked slice, so the time is proportional
//! to the file and no part of it is inflated. The pixel size comes from the
//! header (`IHDR`, the JPEG frame header, the GIF logical screen), so an
//! image that declares a huge bitmap is refused before anything else. At
//! most [`MAX_PARTS`] chunks, segments or extension blocks are walked (plus
//! two per allowed GIF frame).
//!
//! A file must end exactly at its end marker (`IEND`, `EOI`, the GIF
//! trailer): one cut short or with bytes after it is refused. A PNG needs
//! image data, and an `acTL`, `fcTL` or `fdAT` chunk marks an animated PNG,
//! which is refused.
//!
//! [`prepare`] returns the file with its metadata removed, byte for byte the
//! rest:
//!
//! - PNG keeps `IHDR`, `PLTE`, `IDAT`, `IEND` and the chunks that change how
//!   it renders: `tRNS`, `gAMA`, `cHRM`, `sRGB`, `iCCP`, `sBIT`, `cICP`,
//!   `mDCv` and `cLLi`. Every other ancillary chunk goes (`tEXt`, `zTXt`,
//!   `iTXt`, `eXIf`, `tIME`, `pHYs`, private chunks); an unknown critical
//!   chunk is refused, as a decoder would.
//! - JPEG keeps the frame, table, restart and scan segments, an `APP0` JFIF
//!   header (its thumbnail cut), `APP2` ICC profile segments and the `APP14`
//!   Adobe segment. Every other `APPn` segment (EXIF and XMP in `APP1`, IPTC
//!   in `APP13`) and every comment goes. EXIF orientation goes with EXIF, so
//!   a photo taken sideways shows sideways; at 128 pixels that is accepted.
//!   `DNL`, the hierarchical markers (`DHP`, `EXP`), `SOI` or `TEM` past the
//!   start, a restart marker outside a scan and reserved markers are
//!   refused. Arithmetic-coded frames and their `DAC` tables are kept.
//! - GIF keeps the screen, colour tables, frames, graphic control
//!   extensions and the `NETSCAPE2.0` looping extension. Comment extensions,
//!   other application extensions (XMP, for one) and unknown extensions go.
//!   A plain text extension is refused ([`ImageError::Metadata`]): removing
//!   it would hand its graphic control extension to the next frame.

use super::{MAX_SIDE, MIN_LONGER_SIDE};

/// Memory the PNG header reader may use. It reads only `IHDR`.
const READER_MEMORY: usize = 1024 * 1024;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
/// Most chunks, segments or blocks walked in one image, besides two per
/// allowed GIF frame. A real emoji has a few dozen.
pub const MAX_PARTS: usize = 4096;

/// PNG chunks kept: the critical ones and those that change rendering.
const PNG_KEPT: [&[u8; 4]; 13] = [
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT",
    b"cICP", b"mDCv", b"cLLi",
];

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
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Frames: 1 for PNG and JPEG.
    pub frames: u32,
}

impl Checked {
    /// A GIF with more than one frame.
    #[must_use]
    pub fn animated(&self) -> bool {
        self.frames > 1
    }
}

/// An image that passed the check, with its metadata removed.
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
    /// Metadata that cannot be removed without changing the image: a GIF
    /// plain text extension.
    #[error("image has a GIF text block, which cannot be removed safely")]
    Metadata,
    /// Truncated, bytes after the end marker, no image data, too many
    /// parts, or a structure that could not be read.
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

fn dimensions(width: u32, height: u32) -> Result<(), ImageError> {
    let fits = (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height);
    if fits && width.max(height) >= MIN_LONGER_SIDE {
        Ok(())
    } else {
        Err(ImageError::Dimensions)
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

    /// The bytes from `start` to here.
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

fn png(data: &[u8]) -> Result<Prepared, ImageError> {
    let (width, height) = {
        let limits = png::Limits {
            bytes: READER_MEMORY,
        };
        let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(data), limits);
        let info = decoder
            .read_header_info()
            .map_err(|_| ImageError::Unreadable)?;
        (info.width, info.height)
    };
    dimensions(width, height)?;
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(PNG_SIGNATURE);
    let mut walk = Walk::new(data, PNG_SIGNATURE.len(), MAX_PARTS);
    let mut header = false;
    let mut image_data = false;
    loop {
        walk.part()?;
        let start = walk.at;
        let length = usize::try_from(u32::from_be_bytes(walk.array()?))
            .map_err(|_| ImageError::Unreadable)?;
        let kind: [u8; 4] = walk.array()?;
        // Data, then the CRC.
        walk.take(length)?;
        walk.take(4)?;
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
            _ => {}
        }
        let [first, ..] = kind;
        if PNG_KEPT.contains(&&kind) {
            out.extend_from_slice(walk.since(start));
        } else if first & 0x20 == 0 {
            // An unknown critical chunk: no decoder would show the image.
            return Err(ImageError::Unreadable);
        }
    }
    Ok(Prepared {
        checked: Checked {
            format: Format::Png,
            width,
            height,
            frames: 1,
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
        if code == 0xD9 {
            // EOI: it must end the file.
            if !scanned || !walk.at_end() {
                return Err(ImageError::Unreadable);
            }
            out.extend_from_slice(&[0xFF, 0xD9]);
            break;
        }
        let length_bytes: [u8; 2] = walk.array()?;
        let length = usize::from(u16::from_be_bytes(length_bytes));
        let body = walk.take(length.checked_sub(2).ok_or(ImageError::Unreadable)?)?;
        // The segment without any fill bytes before its marker.
        let segment = [&[0xFF, code][..], &length_bytes, body].concat();
        let segment = segment.as_slice();
        match code {
            // Start of frame (every coding but the table and reserved codes).
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                if size.is_some() {
                    return Err(ImageError::Unreadable);
                }
                let (height, width) = match body {
                    [_precision, h0, h1, w0, w1, ..] => (
                        u32::from(u16::from_be_bytes([*h0, *h1])),
                        u32::from(u16::from_be_bytes([*w0, *w1])),
                    ),
                    _ => return Err(ImageError::Unreadable),
                };
                dimensions(width, height)?;
                size = Some((width, height));
                out.extend_from_slice(segment);
            }
            // Huffman and arithmetic tables, quantization tables, restart
            // interval.
            0xC4 | 0xCC | 0xDB | 0xDD => out.extend_from_slice(segment),
            0xDA => {
                if size.is_none() {
                    return Err(ImageError::Unreadable);
                }
                out.extend_from_slice(segment);
                let data_start = walk.at;
                skip_entropy_data(&mut walk)?;
                out.extend_from_slice(walk.since(data_start));
                scanned = true;
            }
            0xE0 => {
                // JFIF: keep the header, drop any thumbnail.
                if let Some(header) = body.get(..12).filter(|_| body.starts_with(b"JFIF\0")) {
                    out.extend_from_slice(&[0xFF, 0xE0, 0, 16]);
                    out.extend_from_slice(header);
                    out.extend_from_slice(&[0, 0]);
                }
            }
            0xE2 if body.starts_with(b"ICC_PROFILE\0") => out.extend_from_slice(segment),
            0xEE if body.starts_with(b"Adobe") => out.extend_from_slice(segment),
            // Every other application segment and comments: metadata.
            0xE1..=0xEF | 0xFE => {}
            // SOI again, restart or TEM outside a scan, DNL, the
            // hierarchical and extension markers, reserved codes.
            _ => return Err(ImageError::Unreadable),
        }
    }
    let (width, height) = size.ok_or(ImageError::Unreadable)?;
    Ok(Prepared {
        checked: Checked {
            format: Format::Jpeg,
            width,
            height,
            frames: 1,
        },
        bytes: out,
    })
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
                out.extend_from_slice(walk.since(start));
            }
            0x21 => match walk.byte()? {
                // Graphic control: delay, disposal, transparency.
                0xF9 => {
                    sub_blocks(&mut walk)?;
                    out.extend_from_slice(walk.since(start));
                }
                0xFF => {
                    let length = usize::from(walk.byte()?);
                    let identifier = walk.take(length)?;
                    if length != 0 {
                        sub_blocks(&mut walk)?;
                    }
                    if identifier == b"NETSCAPE2.0" {
                        out.extend_from_slice(walk.since(start));
                    }
                }
                0x01 => return Err(ImageError::Metadata),
                // Comments and unknown extensions.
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
        },
        bytes: out,
    })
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

    use super::{Checked, Format, ImageError, prepare};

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

    /// One PNG chunk: length, type, data and a CRC (left zero: the check
    /// does not verify it).
    fn chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
        out.extend_from_slice(&kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0; 4]);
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

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    fn segment(code: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![0xFF, code];
        out.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
        out.extend_from_slice(body);
        out
    }

    /// The same pixels must come out of the stripped file.
    fn same_pixels(before: &[u8], after: &[u8]) {
        let before = image::load_from_memory(before).unwrap().to_rgba8();
        let after = image::load_from_memory(after).unwrap().to_rgba8();
        assert_eq!(before, after);
    }

    #[test]
    fn jpeg_metadata_is_removed_and_rendering_segments_are_kept() {
        let plain = jpeg(64, 48);
        let mut jfif = b"JFIF\0\x01\x02\x00\x00\x48\x00\x48".to_vec();
        // A 2 x 1 thumbnail.
        jfif.extend_from_slice(b"\x02\x01THUMBS");
        let mut bytes = vec![0xFF, 0xD8];
        bytes.extend(segment(0xE0, &jfif));
        bytes.extend(segment(0xE1, b"Exif\0\0GPS 59.9139N 10.7522E"));
        bytes.extend(segment(0xE1, b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta/>"));
        bytes.extend(segment(0xE2, b"ICC_PROFILE\0\x01\x01profile"));
        bytes.extend(segment(0xE2, b"FPXR\0flashpix"));
        bytes.extend(segment(0xED, b"Photoshop 3.0\0IPTC byline"));
        bytes.extend(segment(0xEE, b"Adobe\0\x64\0\0\0\0\x01"));
        bytes.extend(segment(0xFE, b"a comment"));
        // Skip the encoder's own SOI and APP0.
        assert_eq!(&plain[..4], &[0xFF, 0xD8, 0xFF, 0xE0]);
        let rest = 4 + usize::from(u16::from_be_bytes([plain[4], plain[5]]));
        bytes.extend_from_slice(&plain[rest..]);
        let prepared = prepare(&bytes, 50).unwrap();
        let out = &prepared.bytes;
        for gone in [
            &b"Exif"[..],
            b"xmpmeta",
            b"FPXR",
            b"IPTC",
            b"a comment",
            b"THUMBS",
        ] {
            assert!(!contains(out, gone), "{gone:?}");
        }
        assert!(contains(out, b"ICC_PROFILE\0"));
        assert!(contains(out, b"Adobe"));
        assert!(contains(out, b"JFIF\0\x01\x02\x00\x00\x48\x00\x48\x00\x00"));
        assert_eq!((prepared.checked.width, prepared.checked.height), (64, 48));
        // The JFIF header plus a dropped thumbnail, and everything removed.
        assert!(out.len() < bytes.len());
        same_pixels(&plain, out);
        // A plain encoder output passes through unchanged.
        assert_eq!(prepare(&plain, 50).unwrap().bytes, plain);
    }

    #[test]
    fn png_metadata_is_removed_and_colour_chunks_are_kept() {
        let plain = png(64, 64);
        let mut bytes = png_head(64, 64);
        for (kind, data) in [
            (b"gAMA", &[0, 0, 0xB1, 0x8F][..]),
            (b"sRGB", &[0][..]),
            (b"tEXt", &b"Author\0someone"[..]),
            (b"zTXt", &b"Comment\0\0x"[..]),
            (b"iTXt", &b"Place\0\0\0\0\0home"[..]),
            (b"eXIf", &b"MM\0*GPS"[..]),
            (b"tIME", &[7, 234, 12, 6, 12, 0, 0][..]),
            (b"pHYs", &[0, 0, 11, 19, 0, 0, 11, 19, 1][..]),
            (b"prVt", &b"private"[..]),
        ] {
            bytes.extend(chunk(*kind, data));
        }
        bytes.extend_from_slice(&plain[33..]);
        let prepared = prepare(&bytes, 50).unwrap();
        let out = &prepared.bytes;
        for gone in [
            &b"tEXt"[..],
            b"zTXt",
            b"iTXt",
            b"eXIf",
            b"tIME",
            b"pHYs",
            b"prVt",
            b"someone",
        ] {
            assert!(!contains(out, gone), "{gone:?}");
        }
        assert!(contains(out, b"gAMA") && contains(out, b"sRGB"));
        same_pixels(&plain, out);
        assert_eq!(prepare(&plain, 50).unwrap().bytes, plain);
        // An unknown critical chunk is refused, as a decoder would.
        let mut critical = png_head(64, 64);
        critical.extend(chunk(*b"XyZw", b"?"));
        critical.extend_from_slice(&plain[33..]);
        assert_eq!(run(&critical), Err(ImageError::Unreadable));
    }

    #[test]
    fn gif_metadata_is_removed_and_looping_is_kept() {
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
        // Insert a comment and an XMP application extension before the first
        // frame's graphic control extension.
        let first = plain
            .windows(2)
            .position(|pair| pair == [0x21, 0xF9])
            .unwrap();
        let mut bytes = plain[..first].to_vec();
        bytes.extend_from_slice(&[0x21, 0xFE, 9]);
        bytes.extend_from_slice(b"a comment");
        bytes.push(0);
        bytes.extend_from_slice(&[0x21, 0xFF, 11]);
        bytes.extend_from_slice(b"XMP DataXMP");
        bytes.extend_from_slice(&[5]);
        bytes.extend_from_slice(b"<xmp>");
        bytes.push(0);
        bytes.extend_from_slice(&plain[first..]);
        let prepared = prepare(&bytes, 50).unwrap();
        assert_eq!(prepared.checked.frames, 2);
        assert!(!contains(&prepared.bytes, b"a comment"));
        assert!(!contains(&prepared.bytes, b"XMP"));
        assert!(contains(&prepared.bytes, b"NETSCAPE2.0"));
        assert_eq!(prepared.bytes, plain);
        // A plain text extension cannot be removed without moving its
        // graphic control extension onto the next frame.
        let mut text = plain[..first].to_vec();
        text.extend_from_slice(&[
            0x21, 0x01, 12, 0, 0, 0, 0, 8, 0, 8, 0, 8, 8, 0, 1, 2, b'h', 0,
        ]);
        text.extend_from_slice(&plain[first..]);
        assert_eq!(run(&text), Err(ImageError::Metadata));
    }

    #[test]
    fn jpeg_scans_with_stuffing_restarts_fill_and_a_second_scan_pass_unchanged() {
        // A structural JPEG (never decoded): a frame, two scans whose data
        // holds a stuffed 0xFF 0x00, a restart marker and a fill byte before
        // the next marker.
        let mut bytes = vec![0xFF, 0xD8];
        bytes.extend(segment(0xC2, &[8, 0, 48, 0, 64, 1, 1, 0x11, 0]));
        bytes.extend(segment(0xDD, &[0, 4]));
        bytes.extend(segment(0xDA, &[1, 1, 0, 0, 0, 0]));
        bytes.extend_from_slice(&[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD3, 0x56, 0xFF]);
        bytes.extend(segment(0xDA, &[1, 1, 0, 1, 63, 0]));
        bytes.extend_from_slice(&[0x78, 0xFF, 0xD0, 0x9A]);
        bytes.extend_from_slice(&[0xFF, 0xD9]);
        let prepared = prepare(&bytes, 50).unwrap();
        assert_eq!((prepared.checked.width, prepared.checked.height), (64, 48));
        assert_eq!(prepared.bytes, bytes);
        // A scan before the frame is not.
        let mut early = vec![0xFF, 0xD8];
        early.extend(segment(0xDA, &[1, 1, 0, 0, 0, 0]));
        early.extend_from_slice(&[0x12, 0xFF, 0xD9]);
        assert_eq!(run(&early), Err(ImageError::Unreadable));
    }

    /// Mutated and arbitrary inputs never panic, and whatever passes comes
    /// out in a form that passes again unchanged.
    #[test]
    fn mutated_images_never_panic_and_stripping_is_stable() {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let seeds = [
            png(40, 40),
            jpeg(48, 32),
            gif_with(40, 40, 3, (20, 20)),
            apng(2),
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
                    let again = prepare(&prepared.bytes, 50).unwrap();
                    assert_eq!(again.bytes, prepared.bytes);
                    assert_eq!(again.checked, prepared.checked);
                }
            }
        }
        for prefix in [&b"\x89PNG\r\n\x1a\n"[..], &[0xFF, 0xD8, 0xFF], b"GIF89a"] {
            for _ in 0..300 {
                let mut bytes = prefix.to_vec();
                let len = next() % 200;
                bytes.extend((0..len).map(|_| u8::try_from(next() % 256).unwrap()));
                let _ = prepare(&bytes, 50);
            }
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
}
