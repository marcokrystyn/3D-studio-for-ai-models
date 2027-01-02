//! Texture atlas from vertex colours and PBR maps derived from it.

use crate::mesh::Mesh;
use image::{Rgb, RgbImage};

pub struct Atlas {
    pub albedo: RgbImage,
    /// One pair per face corner, origin at the top left as in glTF.
    pub uv: Vec<[[f32; 2]; 3]>,
}

/// Lays faces out in pairs on a grid of squares and paints the vertex colours.
pub fn bake(m: &Mesh, max_side: u32) -> Atlas {
    let cells = (m.f.len().div_ceil(2).max(1) as f64).sqrt().ceil() as u32;
    let px = (max_side / cells).clamp(4, 32);
    let side = cells * px;
    let mut albedo = RgbImage::from_pixel(side, side, Rgb([200; 3]));
    let mut uv = Vec::with_capacity(m.f.len());
    // Corners sit in pixel centres, one pixel away from the neighbours.
    let (lo, hi) = (0.5, px as f32 - 1.5);
    for (f, t) in m.f.iter().enumerate() {
        let (cx, cy) = ((f as u32 / 2 % cells) * px, (f as u32 / 2 / cells) * px);
        let upper = f % 2 == 1;
        let corner = if upper {
            [[hi + 1.0, hi + 1.0], [lo + 1.0, hi + 1.0], [hi + 1.0, lo + 1.0]]
        } else {
            [[lo, lo], [hi, lo], [lo, hi]]
        };
        uv.push(corner.map(|[x, y]| [(cx as f32 + x) / side as f32, (cy as f32 + y) / side as f32]));
        let c = t.map(|i| m.color.get(i as usize).copied().unwrap_or([200; 3]).map(f32::from));
        for y in 0..px {
            for x in 0..px {
                if (x + y >= px) != upper {
                    continue;
                }
                let (dx, dy) = (x as f32 + 0.5 - corner[0][0], y as f32 + 0.5 - corner[0][1]);
                let s = if upper { -1.0 } else { 1.0 } / (hi - lo);
                let (b, g) = ((dx * s).clamp(0.0, 1.0), (dy * s).clamp(0.0, 1.0));
                let (b, g) = if b + g > 1.0 { (b / (b + g), g / (b + g)) } else { (b, g) };
                let p = std::array::from_fn(|k| (c[0][k] * (1.0 - b - g) + c[1][k] * b + c[2][k] * g).round() as u8);
                albedo.put_pixel(cx + x, cy + y, Rgb(p));
            }
        }
    }
    Atlas { albedo, uv }
}

/// Roughness (green) and metalness (blue) in the layout glTF uses. It is an
/// estimate: dark and saturated areas get a little smoother, nothing is metal.
pub fn pbr_from_albedo(albedo: &RgbImage, roughness: f32) -> RgbImage {
    let mut out = albedo.clone();
    for p in out.pixels_mut() {
        let c = p.0.map(|v| v as f32 / 255.0);
        let (lo, hi) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
        let rough = (roughness + 0.1 * (hi - 0.5) - 0.1 * (hi - lo)).clamp(0.05, 1.0);
        *p = Rgb([255, (rough * 255.0).round() as u8, 0]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::cuboid;

    #[test]
    fn atlas_shows_the_vertex_colours() {
        let mut m = cuboid(1.0, 1.0, 1.0);
        m.color = (0..8).map(|i| [i * 30, 255 - i * 30, 100]).collect();
        let a = bake(&m, 512);
        let side = a.albedo.width() as f32;
        for (t, uv) in m.f.iter().zip(&a.uv) {
            for (i, [u, v]) in t.iter().zip(uv) {
                let p = a.albedo.get_pixel((u * side) as u32, (v * side) as u32);
                assert_eq!(p.0, m.color[*i as usize]);
            }
        }
        let pbr = pbr_from_albedo(&a.albedo, 0.9);
        assert!(pbr.pixels().all(|p| p.0[1] > 180 && p.0[2] == 0));
    }
}
