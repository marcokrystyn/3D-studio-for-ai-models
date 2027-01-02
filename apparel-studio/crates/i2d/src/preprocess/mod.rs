//! Cuts the subject out and centres it the way the models were trained.

use crate::backend::{session, tensor};
use crate::models::Store;
use crate::{Error, Result};
use image::imageops::{FilterType, resize};
use image::{GrayImage, Luma, Rgb32FImage, RgbaImage};
use std::path::Path;

const SIDE: u32 = 512;
/// Share of the frame the subject takes.
const FILL: f32 = 0.85;

/// 512 x 512 picture with the subject on grey, as planes of RGB in 0..1.
pub fn prepare(store: &Store, picture: &Path) -> Result<Vec<f32>> {
    let bad = |e: image::ImageError| Error::Image(format!("cannot read {}: {e}", picture.display()));
    let reader = image::ImageReader::open(picture)?.with_guessed_format()?;
    let mut img = reader.decode().map_err(bad)?.to_rgba8();
    if img.width().max(img.height()) > 2048 {
        let k = 2048.0 / img.width().max(img.height()) as f32;
        img = resize(
            &img,
            (img.width() as f32 * k) as u32,
            (img.height() as f32 * k) as u32,
            FilterType::Triangle,
        );
    }
    // A picture that is already cut out keeps its own mask.
    let clear = img.pixels().filter(|p| p.0[3] < 128).count();
    if clear * 50 < img.pixels().len() {
        let mask = subject(store, &img)?;
        for (p, m) in img.pixels_mut().zip(mask.pixels()) {
            p.0[3] = m.0[0];
        }
    }
    frame(&img)
}

/// Mask from U2-Net.
fn subject(store: &Store, img: &RgbaImage) -> Result<GrayImage> {
    const N: u32 = 320;
    let asset = store
        .manifest
        .shared
        .iter()
        .find(|a| a.name == "u2net.onnx")
        .ok_or_else(|| Error::Missing("u2net".into()))?;
    let small = resize(img, N, N, FilterType::Lanczos3);
    let top = small.pixels().flat_map(|p| p.0[..3].to_vec()).max().unwrap_or(1).max(1) as f32;
    let (mean, std) = ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]);
    let input: Vec<f32> = (0..3)
        .flat_map(|c| small.pixels().map(move |p| (p.0[c] as f32 / top - mean[c]) / std[c]))
        .collect();
    let mut s = session(&store.path(asset), false)?;
    let out = tensor(&mut s, vec![("", vec![1, 3, N as usize, N as usize], input)], 0)?;
    let d = &out[..(N * N) as usize];
    let (lo, hi) = d.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let mask = GrayImage::from_fn(N, N, |x, y| {
        Luma([((d[(y * N + x) as usize] - lo) / (hi - lo).max(1e-6) * 255.0) as u8])
    });
    Ok(resize(&mask, img.width(), img.height(), FilterType::Lanczos3))
}

/// Crops to the subject, puts it in the middle of a square and blends it over grey.
pub fn frame(img: &RgbaImage) -> Result<Vec<f32>> {
    let (mut lo, mut hi) = ((u32::MAX, u32::MAX), (0, 0));
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 25 {
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x + 1), hi.1.max(y + 1));
        }
    }
    if lo.0 >= hi.0 {
        return Err(Error::Image(
            "no object was found in the picture, use a photo with one clear subject".into(),
        ));
    }
    let (w, h) = (hi.0 - lo.0, hi.1 - lo.1);
    let side = (w.max(h) as f32 / FILL).ceil() as u32;
    let (dx, dy) = ((side - w) / 2, (side - h) / 2);
    let square = Rgb32FImage::from_fn(side, side, |x, y| {
        let inside = x >= dx && y >= dy && x - dx < w && y - dy < h;
        let p = if inside {
            img.get_pixel(lo.0 + x - dx, lo.1 + y - dy).0
        } else {
            [0; 4]
        };
        let a = p[3] as f32 / 255.0;
        image::Rgb(std::array::from_fn(|c| p[c] as f32 / 255.0 * a + 0.5 * (1.0 - a)))
    });
    let out = resize(&square, SIDE, SIDE, FilterType::Triangle);
    Ok((0..3).flat_map(|c| out.pixels().map(move |p| p.0[c])).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn subject_is_centred_on_grey() {
        let img = RgbaImage::from_fn(300, 200, |x, y| {
            if x < 60 && y > 99 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 0])
            }
        });
        let out = frame(&img).unwrap();
        let at = |c: usize, x: usize, y: usize| out[c * 512 * 512 + y * 512 + x];
        assert_eq!(out.len(), 3 * 512 * 512);
        assert!((at(0, 2, 2) - 0.5).abs() < 0.01 && (at(2, 2, 2) - 0.5).abs() < 0.01);
        assert!(at(0, 256, 256) > 0.99 && at(1, 256, 256) < 0.01);
        // 100 px of height fill 85 % of the frame.
        let tall = (0..512).filter(|&y| at(0, 256, y) > 0.75).count();
        assert!((tall as f32 - 512.0 * 0.85).abs() < 6.0, "{tall}");
    }

    #[test]
    fn empty_picture_is_an_error() {
        assert!(frame(&RgbaImage::new(20, 20)).is_err());
    }
}
