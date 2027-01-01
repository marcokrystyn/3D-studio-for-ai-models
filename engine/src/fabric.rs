//! Vzhled bavlneneho uplety: barva, potisk, svy, zebrovani a drobny povrch.

use crate::math::*;
use crate::pattern::*;

/// Jak je potisk vyrobeny.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    Screen,
    Dtg,
    Puff,
    Vinyl,
    Embroidery,
}

pub const INKS: [Ink; 5] = [Ink::Screen, Ink::Dtg, Ink::Puff, Ink::Vinyl, Ink::Embroidery];

struct InkLook {
    /// Vyska nad latkou v cm a sirka zaobleneho okraje.
    rise: f32,
    edge: f32,
    /// Kolik struktury uplety barva zakryje.
    fill: f32,
    gloss: f32,
    /// Kryti barvy, zbytek je videt latka.
    cover: f32,
}

impl Ink {
    fn look(self) -> InkLook {
        match self {
            Ink::Screen => InkLook { rise: 0.01, edge: 0.03, fill: 0.45, gloss: 0.05, cover: 1.0 },
            Ink::Dtg => InkLook { rise: 0.0, edge: 0.0, fill: 0.0, gloss: 0.0, cover: 0.93 },
            Ink::Puff => InkLook { rise: 0.16, edge: 0.2, fill: 1.0, gloss: 0.02, cover: 1.0 },
            Ink::Vinyl => InkLook { rise: 0.02, edge: 0.03, fill: 0.85, gloss: 0.35, cover: 1.0 },
            Ink::Embroidery => InkLook { rise: 0.11, edge: 0.13, fill: 1.0, gloss: 0.16, cover: 1.0 },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fabric {
    Jersey,
    Heavy,
    /// Melir: smes svetlych a tmavych vlaken.
    Heather,
    /// Predprana latka, vybledla na svech a hranach.
    Washed,
}

pub const FABRICS: [Fabric; 4] = [Fabric::Jersey, Fabric::Heavy, Fabric::Heather, Fabric::Washed];

/// Podklad za trickem nebo pod nim.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ground {
    Smooth,
    Concrete,
    Linen,
    Wood,
}

pub const GROUNDS: [Ground; 4] = [Ground::Smooth, Ground::Concrete, Ground::Linen, Ground::Wood];

/// Odstin a vyska podkladu v miste (x, y) v cm.
pub fn ground(g: Ground, x: f32, y: f32, fp: f32) -> (V3, f32) {
    match g {
        Ground::Smooth => (V3::ONE, 0.0),
        Ground::Concrete => {
            let big = noise(x * 0.022 + 3.0, y * 0.022) + 0.6 * noise(x * 0.07, y * 0.07 + 9.0) + 0.35 * noise(x * 0.27, y * 0.27);
            let fine = noise(x * 2.1, y * 2.1) + 0.7 * noise(x * 5.3, y * 5.3);
            let pit = smoothstep(0.5, 1.0, noise(x * 0.8 + 40.0, y * 0.8) + 0.5 * noise(x * 0.11, y * 0.11 + 8.0));
            (V3::ONE * (1.0 + 0.12 * big + 0.045 * fine - 0.1 * pit), 0.01 * fine - 0.05 * pit)
        }
        Ground::Linen => {
            let keep = 1.0 - smoothstep(0.04, 0.11, fp);
            let tau = std::f32::consts::TAU;
            let (a, b) = ((x * tau / 0.16).sin(), (y * tau / 0.16).sin());
            let slub = noise(x * 6.0, y * 0.25) + noise(x * 0.25 + 30.0, y * 6.0);
            let fold = noise(x * 0.045 + 2.0, y * 0.03) * 0.9 + 0.25 * noise(x * 0.16, y * 0.1);
            (V3::ONE * (1.0 + 0.05 * slub + 0.06 * keep * a * b), 0.014 * keep * a * b + 0.01 * slub + fold * 0.55)
        }
        Ground::Wood => {
            let plank = (x / 13.0).floor();
            let edge = ((x / 13.0).fract() - if x < 0.0 { -1.0 } else { 0.0 }).rem_euclid(1.0);
            let gap = line(edge.min(1.0 - edge) * 13.0, 0.13);
            let warp = noise(x * 0.12 + plank * 7.0, y * 0.018 + plank * 3.0);
            let ring = ((x * 0.9 + warp * 9.0) * 2.2).sin();
            let fibre = noise(x * 7.0, y * 0.3 + plank * 11.0);
            let t = 1.0 + 0.09 * ring + 0.1 * fibre + 0.12 * noise(plank * 5.7, 1.0);
            (v3(t, t * (0.99 - 0.02 * ring.abs()), t * (0.97 - 0.05 * ring.abs())) * (1.0 - 0.7 * gap), 0.008 * fibre - 0.12 * gap)
        }
    }
}

pub struct Print {
    pub w: usize,
    pub h: usize,
    px: Vec<[u8; 4]>,
    /// Rozostrena kryvost: tvar zaobleneho okraje vystouple barvy.
    soft: Vec<f32>,
    to_linear: [f32; 256],
    place: Place,
    ink: Ink,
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
    /// Vzor opakovany po celem tricku, sirka je velikost jednoho opakovani.
    AllOver,
}

/// Stred potisku na rukavu v cm od ramenniho svu.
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

/// Rozostreni ve dvou pruchodech prumerem, cas nezavisi na sirce.
fn blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut a = src.to_vec();
    if r == 0 {
        return a;
    }
    for _ in 0..2 {
        for (n, m, step, jump) in [(h, w, 1, w), (w, h, w, 1)] {
            let old = a.clone();
            for i in 0..n {
                let at = |j: i32| if j < 0 || j >= m as i32 { 0.0 } else { old[i * jump + j as usize * step] };
                let r = r as i32;
                let mut sum: f32 = (-r..=r).map(at).sum();
                for j in 0..m as i32 {
                    a[i * jump + j as usize * step] = sum / (2 * r + 1) as f32;
                    sum += at(j + r + 1) - at(j - r);
                }
            }
        }
    }
    a
}

impl Print {
    #[allow(clippy::too_many_arguments)]
    pub fn new(rgba: &[u8], w: usize, h: usize, place: Place, ink: Ink, width: f32, dx: f32, dy: f32) -> Print {
        let px: Vec<[u8; 4]> = rgba.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
        let look = ink.look();
        let soft = if look.rise > 0.0 {
            let alpha: Vec<f32> = px.iter().map(|c| c[3] as f32 / 255.0).collect();
            blur(&alpha, w, h, (look.edge * 0.5 * w as f32 / width).round() as usize)
        } else {
            vec![]
        };
        Print { w, h, px, soft, to_linear: std::array::from_fn(|i| linear(i as u8)), place, ink, width, dx, dy }
    }

    /// Misto v obrazku potisku, nebo nic, kdyz bod lezi mimo.
    fn locate(&self, cut: Cut, side: Side, x: f32, y: f32, z: &Zone) -> Option<(f32, f32)> {
        // Posun doprava a dolu od stredu mista, z pohledu na danou stranu.
        let (u, v) = match self.place {
            Place::Front if side == Side::Front => (x, -y - cut.spec().front_center),
            Place::Back if side == Side::Back => (-x, -y - cut.spec().back_center),
            Place::LeftSleeve | Place::RightSleeve => {
                let left = self.place == Place::LeftSleeve;
                if (x > 0.0) != left || z.armhole < 0.0 {
                    return None;
                }
                let t = if side == Side::Front { z.sleeve_t } else { -z.sleeve_t };
                (if left { -t } else { t }, z.sleeve_s - SLEEVE_CENTER)
            }
            Place::AllOver => {
                let tall = self.width * self.h as f32 / self.w as f32;
                let (u, v) = if z.armhole > 0.0 { (z.sleeve_t, z.sleeve_s) } else { (if side == Side::Front { x } else { -x }, -y) };
                let s = self.w as f32 / self.width;
                return Some(((u - self.dx).rem_euclid(self.width) * s, (v - self.dy).rem_euclid(tall) * s));
            }
            _ => return None,
        };
        let s = self.w as f32 / self.width;
        let fx = (u - self.dx) * s + self.w as f32 * 0.5 - 0.5;
        let fy = (v - self.dy) * s + self.h as f32 * 0.5 - 0.5;
        (fx >= -1.0 && fy >= -1.0 && fx <= self.w as f32 && fy <= self.h as f32).then_some((fx, fy))
    }

    fn mix<const N: usize>(&self, (fx, fy): (f32, f32), get: impl Fn(usize) -> [f32; N]) -> [f32; N] {
        let (ix, iy) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - ix, fy - iy);
        let at = |x: i32, y: i32| {
            if self.place == Place::AllOver {
                get(y.rem_euclid(self.h as i32) as usize * self.w + x.rem_euclid(self.w as i32) as usize)
            } else if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                [0.0; N]
            } else {
                get(y as usize * self.w + x as usize)
            }
        };
        let (ix, iy) = (ix as i32, iy as i32);
        let (a, b, c, d) = (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1));
        std::array::from_fn(|k| (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty)
    }

    fn ink_at(&self, at: (f32, f32)) -> [f32; 4] {
        self.mix(at, |i| {
            let [r, g, b, a] = self.px[i];
            let (t, a) = (&self.to_linear, a as f32 / 255.0);
            [t[r as usize] * a, t[g as usize] * a, t[b as usize] * a, a]
        })
    }

    fn soft_at(&self, at: (f32, f32)) -> f32 {
        if self.soft.is_empty() { 0.0 } else { self.mix(at, |i| [self.soft[i]])[0] }
    }
}

pub struct Look {
    pub albedo: V3,
    pub sheen: f32,
    pub thin: f32,
    pub gloss: f32,
}

/// Co se na tricku kresli: barva, latka a potisky.
pub struct Paint<'a> {
    pub base: V3,
    pub wall: V3,
    pub ground: Ground,
    pub fabric: Fabric,
    pub prints: &'a [Print],
}

pub fn look(paint: &Paint, cut: Cut, side: Side, x: f32, y: f32, z: &Zone, outside: bool) -> Look {
    let ribbed = z.neck < cut.spec().rib;
    let tone = 1.0 + 0.012 * noise(x * 1.9, y * 0.8) + 0.03 * noise(x * 9.0, y * 5.0) + 0.03 * noise(x * 23.0 + 5.0, y * 17.0);
    let mut c = paint.base * tone;
    let seam = groove(cut, x, y, z, 0.07);
    match paint.fabric {
        Fabric::Heather => {
            // Kratka vlakna jdou podel sloupku; prumer zustava na zadane barve.
            let f = noise(x * 8.0, y * 1.6) * 0.55 + noise(x * 17.0 + 3.0, y * 3.4) * 0.6;
            c = c * (1.0 + 0.34 * f) + V3::ONE * (0.05 * f.max(0.0) - 0.008);
            c = c.max(V3::ONE * 0.008).min(V3::ONE * 0.86);
        }
        Fabric::Washed => {
            let near = line(z.hem.min(z.cuff), 0.7).max(line(z.neck - cut.spec().rib, 0.5)).max(line(z.armhole, 0.5)).max(line(z.neck, 0.5));
            let cloud = 0.5 + 0.5 * noise(x * 0.09 + 2.0, y * 0.07);
            let fade = (0.5 * near * (0.6 + 0.6 * noise(x * 2.0, y * 2.0)).max(0.0) + 0.1 * cloud).clamp(0.0, 0.6);
            c = c * (1.0 - fade) + (c * 0.55 + V3::ONE * (0.1 + 0.35 * c.lum())) * fade;
        }
        _ => {}
    }
    let mut out = Look { albedo: c, sheen: 1.0, thin: if ribbed { 0.03 } else { 0.13 }, gloss: 0.0 };
    if paint.fabric == Fabric::Heavy {
        out.thin *= 0.45;
        out.sheen = 0.85;
    }
    if outside && !ribbed {
        for p in paint.prints {
            let Some(at) = p.locate(cut, side, x, y, z) else { continue };
            let k = p.ink.look();
            let [r, g, b, a] = p.ink_at(at);
            let soft = p.soft_at(at);
            // Vystouply okraj vrha na latku uzky stin.
            out.albedo = out.albedo * (1.0 - (k.rise * 3.5).min(0.4) * soft * (1.0 - a));
            let a2 = a * k.cover;
            let grain = match p.ink {
                Ink::Dtg => tone * tone,
                Ink::Embroidery => 0.88 + 0.12 * thread(x, y),
                _ => 0.96 + 0.04 * tone,
            };
            out.albedo = out.albedo * (1.0 - a2) + v3(r, g, b) * (k.cover * grain);
            out.sheen *= 1.0 - if p.ink == Ink::Dtg { 0.3 } else { 0.85 } * a;
            out.thin *= 1.0 - a;
            out.gloss = out.gloss * (1.0 - a) + k.gloss * a;
        }
    }
    // Ve svech je stin, ktery sit sama nezachyti.
    out.albedo = out.albedo * (1.0 - 0.2 * seam);
    out
}

/// Nite vysivky: sikme stehy vedle sebe.
fn thread(x: f32, y: f32) -> f32 {
    let row = y + x * 0.28;
    let shift = noise((row / 0.085).floor() * 3.1, 2.0) * 0.4;
    (row * std::f32::consts::TAU / 0.085).sin() * (0.8 + 0.2 * ((x + shift) * std::f32::consts::TAU / 0.45).sin())
}

fn line(d: f32, w: f32) -> f32 {
    let q = (d / w) * (d / w);
    if q > 9.0 { 0.0 } else { (-q).exp() }
}

fn groove(cut: Cut, x: f32, _y: f32, z: &Zone, w: f32) -> f32 {
    let mut g = line(z.neck - cut.spec().rib, w * 1.5);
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
    g
}

/// Vyska povrchu v cm. `fp` je velikost pixelu: co je mensi, se vynecha.
pub fn height(paint: &Paint, cut: Cut, side: Side, x: f32, y: f32, fp: f32) -> f32 {
    let z = zone(cut, side, x, y);
    let rib = cut.spec().rib;
    let keep = |period: f32| 1.0 - smoothstep(period * 0.3, period * 0.6, fp);
    let mut h = -0.045 * groove(cut, x, y, &z, fp.max(0.07));
    if z.neck < rib {
        h += 0.022 * keep(0.24) * (z.neck_along * std::f32::consts::TAU / 0.24).cos();
        return h;
    }
    let mut fill = 0.0f32;
    for p in paint.prints {
        let ink = p.ink.look();
        if ink.rise == 0.0 {
            continue;
        }
        let Some(at) = p.locate(cut, side, x, y, &z) else { continue };
        let soft = p.soft_at(at);
        fill = fill.max(ink.fill * soft);
        // Kulaty prurez: strmy okraj, plochy vrch.
        h += ink.rise * (soft * (2.0 - soft)).max(0.0).sqrt();
        match p.ink {
            Ink::Embroidery => h += 0.011 * keep(0.085) * soft * thread(x, y),
            Ink::Puff => h += 0.006 * soft * noise(x * 7.0, y * 7.0),
            _ => {}
        }
    }
    let heavy = paint.fabric == Fabric::Heavy;
    let loop_size = if heavy { 0.115 } else { 0.09 };
    let k = keep(loop_size) * (1.0 - fill) * if heavy { 1.25 } else { 1.0 };
    if k > 0.0 {
        // Sloupky ocek tvaru V.
        let col = (x / loop_size).fract().abs() - 0.5;
        h += 0.008 * k * ((col * std::f32::consts::PI).cos() + 0.6 * ((y / (loop_size * 0.72) + col.abs() * 2.2) * std::f32::consts::TAU).sin());
    }
    // Drobne nerovnosti, ktere simulace v hrube siti nema.
    let w = noise(x * 0.11 + 4.0, y * 0.11) * 2.5;
    h += 0.03 * noise(x * 0.42 + w, y * 0.3 - w) + 0.01 * noise(x * 1.3 - w, y * 0.9 + w);
    // Latka se u svu mirne vlni, protoze ji nit stahuje.
    let near = line(z.hem.min(z.cuff) - 2.6, 1.5).max(line(z.armhole, 1.1)).max(line(z.neck - rib - 0.4, 0.9));
    let along = if z.hem.min(z.cuff) < 5.0 { x + z.sleeve_t * 0.4 } else { y + z.neck_along };
    h + 0.06 * near * noise(along * 1.25, 7.0)
}
