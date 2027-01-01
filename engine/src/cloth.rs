//! Simulace latky (XPBD s malymi kroky) na neviditelne figurine.

use crate::math::*;
use crate::pattern::{tightness, zone, Mesh2, Side};

/// Jak je tricko nafocene.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pose {
    /// Na neviditelne figurine.
    Ghost,
    /// Polozene na stole, nahore je predek nebo zada.
    FlatFront,
    FlatBack,
}

impl Pose {
    pub fn flat(self) -> bool {
        self != Pose::Ghost
    }
    fn up(self) -> f32 {
        if self == Pose::FlatBack { -1.0 } else { 1.0 }
    }
}

use std::collections::HashMap;

struct Link {
    a: u32,
    b: u32,
    rest: f32,
    soft: f32,
}

pub struct Cloth {
    pub p: Vec<V3>,
    v: Vec<V3>,
    links: Vec<Link>,
    /// O kolik se vrchol muze pohnout, nez se mohl dotknout tela.
    slack: Vec<f32>,
    /// Poloha ve strihu a dil, podle nich se pozna soused od cizi latky.
    home: Vec<([f32; 2], i8, f32)>,
    frame: u32,
    pose: Pose,
}

pub const FRAMES: u32 = 260;
const SKIN: f32 = 0.35;
/// Nejmensi vzdalenost dvou vrstev latky.
const GAP: f32 = 0.95;

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn round_cone(p: V3, a: V3, b: V3, ra: f32, rb: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
    (p - a - ab * t).len() - (ra + (rb - ra) * t)
}

/// Prurezy trupu: vyska, pulsirka, hloubka vpredu, hloubka vzadu.
const TORSO: [[f32; 4]; 8] = [
    [-90.0, 16.1, 10.0, 10.9],
    [-72.0, 16.5, 10.4, 11.9],
    [-58.0, 15.2, 10.0, 9.5],
    [-44.0, 14.8, 10.4, 9.0],
    [-30.0, 16.9, 12.0, 10.3],
    [-20.0, 17.5, 11.8, 11.0],
    [-11.0, 16.0, 8.5, 10.1],
    [-5.0, 10.4, 5.2, 7.6],
];

pub struct Body {
    elbow: V3,
    /// Natoceni trupu: sinus a kosinus.
    turn: (f32, f32),
}

impl Body {
    /// `deg` je uhel paze pod vodorovnou, `turn` natoceni trupu ve stupnich.
    pub fn new(deg: f32, turn: f32) -> Body {
        let a = deg.to_radians();
        Body { elbow: v3(18.2 + 30.0 * a.cos(), -8.0 - 30.0 * a.sin(), 1.0), turn: turn.to_radians().sin_cos() }
    }

    pub fn dist(&self, p: V3) -> f32 {
        let (s, c) = self.turn;
        let p = v3(c * p.x - s * p.z, p.y, s * p.x + c * p.z);
        let q = v3(p.x.abs(), p.y, p.z);
        let y = p.y.clamp(TORSO[0][0], TORSO[7][0]);
        let i = (0..6).find(|&i| y <= TORSO[i + 1][0]).unwrap_or(6);
        let t = smoothstep(TORSO[i][0], TORSO[i + 1][0], y);
        let m = |k: usize| TORSO[i][k] + (TORSO[i + 1][k] - TORSO[i][k]) * t;
        let (w, d) = (m(1), if p.z > 0.0 { m(2) } else { m(3) });
        let (ex, ez) = (q.x / w, p.z / d);
        let r = (ex * ex + ez * ez).sqrt();
        let g = ((ex / w).powi(2) + (ez / d).powi(2)).sqrt().max(1e-4);
        let mut torso = r * (r - 1.0) / g;
        if r < 0.2 {
            torso = -w.min(d) * 0.8;
        }
        torso = torso.max(p.y - TORSO[7][0]);
        let shoulder = round_cone(q, v3(0.0, -4.5, -1.2), v3(18.2, -8.0, -0.6), 6.0, 5.6);
        let arm = round_cone(q, v3(18.2, -8.0, -0.6), self.elbow, 5.6, 4.4);
        let neck = round_cone(q, v3(0.0, -6.0, -1.2), v3(0.0, 14.0, 1.0), 6.3, 5.6);
        smin(smin(smin(torso, shoulder, 3.5), arm, 2.0), neck, 2.5)
    }

    /// Vytlaci bod z tela, nebo vrati, jak daleko od nej je.
    fn push(&self, p: V3) -> Result<(V3, V3), f32> {
        let d = self.dist(p) - SKIN;
        if d >= 0.0 {
            return Err(d);
        }
        const E: f32 = 0.05;
        let n = v3(
            self.dist(p + v3(E, 0.0, 0.0)) - self.dist(p - v3(E, 0.0, 0.0)),
            self.dist(p + v3(0.0, E, 0.0)) - self.dist(p - v3(0.0, E, 0.0)),
            self.dist(p + v3(0.0, 0.0, E)) - self.dist(p - v3(0.0, 0.0, E)),
        )
        .norm();
        Ok((p - n * d, n))
    }
}

/// Zahyby, ktere zbudou po polozeni: posun ke hrebenu v x a y a jeho vyska.
/// Hrebeny vychazeji z podpazi a bezi pres telo, jako kdyz se tricko uhladi rukou.
fn creases(x: f32, y: f32, seed: u64) -> (f32, f32, f32) {
    let mut rng = Rng::new(seed * 77 + 5);
    let (mut sx, mut sy, mut z) = (0.0, 0.0, 0.0);
    for i in 0..15 {
        let mirror = if i % 2 == 0 { 1.0 } else { -1.0 };
        // (stred, sklon, pulka delky)
        let (cx, cy, angle, long) = match i {
            0..=5 => (mirror * (17.0 - 9.0 * rng.f()), -34.0 - 16.0 * rng.f(), mirror * (40.0 + 32.0 * rng.f()), 9.0 + 7.0 * rng.f()),
            6..=11 => (mirror * 20.0 * rng.f(), -46.0 - 20.0 * rng.f(), 90.0 + 24.0 * (rng.f() - 0.5), 10.0 + 9.0 * rng.f()),
            _ => (mirror * (25.0 + 5.0 * rng.f()), -15.0 - 5.0 * rng.f(), mirror * (20.0 + 60.0 * rng.f()), 6.0 + 4.0 * rng.f()),
        };
        let (s, c) = (angle as f32).to_radians().sin_cos();
        let (dx, dy) = (x - cx, y - cy);
        let along = (dx * c + dy * s) / long;
        let bow = (along * 1.7 + i as f32).sin() * 1.3;
        let across = -dx * s + dy * c + bow;
        let (h, w) = (0.7 + 0.7 * rng.f(), 2.0 + 2.2 * rng.f());
        let fade = (-along * along * 0.9).exp();
        let high = h * fade;
        z += high * (-(across / w).powi(2)).exp();
        // O kolik se latka kvuli hrebenu zkrati.
        let pull = -0.63 * high * high / w * (across / w).tanh();
        sx -= s * pull;
        sy += c * pull;
    }
    (sx, sy, z)
}

impl Cloth {
    /// `bend` je poddajnost v ohybu: lehka latka kolem 1.4e-3, tezka 1.8e-4.
    pub fn new(m: &Mesh2, seed: u64, pose: Pose, bend: f32) -> Cloth {
        let mut rng = Rng::new(seed ^ 77);
        let p: Vec<V3> = (0..m.uv.len())
            .map(|i| {
                let [x, y] = m.uv[i];
                if pose.flat() {
                    let top = m.vside[i] as f32 * pose.up();
                    let (sx, sy, rise) = creases(x, y, seed);
                    let z = 1.0 + top * 0.45 + rise * if top < 0.0 { 0.55 } else { 1.0 };
                    return v3(x + sx, y + sy, z * pose.up());
                }
                let z = (2.6 * m.seam[i].sqrt()).min(13.5) * m.vside[i] as f32;
                v3(m.uv[i][0], m.uv[i][1], z + (rng.f() - 0.5) * 0.2)
            })
            .collect();
        let d2 = |a: u32, b: u32| {
            let (a, b) = (m.uv[a as usize], m.uv[b as usize]);
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
        };
        let mut edges: HashMap<(u32, u32), (u32, Side)> = HashMap::new();
        let mut links = vec![];
        for (t, &sd) in m.tris.iter().zip(&m.side) {
            for e in 0..3 {
                let (a, b, c) = (t[e], t[(e + 1) % 3], t[(e + 2) % 3]);
                let k = (a.min(b), a.max(b));
                match edges.get(&k) {
                    None => {
                        edges.insert(k, (c, sd));
                        let (ua, ub) = (m.uv[a as usize], m.uv[b as usize]);
                        let tight = tightness(m.cut, sd, (ua[0] + ub[0]) * 0.5, (ua[1] + ub[1]) * 0.5);
                        links.push(Link { a, b, rest: d2(a, b) * tight, soft: 2e-8 });
                    }
                    Some(&(o, os)) => {
                        // Ohyb: vzdalenost protilehlych vrcholu. Pres sev je latka tuzsi.
                        let (ua, ub) = (m.uv[a as usize], m.uv[b as usize]);
                        let l = d2(a, b).max(1e-4);
                        let high = |v: u32| {
                            let q = m.uv[v as usize];
                            ((ub[0] - ua[0]) * (q[1] - ua[1]) - (ub[1] - ua[1]) * (q[0] - ua[0])).abs() / l
                        };
                        let rest = if os == sd { d2(o, c) } else { high(o) + high(c) };
                        // Limec je dvojity a tuzsi.
                        let rib = tightness(m.cut, sd, ua[0], ua[1]) < 0.97;
                        // Horni hrana rukavu sev nema, latka tam jen prechazi pres rameno.
                        let z = zone(m.cut, sd, (ua[0] + ub[0]) * 0.5, (ua[1] + ub[1]) * 0.5);
                        let over = z.shoulder < 2.5 || (z.armhole > 0.0 && z.sleeve_t < 2.5);
                        let soft = if rib { 3e-6 } else if over { bend * 0.03 } else { bend };
                        links.push(Link { a: o, b: c, rest, soft });
                    }
                }
            }
        }
        // Nahodne poradi, jinak by reseni tahalo latku jednim smerem.
        for i in (1..links.len()).rev() {
            let j = rng.u32() as usize % (i + 1);
            links.swap(i, j);
        }
        Cloth { v: vec![V3::ZERO; p.len()], slack: vec![0.0; p.len()], home: (0..p.len()).map(|i| (m.uv[i], m.vside[i] as i8, m.seam[i])).collect(), p, links, frame: 0, pose }
    }

    /// Dvojice vrcholu, ktere se v tomto snimku mohou dotknout.
    fn close_pairs(&self) -> Vec<(u32, u32)> {
        const CELL: f32 = GAP * 1.6;
        let key = |p: V3| ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32, (p.z / CELL).floor() as i32);
        let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
        let mut out = vec![];
        for (i, &p) in self.p.iter().enumerate() {
            let (a, side_a, seam_a) = self.home[i];
            let k = key(p);
            for c in 0..27 {
                let n = (k.0 + c % 3 - 1, k.1 + c / 3 % 3 - 1, k.2 + c / 9 - 1);
                for &j in grid.get(&n).into_iter().flatten() {
                    let (b, side_b, seam_b) = self.home[j as usize];
                    let flat = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
                    let rest = if side_a * side_b < 0 { flat.max(seam_a + seam_b) } else { flat };
                    let d = self.p[j as usize] - p;
                    if rest > GAP * 2.2 && d.dot(d) < CELL * CELL {
                        out.push((i as u32, j));
                    }
                }
            }
            grid.entry(k).or_default().push(i as u32);
        }
        out
    }

    /// Jeden snimek. Vraci false, kdyz je latka ustalena.
    pub fn step(&mut self) -> bool {
        if self.pose.flat() {
            return self.step_flat();
        }
        if self.frame >= FRAMES {
            return false;
        }
        let f = self.frame as f32 / FRAMES as f32;
        // Paze klesaji, tim se v podpazi prirozene nahrne latka.
        // Pootoceni trupu tam a zpet nesoumerne pomacka predek i zada.
        let sway = (smoothstep(0.3, 0.42, f) - 2.0 * smoothstep(0.42, 0.56, f) + smoothstep(0.56, 0.68, f)) * 15.0;
        // Paze se nejdriv zvednou, pak klesnou: latka v podpazi se slozi do sikmych zahybu.
        let arm = 30.0 - 22.0 * smoothstep(0.04, 0.2, f) + 58.0 * smoothstep(0.24, 0.58, f);
        let body = Body::new(arm, sway);
        let gust = 420.0 * smoothstep(0.1, 0.3, f) * (1.0 - smoothstep(0.5, 0.66, f));
        // Jemnejsi kroky na konci: jinak by se latka vlastni vahou natahla.
        let substeps = if f < 0.55 { 10 } else { 30 };
        let h = 1.0 / 60.0 / substeps as f32;
        let inv = 1.0 / (h * h);
        let damp = (if f < 0.7 { 0.985f32 } else { 0.91 }).powf(10.0 / substeps as f32 * 0.1);
        let g = 981.0 * smoothstep(0.0, 0.1, f);
        let mut old = self.p.clone();
        let pairs = self.close_pairs();
        for _ in 0..substeps {
            for i in 0..self.p.len() {
                self.v[i].y -= g * h;
                // Nahodne postrceni rozbije soumernost zahybu.
                let p = self.p[i];
                self.v[i].z += gust * h * noise(p.x * 0.09 + 3.0 * f, p.y * 0.05 + 9.0);
                self.v[i].x += gust * 0.6 * h * noise(p.y * 0.07 + 5.0, p.z * 0.06 + 4.0 * f);
                old[i] = self.p[i];
                self.p[i] += self.v[i] * h;
            }
            for l in &self.links {
                let (a, b) = (l.a as usize, l.b as usize);
                let d = self.p[a] - self.p[b];
                let len = d.len();
                if len < 1e-6 {
                    continue;
                }
                let c = (len - l.rest) / (2.0 + l.soft * inv) / len;
                self.p[a] -= d * c;
                self.p[b] += d * c;
            }
            for &(a, b) in &pairs {
                let (a, b) = (a as usize, b as usize);
                let d = self.p[a] - self.p[b];
                let len = d.len();
                if len < GAP && len > 1e-5 {
                    let c = (GAP - len) * 0.25 / len;
                    self.p[a] += d * c;
                    self.p[b] -= d * c;
                }
            }
            for i in 0..self.p.len() {
                // Prurez neni presna vzdalenost a paze se hybe, proto rezerva.
                self.slack[i] -= (self.p[i] - old[i]).len() * 1.5 + 0.05;
                if self.slack[i] <= 0.0 {
                    match body.push(self.p[i]) {
                        Ok((q, n)) => {
                            let m = q - old[i];
                            let slide = m - n * m.dot(n);
                            self.p[i] = q - slide * 0.6;
                        }
                        Err(d) => self.slack[i] = d * 0.7,
                    }
                }
                let v = (self.p[i] - old[i]) * (1.0 / h) * damp;
                let s = v.len();
                self.v[i] = if s > 300.0 { v * (300.0 / s) } else { v };
            }
        }
        self.frame += 1;
        self.frame < FRAMES
    }

    fn step_flat(&mut self) -> bool {
        const LENGTH: u32 = 150;
        let up = self.pose.up();
        let substeps = 12;
        let h = 1.0 / 60.0 / substeps as f32;
        let inv = 1.0 / (h * h);
        let damp = if self.frame < 90 { 0.997f32 } else { 0.98 };
        let mut old = self.p.clone();
        for _ in 0..substeps {
            for i in 0..self.p.len() {
                self.v[i].z -= 700.0 * up * h;
                old[i] = self.p[i];
                self.p[i] += self.v[i] * h;
            }
            for l in &self.links {
                let (a, b) = (l.a as usize, l.b as usize);
                let d = self.p[a] - self.p[b];
                let len = d.len();
                if len < 1e-6 {
                    continue;
                }
                let c = (len - l.rest) / (2.0 + l.soft * inv) / len;
                self.p[a] -= d * c;
                self.p[b] += d * c;
            }
            for i in 0..self.p.len() {
                // Spodni dil lezi na stole, horni na spodnim.
                let top = self.home[i].1 as f32 * up;
                let (lo, hi) = if top < 0.0 { (0.5, 0.75) } else if top > 0.0 { (0.95, 9.0) } else { (0.6, 9.0) };
                let z = self.p[i].z * up;
                if z < lo || z > hi {
                    let slide = self.p[i] - old[i];
                    let grip = if top < 0.0 { 0.97 } else { 0.9 };
                    self.p[i] -= v3(slide.x, slide.y, 0.0) * grip;
                    self.p[i].z = z.clamp(lo, hi) * up;
                }
                let v = (self.p[i] - old[i]) * (1.0 / h) * damp;
                let s = v.len();
                self.v[i] = if s > 200.0 { v * (200.0 / s) } else { v };
            }
        }
        self.frame += 1;
        self.frame < LENGTH
    }

    /// Prumerne protazeni latky, 0 je presne podle strihu.
    pub fn stretch(&self) -> f32 {
        let (mut sum, mut n) = (0.0, 0.0);
        for l in self.links.iter().filter(|l| l.soft < 1e-7) {
            let d = self.p[l.a as usize] - self.p[l.b as usize];
            // Jen nitky svisle, na tech visi vaha.
            if d.y.abs() > d.len() * 0.9 {
                sum += d.len() / l.rest - 1.0;
                n += 1.0;
            }
        }
        sum / n
    }

    pub fn speed(&self) -> f32 {
        self.v.iter().map(|v| v.len()).sum::<f32>() / self.v.len() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Cut;

    #[test]
    fn cloth_settles_on_the_body() {
        let m = crate::pattern::tshirt(Cut::Regular, 2.2, 1);
        let mut c = Cloth::new(&m, 1, Pose::Ghost, 9e-4);
        while c.step() {}
        let body = Body::new(66.0, 0.0);
        assert!(c.p.iter().all(|p| p.x.is_finite() && p.len() < 120.0), "latka uletela");
        assert!(c.p.iter().all(|p| body.dist(*p) > -0.5), "latka je v tele");
        assert!(c.speed() < 6.0, "latka se nehybe: {}", c.speed());
        assert!(c.stretch().abs() < 0.03, "latka je natazena o {}", c.stretch());
        let low = c.p.iter().map(|p| p.y).fold(0.0, f32::min);
        assert!(low < -62.0 && low > -80.0, "lem je v {low}");
    }

    #[test]
    fn flat_lay_stays_on_the_table() {
        for pose in [Pose::FlatFront, Pose::FlatBack] {
            let m = crate::pattern::tshirt(Cut::Oversized, 2.2, 1);
            let mut c = Cloth::new(&m, 1, pose, 6e-4);
            while c.step() {}
            let z: Vec<f32> = c.p.iter().map(|p| p.z * pose.up()).collect();
            assert!(z.iter().all(|z| *z > 0.4 && *z < 7.0), "vyska mimo stul");
            assert!(c.speed() < 6.0, "latka se nehybe: {}", c.speed());
        }
    }
}
