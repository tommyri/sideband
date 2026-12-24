//! The size of an image, read without decoding its pixels.
//!
//! A header also holds a colour profile and metadata. Every reader of an
//! uploaded or downloaded image's size goes through [`ImageHeader`], which
//! keeps all of it within [`MAX_HEADER`].

use std::io::{BufRead, Cursor, Read, Seek};

use image::{ImageDecoder, ImageFormat, ImageReader, metadata::Orientation};

/// Memory one header may take, its colour profile and metadata included.
/// Photos carry a few kilobytes; printer profiles with large tables reach
/// some hundreds.
const MAX_HEADER: u32 = 4 * 1024 * 1024;

/// What the start of an image file says about it.
pub(crate) struct ImageHeader {
    /// Stored width in pixels. Never zero.
    pub(crate) width: u32,
    /// Stored height in pixels. Never zero.
    pub(crate) height: u32,
    orientation: Orientation,
}

impl ImageHeader {
    /// Reads the header of an image in whichever format its first bytes name.
    /// `None` when it is not an image, is damaged, or needs more than
    /// [`MAX_HEADER`] to find the size.
    pub(crate) fn read(mut source: impl BufRead + Seek) -> Option<Self> {
        let start = source.stream_position().ok()?;
        let mut magic = Vec::with_capacity(16);
        source.by_ref().take(16).read_to_end(&mut magic).ok()?;
        source.seek(std::io::SeekFrom::Start(start)).ok()?;
        Self::read_as(source, image::guess_format(&magic).ok()?)
    }

    /// Like [`Self::read`], for an image that must be in `format`.
    pub(crate) fn read_as(source: impl BufRead + Seek, format: ImageFormat) -> Option<Self> {
        let ((width, height), orientation) = match format {
            // `image` offers no limit for WebP metadata.
            ImageFormat::WebP => webp(source)?,
            // This decoder copies its whole input, and the header is first.
            ImageFormat::Jpeg => {
                let mut head = Vec::new();
                source
                    .take(u64::from(MAX_HEADER))
                    .read_to_end(&mut head)
                    .ok()?;
                limited(Cursor::new(head), format)?
            }
            _ => limited(source, format)?,
        };
        (width != 0 && height != 0).then_some(Self {
            width,
            height,
            orientation,
        })
    }

    /// Width and height as shown, after the rotation the metadata asks for.
    pub(crate) fn displayed(&self) -> (u32, u32) {
        use Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH};
        if matches!(
            self.orientation,
            Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH
        ) {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }
}

/// A decoder whose colour profile and metadata stay within [`MAX_HEADER`]. A
/// PNG profile past it is left out. To decode the pixels, set limits for them
/// on the result.
pub(crate) fn decoder<'a>(
    source: impl BufRead + Seek + 'a,
    format: ImageFormat,
) -> Option<impl ImageDecoder + 'a> {
    let mut reader = ImageReader::with_format(source, format);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(u64::from(MAX_HEADER));
    reader.limits(limits);
    reader.into_decoder().ok()
}

fn limited(source: impl BufRead + Seek, format: ImageFormat) -> Option<((u32, u32), Orientation)> {
    let mut decoder = decoder(source, format)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    Some((decoder.dimensions(), orientation))
}

fn webp(source: impl BufRead + Seek) -> Option<((u32, u32), Orientation)> {
    let mut decoder = image_webp::WebPDecoder::new(source).ok()?;
    decoder.set_memory_limit(usize::try_from(MAX_HEADER).unwrap_or(usize::MAX));
    let orientation = decoder
        .exif_metadata()
        .ok()
        .flatten()
        .and_then(|exif| Orientation::from_exif_chunk(&exif))
        .unwrap_or(Orientation::NoTransforms);
    Some((decoder.dimensions(), orientation))
}

/// Images for tests of code that reads image headers.
#[cfg(test)]
pub(crate) mod fixtures {
    use std::borrow::Cow;

    /// A `width` × `height` grey PNG with `profile` as its colour profile.
    pub(crate) fn png(width: u32, height: u32, profile: Vec<u8>) -> Vec<u8> {
        let mut info = png::Info::with_size(width, height);
        info.color_type = png::ColorType::Rgb;
        info.bit_depth = png::BitDepth::Eight;
        info.icc_profile = Some(Cow::Owned(profile));
        let mut out = Vec::new();
        let mut writer = png::Encoder::with_info(&mut out, info)
            .unwrap()
            .write_header()
            .unwrap();
        let pixels = vec![0x80; width as usize * height as usize * 3];
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        out
    }

    /// The colour profile phones and Macs put in their screenshots and photos.
    pub(crate) fn display_p3() -> Vec<u8> {
        moxcms::ColorProfile::new_display_p3().encode().unwrap()
    }

    /// A 2 × 1 WebP whose `EXIF` block says it is `declared` bytes long. The
    /// file ends right after saying so.
    pub(crate) fn webp_declaring_exif(declared: u32) -> Vec<u8> {
        let mut plain = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut plain)
            .encode(&[1, 2, 3, 4, 5, 6], 2, 1, image::ExtendedColorType::Rgb8)
            .unwrap();
        let mut body = b"WEBPVP8X".to_vec();
        body.extend_from_slice(&10_u32.to_le_bytes());
        body.extend_from_slice(&[0x08, 0, 0, 0, 1, 0, 0, 0, 0, 0]);
        body.extend_from_slice(&plain[12..]);
        body.extend_from_slice(b"EXIF");
        body.extend_from_slice(&declared.to_le_bytes());
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        out.extend(body);
        out
    }
}
