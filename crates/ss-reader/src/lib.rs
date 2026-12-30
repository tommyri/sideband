//! Reads the text in a picture (#246), on this computer and the same on every
//! system. Two small models do it: one finds where there is text, and one reads
//! each piece. models/README.md says where they come from.
//!
//! It is made for screenshots, which are straight. Text at an angle isn't read.
#![forbid(unsafe_code)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "sizes of a picture, which are limited before they are used"
)]

use std::io::Cursor;

use image::{ImageReader, Limits, RgbImage, imageops};
use rten::Model;
use rten_tensor::{NdTensor, prelude::*};

static FIND: &[u8] = include_bytes!("../models/find.onnx");
static READ: &[u8] = include_bytes!("../models/read.onnx");
/// What the second model knows, in its own order. Nothing comes before them.
static LETTERS: &str = include_str!("../models/letters.txt");

/// The largest file that is read.
pub const MAX_BYTES: usize = 20 * 1024 * 1024;
/// The most pixels on a side. A long screenshot of a phone is within it.
const MAX_SIDE: u32 = 16_000;
const MAX_PIXELS: u64 = 50_000_000;
/// The most pixels that are searched for text, and so the longest it takes.
const SEARCHED: f32 = 3_000_000.;
/// The most pieces of text that are read in one picture.
const MAX_LINES: usize = 400;
/// The models want the size in steps of this.
const STEP: f32 = 32.;
/// How high the second model wants a piece of text, and how wide it may be.
const TALL: u32 = 48;
const WIDEST: u32 = 2400;

/// A piece of text. The numbers are shares of the picture, from its top left corner.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub wide: f32,
    pub tall: f32,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the picture is too large")]
    TooLarge,
    #[error("not a PNG, JPEG, WebP or GIF picture")]
    NotAPicture,
    #[error("the reader failed: {0}")]
    Failed(String),
}

/// The text in a picture, from the top. It takes about a second.
pub fn read(picture: &[u8]) -> Result<Vec<Line>, Error> {
    let picture = open(picture)?;
    let failed = |error: &dyn std::fmt::Display| Error::Failed(error.to_string());
    // Loading takes a moment, so nothing stays in memory between two pictures.
    let find = Model::load_static_slice(FIND).map_err(|e| failed(&e))?;
    let (width, height) = picture.dimensions();
    let (w, h) = searched_size(width, height);
    let searched = imageops::resize(&picture, w, h, imageops::FilterType::Triangle);
    let input = tensor(&searched, [0.406, 0.456, 0.485], [0.225, 0.224, 0.229]);
    let map: NdTensor<f32, 4> = find
        .run_one(input.view().into(), None)
        .map_err(|e| failed(&e))?
        .try_into()
        .map_err(|e| failed(&e))?;
    drop(find);
    let mut spots = spots(&map.to_vec(), w as usize, h as usize);
    spots.sort_by(|a, b| a.y.total_cmp(&b.y));
    spots.truncate(MAX_LINES);

    let read = Model::load_static_slice(READ).map_err(|e| failed(&e))?;
    let letters: Vec<char> = LETTERS.chars().collect();
    let mut lines = Vec::new();
    for Line {
        x, y, wide, tall, ..
    } in spots
    {
        let piece = cut(&picture, x, y, wide, tall);
        let input = tensor(&piece, [0.5; 3], [0.5; 3]);
        let sure: NdTensor<f32, 3> = read
            .run_one(input.view().into(), None)
            .map_err(|e| failed(&e))?
            .try_into()
            .map_err(|e| failed(&e))?;
        let each = sure.size(2);
        if let Some(text) = spell(&sure.to_vec(), each, &letters) {
            lines.push(Line {
                text,
                x,
                y,
                wide,
                tall,
            });
        }
    }
    Ok(lines)
}

fn open(bytes: &[u8]) -> Result<RgbImage, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let reader = || {
        let mut reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|_| Error::NotAPicture)?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(MAX_PIXELS * 8);
        reader.limits(limits);
        Ok(reader)
    };
    let refused = |error| match error {
        image::ImageError::Limits(_) => Error::TooLarge,
        _ => Error::NotAPicture,
    };
    let (width, height) = reader()?.into_dimensions().map_err(refused)?;
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(Error::TooLarge);
    }
    // What can be seen through becomes black, as in a dark window.
    let mut picture = reader()?.decode().map_err(refused)?.into_rgba8();
    for pixel in picture.pixels_mut() {
        let [r, g, b, a] = pixel.0.map(u16::from);
        pixel.0 = [r * a / 255, g * a / 255, b * a / 255, 255].map(|part| part as u8);
    }
    Ok(image::DynamicImage::ImageRgba8(picture).into_rgb8())
}

/// Small text is easier to find when it is enlarged.
fn searched_size(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (width as f32, height as f32);
    let wanted = if width < 900 { 2. } else { 1. };
    let scale = f32::min(wanted, (SEARCHED / (w * h)).sqrt());
    let step = |side: f32| (((side * scale / STEP).round() * STEP) as u32).max(STEP as u32);
    (step(w), step(h))
}

/// The models want the colours one after another, and blue first.
fn tensor(picture: &RgbImage, mean: [f32; 3], spread: [f32; 3]) -> NdTensor<f32, 4> {
    let (w, h) = picture.dimensions();
    let data = (0..3)
        .flat_map(|c| {
            picture
                .pixels()
                .map(move |pixel| (f32::from(pixel.0[2 - c]) / 255. - mean[c]) / spread[c])
        })
        .collect::<Vec<_>>();
    NdTensor::from_data([1, 3, h as usize, w as usize], data)
}

/// Where there is text: areas in the first model's map that hang together.
fn spots(map: &[f32], w: usize, h: usize) -> Vec<Line> {
    const TEXT: f32 = 0.3;
    let mut seen = vec![false; map.len()];
    let mut found = Vec::new();
    let mut next = Vec::new();
    for start in 0..map.len() {
        if seen[start] || map[start] < TEXT {
            continue;
        }
        let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
        let (mut sum, mut count) = (0., 0_u32);
        seen[start] = true;
        next.push(start);
        while let Some(at) = next.pop() {
            let (x, y) = (at % w, at / w);
            (left, right) = (left.min(x), right.max(x));
            (top, bottom) = (top.min(y), bottom.max(y));
            sum += map[at];
            count += 1;
            for beside in [
                (x > 0).then(|| at - 1),
                (x + 1 < w).then_some(at + 1),
                (y > 0).then(|| at - w),
                (y + 1 < h).then_some(at + w),
            ]
            .into_iter()
            .flatten()
            {
                if !seen[beside] && map[beside] >= TEXT {
                    seen[beside] = true;
                    next.push(beside);
                }
            }
        }
        if count < 12 || sum / (count as f32) < 0.5 {
            continue;
        }
        // The model marks the middle of the text, so the box grows back.
        let (wide, tall) = ((right - left + 1) as f32, (bottom - top + 1) as f32);
        let grow = wide * tall * 1.7 / (2. * (wide + tall));
        let (w, h) = (w as f32, h as f32);
        let (x, y) = ((left as f32 - grow).max(0.), (top as f32 - grow).max(0.));
        let end = (
            (right as f32 + 1. + grow).min(w),
            (bottom as f32 + 1. + grow).min(h),
        );
        found.push(Line {
            text: String::new(),
            x: x / w,
            y: y / h,
            wide: (end.0 - x) / w,
            tall: (end.1 - y) / h,
        });
    }
    found
}

/// One piece of text, as high as the second model wants it.
fn cut(picture: &RgbImage, x: f32, y: f32, wide: f32, tall: f32) -> RgbImage {
    let (width, height) = picture.dimensions();
    let (w, h) = (width as f32, height as f32);
    let left = ((x * w) as u32).min(width - 1);
    let top = ((y * h) as u32).min(height - 1);
    let wide = ((wide * w).ceil() as u32).clamp(1, width - left);
    let tall = ((tall * h).ceil() as u32).clamp(1, height - top);
    let piece = imageops::crop_imm(picture, left, top, wide, tall).to_image();
    let to = (TALL as f32 * wide as f32 / tall as f32).round() as u32;
    let to = to.clamp(TALL, WIDEST);
    imageops::resize(&piece, to, TALL, imageops::FilterType::Triangle)
}

/// The second model says how sure it is of each letter, from left to right. The
/// first of them means that there is none. `None` when it is mostly guessing.
fn spell(sure: &[f32], each: usize, letters: &[char]) -> Option<String> {
    let mut text = String::new();
    let (mut last, mut sum, mut count) = (0, 0., 0_u32);
    for step in sure.chunks_exact(each) {
        let (best, &how) = step.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
        if best > 0 && best != last {
            text.push(*letters.get(best - 1)?);
            sum += how;
            count += 1;
        }
        last = best;
    }
    let text = text.trim();
    (!text.is_empty() && sum / count as f32 > 0.5).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(picture: &[u8]) -> Vec<String> {
        let lines = read(picture).unwrap();
        lines.into_iter().map(|line| line.text).collect()
    }

    #[test]
    fn a_dark_picture_from_a_computer() {
        let lines = read(include_bytes!("../tests/answers.png")).unwrap();
        let all: Vec<_> = lines.iter().map(|line| &*line.text).collect();
        for text in [
            "NAME A FICTIONAL COUPLE",
            "Jason and Lucia",
            "Blåmeis",
            "Løk",
            "85",
        ] {
            assert!(all.contains(&text), "{text} isn't in {all:?}");
        }
        let find = |text| lines.iter().find(|line| line.text == text).unwrap();
        let (answer, points) = (find("Zaptec"), find("85"));
        assert!(answer.x < 0.1 && points.x > 0.8);
        assert!((answer.y - points.y).abs() < 0.02);
    }

    #[test]
    fn a_light_picture_from_a_phone() {
        let all = texts(include_bytes!("../tests/result.png"));
        assert_eq!(all[..2], ["DIVE #168", "175"]);
    }

    #[test]
    fn what_is_no_picture_or_too_large_is_refused() {
        assert!(matches!(read(b"no"), Err(Error::NotAPicture)));
        assert!(matches!(
            read(&vec![0; MAX_BYTES + 1]),
            Err(Error::TooLarge)
        ));
        let mut wide = Cursor::new(Vec::new());
        let picture = RgbImage::new(MAX_SIDE + 1, 1);
        picture
            .write_to(&mut wide, image::ImageFormat::Png)
            .unwrap();
        assert!(matches!(read(wide.get_ref()), Err(Error::TooLarge)));
    }

    #[test]
    fn a_picture_without_text_has_none() {
        let mut empty = Cursor::new(Vec::new());
        let picture = RgbImage::from_pixel(1, 1, image::Rgb([200; 3]));
        picture
            .write_to(&mut empty, image::ImageFormat::Png)
            .unwrap();
        assert_eq!(read(empty.get_ref()).unwrap(), []);
    }
}
