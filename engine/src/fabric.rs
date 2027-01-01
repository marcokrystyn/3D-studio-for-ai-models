//! Vzhled bavlneneho uplety: barva, potisk, svy, zebrovani a drobny povrch.

use crate::math::*;
use crate::pattern::*;

pub struct Print {
    pub w: usize,
    pub h: usize,
    px: Vec<[u8; 4]>,
    to_linear: [f32; 256],
    place: Place,
    width: f32,
    dx: f32,
    dy: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Front,
    Back,
    /// Levy a pravy z pohledu cloveka, ktery tricko nosi.
    LeftSleeve,
    RightSleeve,
}

/// Stredy potisku ve strihu, v centimetrech pod nejvyssim bodem ramene.
pub const FRONT_CENTER: f32 = 37.0;
pub const BACK_CENTER: f32 = 35.0;
pub const SLEEVE_CENTER: f32 = 11.5;

pub fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn color(rgb: u32) -> V3 {
    let c = v3(linear((rgb >> 16) as u8), linear((rgb >> 8) as u8), linear(rgb as u8));
    // Skutecna latka neni nikdy uplne cerna ani uplne bila.
    c.max(V3::ONE * 0.012).min(V3::ONE * 0.84)
}

impl Print {
    pub fn new(rgba: &[u8], w: usize, h: usize, place: Place, width: f32, dx: f32, dy: f32) -> Print {
        let px = rgba
            .chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect();
        Print { w, h, px, to_linear: std::array::from_fn(|i| linear(i as u8)), place, width, dx, dy }
    }

    fn at(&self, side: Side, x: f32, y: f32, z: &Zone) -> Option<[f32; 4]> {
        // Posun doprava a dolu od stredu mista, z pohledu na danou stranu.
        let (u, v) = match self.place {
            Place::Front if side == Side::Front => (x, -y - FRONT_CENTER),
            Place::Back if side == Side::Back => (-x, -y - BACK_CENTER),
            Place::LeftSleeve | Place::RightSleeve => {
                let left = self.place == Place::LeftSleeve;
                if (x > 0.0) != left || z.armhole < 0.0 {
                    return None;
                }
                let t = if side == Side::Front { z.sleeve_t } else { -z.sleeve_t };
                (if left { -t } else { t }, z.sleeve_s - SLEEVE_CENTER)
            }
            _ => return None,
        };
        let s = self.w as f32 / self.width;
        let fx = (u - self.dx) * s + self.w as f32 * 0.5 - 0.5;
        let fy = (v - self.dy) * s + self.h as f32 * 0.5 - 0.5;
        if fx < -1.0 || fy < -1.0 || fx > self.w as f32 || fy > self.h as f32 {
            return None;
        }
        let (ix, iy) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - ix, fy - iy);
        let get = |x: i32, y: i32| {
            if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                [0.0; 4]
            } else {
                let [r, g, b, a] = self.px[y as usize * self.w + x as usize];
                let (t, a) = (&self.to_linear, a as f32 / 255.0);
                [t[r as usize] * a, t[g as usize] * a, t[b as usize] * a, a]
            }
        };
        let (ix, iy) = (ix as i32, iy as i32);
        let (a, b, c, d) = (get(ix, iy), get(ix + 1, iy), get(ix, iy + 1), get(ix + 1, iy + 1));
        Some(std::array::from_fn(|k| {
            (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty
        }))
    }
}

pub struct Look {
    pub albedo: V3,
    pub sheen: f32,
    pub thin: f32,
}

pub fn look(base: V3, prints: &[Print], side: Side, x: f32, y: f32, z: &Zone, outside: bool) -> Look {
    let ribbed = z.neck < RIB;
    let tone = 1.0 + 0.012 * noise(x * 1.9, y * 0.8) + 0.03 * noise(x * 9.0, y * 5.0) + 0.03 * noise(x * 23.0 + 5.0, y * 17.0);
    let mut c = base * tone;
    let mut sheen = 1.0;
    let mut thin = if ribbed { 0.03 } else { 0.13 };
    if outside && !ribbed {
        for p in prints {
            if let Some([r, g, b, a]) = p.at(side, x, y, z) {
                c = c * (1.0 - a) + v3(r, g, b) * (0.96 + 0.04 * tone);
                sheen *= 1.0 - 0.85 * a;
                thin *= 1.0 - a;
            }
        }
    }
    // Ve svech je stin, ktery sit sama nezachyti.
    let dark = 1.0 - 0.2 * groove(side, x, y, z, 0.07);
    Look { albedo: c * dark, sheen, thin }
}

fn line(d: f32, w: f32) -> f32 {
    let q = (d / w) * (d / w);
    if q > 9.0 { 0.0 } else { (-q).exp() }
}

fn groove(_side: Side, x: f32, y: f32, z: &Zone, w: f32) -> f32 {
    let mut g = line(z.neck - RIB, w * 1.5);
    if z.armhole.abs() < 1.0 && z.sleeve_t > -0.5 {
        g = g.max(line(z.armhole, w * 1.3));
    }
    if z.shoulder < 1.0 && z.armhole < 0.0 {
        g = g.max(line(z.shoulder, w) * 0.7);
    }
    // Dvojity steh na lemu a manzetach.
    let (d, along) = if z.hem < z.cuff { (z.hem, x) } else { (z.cuff, z.sleeve_t) };
    if d < 4.0 {
        let dash = 0.55 + 0.45 * (along * std::f32::consts::TAU / 0.34).sin().signum();
        g = g.max((line(d - 2.35, w).max(line(d - 2.95, w))) * dash * 0.8);
    }
    let _ = y;
    g
}

/// Vyska povrchu v cm. `fp` je velikost pixelu: co je mensi, se vynecha.
pub fn height(side: Side, x: f32, y: f32, fp: f32) -> f32 {
    let z = zone(side, x, y);
    let keep = |period: f32| 1.0 - smoothstep(period * 0.3, period * 0.6, fp);
    let mut h = -0.045 * groove(side, x, y, &z, fp.max(0.07));
    if z.neck < RIB {
        h += 0.022 * keep(0.24) * (z.neck_along * std::f32::consts::TAU / 0.24).cos();
        return h;
    }
    let k = keep(0.09);
    if k > 0.0 {
        // Sloupky ocek tvaru V.
        let col = (x / 0.09).fract().abs() - 0.5;
        h += 0.008 * k * ((col * std::f32::consts::PI).cos() + 0.6 * ((y / 0.065 + col.abs() * 2.2) * std::f32::consts::TAU).sin());
    }
    // Drobne nerovnosti, ktere simulace v hrube siti nema.
    let w = noise(x * 0.11 + 4.0, y * 0.11) * 2.5;
    h += 0.03 * noise(x * 0.42 + w, y * 0.3 - w) + 0.01 * noise(x * 1.3 - w, y * 0.9 + w);
    // Latka se u svu mirne vlni, protoze ji nit stahuje.
    let near = line(z.hem.min(z.cuff) - 2.6, 1.5).max(line(z.armhole, 1.1)).max(line(z.neck - RIB - 0.4, 0.9));
    let along = if z.hem.min(z.cuff) < 5.0 { x + z.sleeve_t * 0.4 } else { y + z.neck_along };
    h + 0.06 * near * noise(along * 1.25, 7.0)
}
