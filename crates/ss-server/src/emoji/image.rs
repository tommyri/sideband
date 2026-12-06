//! The emoji image check: PNG, JPEG or GIF, at most [`MAX_SIDE`] pixels on
//! each side and at least [`MIN_LONGER_SIDE`] on the longer one, and a GIF
//! with at most the frame limit.
//!
//! Nothing is decoded. The pixel size comes from the header (`IHDR`, the
//! GIF logical screen, the JPEG frame header), so an image that declares a
//! huge bitmap is refused before any of it is inflated. GIF frames are
//! counted by walking the frame headers with LZW decoding skipped and a
//! fixed memory limit, and the walk stops at the first frame past the limit.
//! A PNG is walked chunk by chunk, by length, without inflating `IDAT`; an
//! `acTL`, `fcTL` or `fdAT` chunk marks an animated PNG, which is refused,
//! since it would otherwise pass as a still image and skip the frame limit.

use std::io::{BufRead, Read, Seek, SeekFrom};

use super::{MAX_SIDE, MIN_LONGER_SIDE};

/// Memory the GIF and PNG header readers may use. Far above what a
/// 128-pixel image needs; the readers never allocate a frame buffer.
const READER_MEMORY: u64 = 1024 * 1024;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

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
    /// A header or chunk could not be read.
    #[error("image could not be read")]
    Unreadable,
}

/// Checks the image in `source` with `max_frames` as the GIF frame limit.
pub fn check<R: BufRead + Seek>(mut source: R, max_frames: u32) -> Result<Checked, ImageError> {
    let mut head = [0_u8; 12];
    let read = read_up_to(&mut source, &mut head)?;
    let head = head.get(..read).unwrap_or_default();
    source
        .seek(SeekFrom::Start(0))
        .map_err(|_| ImageError::Unreadable)?;
    let format = sniff(head).ok_or(ImageError::Format)?;
    let (width, height, frames) = match format {
        Format::Png => png(source)?,
        Format::Jpeg => jpeg(source)?,
        Format::Gif => gif(source, max_frames)?,
    };
    Ok(Checked {
        format,
        width,
        height,
        frames,
    })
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

fn read_up_to(source: &mut impl Read, buf: &mut [u8]) -> Result<usize, ImageError> {
    let mut filled = 0;
    while filled < buf.len() {
        let rest = buf.get_mut(filled..).unwrap_or_default();
        match source.read(rest) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(ImageError::Unreadable),
        }
    }
    Ok(filled)
}

fn dimensions(width: u32, height: u32) -> Result<(), ImageError> {
    let fits = (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height);
    if fits && width.max(height) >= MIN_LONGER_SIDE {
        Ok(())
    } else {
        Err(ImageError::Dimensions)
    }
}

fn png<R: BufRead + Seek>(mut source: R) -> Result<(u32, u32, u32), ImageError> {
    let (width, height) = {
        let limits = png::Limits {
            bytes: usize::try_from(READER_MEMORY).unwrap_or(usize::MAX),
        };
        let mut decoder = png::Decoder::new_with_limits(&mut source, limits);
        let info = decoder
            .read_header_info()
            .map_err(|_| ImageError::Unreadable)?;
        (info.width, info.height)
    };
    dimensions(width, height)?;
    png_chunks(&mut source)?;
    Ok((width, height, 1))
}

/// Walks every chunk header to `IEND`, skipping the data by its length.
fn png_chunks<R: Read + Seek>(source: &mut R) -> Result<(), ImageError> {
    let end = source
        .seek(SeekFrom::End(0))
        .map_err(|_| ImageError::Unreadable)?;
    let mut at = u64::try_from(PNG_SIGNATURE.len()).unwrap_or(8);
    loop {
        source
            .seek(SeekFrom::Start(at))
            .map_err(|_| ImageError::Unreadable)?;
        let mut header = [0_u8; 8];
        if read_up_to(source, &mut header)? != header.len() {
            // Ended without IEND.
            return Err(ImageError::Unreadable);
        }
        let [l0, l1, l2, l3, t0, t1, t2, t3] = header;
        let length = u64::from(u32::from_be_bytes([l0, l1, l2, l3]));
        match &[t0, t1, t2, t3] {
            b"acTL" | b"fcTL" | b"fdAT" => return Err(ImageError::AnimatedPng),
            b"IEND" => return Ok(()),
            _ => {}
        }
        // Header, data and CRC.
        at = at
            .checked_add(12)
            .and_then(|next| next.checked_add(length))
            .filter(|next| *next <= end)
            .ok_or(ImageError::Unreadable)?;
    }
}

fn jpeg<R: BufRead + Seek>(source: R) -> Result<(u32, u32, u32), ImageError> {
    let (width, height) =
        crate::storage::decode_image_size(source).ok_or(ImageError::Unreadable)?;
    dimensions(width, height)?;
    Ok((width, height, 1))
}

fn gif<R: Read>(source: R, max_frames: u32) -> Result<(u32, u32, u32), ImageError> {
    let mut options = gif::DecodeOptions::new();
    if let Some(limit) = std::num::NonZeroU64::new(READER_MEMORY) {
        options.set_memory_limit(gif::MemoryLimit::Bytes(limit));
    }
    options.skip_frame_decoding(true);
    // Every frame must lie inside the logical screen checked below.
    options.check_frame_consistency(true);
    let mut decoder = options
        .read_info(source)
        .map_err(|_| ImageError::Unreadable)?;
    let width = u32::from(decoder.width());
    let height = u32::from(decoder.height());
    dimensions(width, height)?;
    let mut frames = 0_u32;
    while decoder
        .next_frame_info()
        .map_err(|_| ImageError::Unreadable)?
        .is_some()
    {
        frames = frames.saturating_add(1);
        if frames > max_frames {
            return Err(ImageError::Frames);
        }
    }
    if frames == 0 {
        return Err(ImageError::Unreadable);
    }
    Ok((width, height, frames))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{Checked, Format, ImageError, check};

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
        check(Cursor::new(bytes), 50)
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

    #[test]
    fn truncated_images_are_unreadable() {
        let mut bytes = png(64, 64);
        bytes.truncate(bytes.len() - 12);
        assert_eq!(run(&bytes), Err(ImageError::Unreadable));
        assert_eq!(run(&png(64, 64)[..20]), Err(ImageError::Unreadable));
    }
}
