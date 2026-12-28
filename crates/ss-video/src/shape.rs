//! Keep the shape of a shared window or screen.

use crate::Error;
use moq_video::{Frame, I420, Size, Surface};

/// Hardware encoders refuse very narrow pictures. The strictest take no less
/// than this on either side.
const SMALLEST: u32 = 256;

/// The largest even size within `bounds` with the shape of `source`.
pub(crate) fn fitted(source: Size, bounds: Size) -> Size {
    let even = |full: u32, of: u32, by: u32| {
        let (full, of, by) = (u64::from(full), u64::from(of), u64::from(by));
        let half = (full * of + by) / (2 * by);
        u32::try_from(half * 2).unwrap_or(u32::MAX).max(2)
    };
    let across = u64::from(source.width) * u64::from(bounds.height);
    let down = u64::from(source.height) * u64::from(bounds.width);
    if across == 0 || down == 0 {
        bounds
    } else if across >= down {
        let height = even(bounds.width, source.height, source.width);
        Size::new(bounds.width, height.min(bounds.height))
    } else {
        let width = even(bounds.height, source.width, source.height);
        Size::new(width.min(bounds.width), bounds.height)
    }
}

/// The size to encode `source` at: its own shape, with black added to a side
/// that would be too narrow to encode.
pub(crate) fn encoded(source: Size, bounds: Size) -> Size {
    let size = fitted(source, bounds);
    Size::new(size.width.max(SMALLEST), size.height.max(SMALLEST))
}

/// Scale a captured picture to [`encoded`] without stretching it.
pub(crate) fn scaled(frame: &Frame, bounds: Size) -> Result<Frame, Error> {
    let size = fitted(frame.size(), bounds);
    let picture = frame.resize(size, &moq_video::resize::Config::default())?;
    let canvas = encoded(frame.size(), bounds);
    if canvas == size {
        return Ok(picture);
    }
    // Rare, so it doesn't matter that this leaves the graphics card.
    let mut pixels = centered(&*picture.surface.to_i420()?, canvas)?;
    if let Some(color) = picture.surface.color() {
        pixels = pixels.with_color(color);
    }
    Ok(Frame::new(picture.timestamp, Surface::I420(pixels)))
}

/// Copy a picture onto the middle of a larger black one.
fn centered(picture: &I420, canvas: Size) -> Result<I420, Error> {
    let mut data = Vec::with_capacity(I420::len(canvas)?);
    for (plane, scale, black) in [
        (picture.y(), 1, 16),
        (picture.u(), 2, 128),
        (picture.v(), 2, 128),
    ] {
        let part = |full: u32| (full / scale) as usize;
        let (width, across) = (part(picture.width()), part(canvas.width));
        let (height, down) = (part(picture.height()), part(canvas.height));
        let (left, top) = ((across - width) / 2, (down - height) / 2);
        let start = data.len();
        data.resize(start + across * down, black);
        for (row, line) in plane.chunks_exact(width).enumerate() {
            let at = start + (top + row) * across + left;
            data[at..at + width].copy_from_slice(line);
        }
    }
    Ok(I420::new(canvas, data)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EncodedFrame, EncoderConfig, Encoders, Preset, decode::VideoDecoder};
    use moq_video::Color;

    #[test]
    fn a_shape_fits_its_bounds_and_stays_even() {
        let fit = |width, height| {
            let size = fitted(Size::new(width, height), Size::new(1920, 1080));
            (size.width, size.height)
        };
        assert_eq!(fit(1280, 720), (1920, 1080));
        assert_eq!(fit(3840, 2160), (1920, 1080));
        assert_eq!(fit(1366, 768), (1920, 1080));
        assert_eq!(fit(1920, 1008), (1920, 1008));
        assert_eq!(fit(784, 560), (1512, 1080));
        assert_eq!(fit(3440, 1440), (1920, 804));
        assert_eq!(fit(1080, 1920), (608, 1080));
        assert_eq!(fit(0, 700), (1920, 1080));
        assert_eq!(fit(9000, 2), (1920, 2));
        let narrow = encoded(Size::new(200, 1000), Size::new(640, 360));
        assert_eq!((narrow.width, narrow.height), (256, 360));
    }

    /// A white square on gray, so a stretched picture is easy to measure.
    fn square(n: u64, size: Size) -> Frame {
        let (width, height) = (size.width as usize, size.height as usize);
        let edge = width.min(height) / 2;
        let (left, top) = ((width - edge) / 2, (height - edge) / 2);
        let mut data = vec![0x80; I420::len(size).unwrap()];
        for (at, luma) in data[..width * height].iter_mut().enumerate() {
            let (x, y) = (at % width, at / width);
            let inside = (left..left + edge).contains(&x) && (top..top + edge).contains(&y);
            *luma = if inside { 235 } else { 90 };
        }
        Frame::new(
            moq_net::Timestamp::from_millis(n * 33).unwrap(),
            Surface::I420(I420::new(size, data).unwrap().with_color(Color::BT709)),
        )
    }

    /// Width and height of the white square in a decoded picture.
    fn measured(picture: &Frame) -> (usize, usize) {
        let pixels = picture.surface.to_i420().unwrap();
        let width = pixels.width() as usize;
        let white = |at: &usize| pixels.y()[*at] > 180;
        let middle = pixels.height() as usize / 2;
        (
            (0..width).map(|x| middle * width + x).filter(white).count(),
            (0..pixels.height() as usize)
                .map(|y| y * width + width / 2)
                .filter(white)
                .count(),
        )
    }

    fn assert_square(picture: &Frame, source: Size) {
        let (width, height) = measured(picture);
        assert!(
            width > 20 && width.abs_diff(height) <= 4,
            "{source} became {} with a {width} x {height} square",
            picture.size(),
        );
    }

    /// Share windows of these shapes one after another, as one share. The same
    /// decoder must follow every change, like a viewer that keeps watching.
    async fn share(encoders: &mut Encoders, software: bool, sizes: &[(u32, u32)]) {
        let lanes = encoders.renditions().to_vec();
        let mut decoders: Vec<_> = lanes
            .into_iter()
            .map(|lane| {
                VideoDecoder::open(&lane.codec.name, lane.codec.description, software).unwrap()
            })
            .collect();
        let mut n = 0;
        for &(width, height) in sizes {
            let size = Size::new(width, height);
            let mut shown: Vec<_> = decoders.iter().map(|_| None).collect();
            for _ in 0..20 {
                let frames: Vec<EncodedFrame> = encoders.encode(square(n, size)).await.unwrap();
                n += 1;
                for frame in frames {
                    let lane = usize::from(frame.rendition);
                    let pictures = decoders[lane]
                        .decode(&frame.payload, frame.timestamp, frame.keyframe)
                        .unwrap();
                    if let Some(picture) = pictures.into_iter().next_back() {
                        shown[lane] = Some(picture);
                    }
                }
            }
            for picture in shown {
                assert_square(&picture.expect("a picture on every lane"), size);
            }
        }
    }

    const WINDOWS: [(u32, u32); 7] = [
        (1280, 720),
        (784, 560),
        (484, 660),
        (1784, 660),
        (1920, 1008),
        (200, 1000),
        (1600, 120),
    ];

    #[cfg(feature = "software")]
    #[tokio::test]
    async fn a_window_keeps_its_shape_while_it_is_resized() {
        let mut config = EncoderConfig::new(Preset::Hd30);
        config.low = crate::LowRendition::Off;
        let mut encoders = Encoders::open(&config).await.unwrap();
        share(&mut encoders, true, &WINDOWS).await;
    }

    #[tokio::test]
    #[ignore = "requires two hardware encoder sessions"]
    async fn both_hardware_lanes_keep_the_shape_of_a_resized_window() {
        let mut config = EncoderConfig::new(Preset::FullHd60);
        config.hardware_only = true;
        let mut encoders = Encoders::open(&config).await.unwrap();
        assert_eq!(encoders.renditions().len(), 2);
        encoders.set_low_wanted(true);
        share(&mut encoders, false, &WINDOWS).await;
    }
}
