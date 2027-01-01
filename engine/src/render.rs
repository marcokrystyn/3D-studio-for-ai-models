//! Sledovani paprsku ve fotostudiu: tri softboxy, zed a latka s jemnym vlasem.

use crate::bvh::Bvh;
use crate::fabric::{height, look, Print};
use crate::garment::Garment;
use crate::math::*;
use crate::pattern::zone;
use std::f32::consts::PI;

/// Hodnoty na pixel: svetlo (3), barva povrchu (3), normala (3), vzdalenost.
pub const CHANNELS: usize = 10;

struct Light {
    c: V3,
    u: V3,
    v: V3,
    n: V3,
    area: f32,
    e: V3,
}

fn softbox(c: V3, at: V3, w: f32, h: f32, e: V3) -> Light {
    let n = (at - c).norm();
    let u = v3(0.0, 1.0, 0.0).cross(n).norm();
    let v = n.cross(u);
    Light { c, u: u * w, v: v * h, n, area: w * h, e }
}

pub struct Scene {
    g: Garment,
    bvh: Bvh,
    half: V3,
    lights: Vec<Light>,
    sky: f32,
    wall: f32,
    eye: V3,
    look: V3,
    w: usize,
    h: usize,
    scale: f32,
    fp: f32,
}

/// Sila svetel vuci zakladnimu studiu (1 = zaklad).
#[derive(Clone, Copy)]
pub struct Rig {
    pub key: f32,
    pub fill: f32,
    pub top: f32,
    pub sky: f32,
}

pub struct Paint<'a> {
    pub base: V3,
    pub wall: V3,
    pub prints: &'a [Print],
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Front,
    Back,
    Left,
    Right,
    ThreeQuarter,
}

impl View {
    fn degrees(self) -> f32 {
        match self {
            View::Front => 0.0,
            View::Back => 180.0,
            View::Left => -90.0,
            View::Right => 90.0,
            View::ThreeQuarter => -33.0,
        }
    }
}

struct Surface {
    p: V3,
    ng: V3,
    ns: V3,
    albedo: V3,
    sheen: f32,
    thin: f32,
}

impl Scene {
    pub fn new(mut g: Garment, view: View) -> Scene {
        let (s, c) = view.degrees().to_radians().sin_cos();
        let turn = |p: V3| v3(c * p.x + s * p.z, p.y, c * p.z - s * p.x);
        for p in g.p.iter_mut().chain(g.n.iter_mut()) {
            *p = turn(*p);
        }
        let (lo, hi) = g.p.iter().fold((V3::ONE * 1e9, V3::ONE * -1e9), |b, p| (b.0.min(*p), b.1.max(*p)));
        let mid = (lo + hi) * 0.5;
        for p in &mut g.p {
            *p -= mid;
        }
        let half = (hi - lo) * 0.5;
        Scene {
            bvh: Bvh::new(&g.p, &g.tris),
            g,
            half,
            lights: vec![],
            sky: 1.0,
            wall: -half.z - 9.0,
            look: V3::ZERO,
            eye: V3::ZERO,
            w: 0,
            h: 0,
            scale: 0.0,
            fp: 0.0,
        }
    }

    /// Kamera a svetla. Da se menit bez nove pripravy trika.
    pub fn shoot(&mut self, w: usize, h: usize, zoom: f32, rig: Rig) {
        let half = self.half;
        let (fw, fh) = (w as f32, h as f32);
        let want = (half.y * 1.13).max(half.x * 1.13 * fh / fw) / zoom;
        let tan = 0.19;
        let dist = want / tan + half.z * 0.5;
        let target = if zoom > 1.0 { v3(0.0, half.y * 0.45, 0.0) } else { V3::ZERO };
        self.eye = target + v3(0.0, 2.0, dist);
        self.look = (target - self.eye).norm();
        let o = V3::ZERO;
        self.lights = vec![
            softbox(v3(-205.0, 105.0, 55.0), o, 70.0, 130.0, v3(1.0, 0.985, 0.965) * (19.0 * rig.key)),
            softbox(v3(190.0, 20.0, 130.0), o, 140.0, 170.0, v3(0.94, 0.97, 1.0) * (1.7 * rig.fill)),
            softbox(v3(60.0, 190.0, 30.0), o, 130.0, 70.0, V3::ONE * (4.0 * rig.top)),
        ];
        self.sky = rig.sky;
        (self.w, self.h) = (w, h);
        self.scale = tan / (fh * 0.5);
        self.fp = self.scale * dist;
    }

    fn surface(&self, o: V3, d: V3, paint: &Paint, primary: bool) -> Option<Surface> {
        let tw = if d.z < -1e-5 { (self.wall - o.z) / d.z } else { 1e9 };
        let Some(hit) = self.bvh.hit(o, d, tw) else {
            return (tw < 900.0).then(|| Surface {
                p: o + d * tw,
                ng: v3(0.0, 0.0, 1.0),
                ns: v3(0.0, 0.0, 1.0),
                albedo: paint.wall,
                sheen: 0.0,
                thin: 0.0,
            });
        };
        let t = self.g.tris[hit.id as usize];
        let side = self.g.side[hit.id as usize];
        let (a, b, c) = (1.0 - hit.u - hit.v, hit.u, hit.v);
        let [pa, pb, pc] = t.map(|v| self.g.p[v as usize]);
        let [na, nb, nc] = t.map(|v| self.g.n[v as usize]);
        let [ta, tb, tc] = t.map(|v| self.g.uv[v as usize]);
        let (x, y) = (ta[0] * a + tb[0] * b + tc[0] * c, ta[1] * a + tb[1] * b + tc[1] * c);
        let mut ng = (pb - pa).cross(pc - pa).norm();
        let mut ns = (na * a + nb * b + nc * c).norm();
        let outside = ng.dot(d) < 0.0;
        if primary {
            // Smery rustu x a y strihu na povrchu, podle nich se nakloni normala.
            let (e1, e2) = (pb - pa, pc - pa);
            let (u1, v1, u2, v2) = (tb[0] - ta[0], tb[1] - ta[1], tc[0] - ta[0], tc[1] - ta[1]);
            let det = u1 * v2 - u2 * v1;
            if det.abs() > 1e-7 {
                let tu = ((e1 * v2 - e2 * v1) * (1.0 / det)).norm();
                let tv = ((e2 * u1 - e1 * u2) * (1.0 / det)).norm();
                let e = (self.fp * 0.5).max(0.015);
                let h0 = height(side, x, y, self.fp);
                let hu = (height(side, x + e, y, self.fp) - h0) / e;
                let hv = (height(side, x, y + e, self.fp) - h0) / e;
                ns = (ns - tu * hu - tv * hv).norm();
            }
        }
        if !outside {
            ng = -ng;
            ns = -ns;
        }
        if ns.dot(d) > -0.02 {
            ns = (ns - d * (ns.dot(d) + 0.05)).norm();
        }
        if !primary {
            // V odrazech detail neni videt, staci barva latky.
            return Some(Surface { p: o + d * hit.t, ng, ns, albedo: paint.base, sheen: 0.0, thin: 0.1 });
        }
        let z = zone(side, x, y);
        let m = look(paint.base, paint.prints, side, x, y, &z, outside);
        Some(Surface { p: o + d * hit.t, ng, ns, albedo: m.albedo, sheen: m.sheen, thin: m.thin })
    }

    /// Odraz latky krat pi: rozptyl, pruchod skrz a jemny vlas na hrane.
    fn bsdf(s: &Surface, wo: V3, wi: V3) -> V3 {
        let (nl, nv) = (s.ns.dot(wi), s.ns.dot(wo).max(0.02));
        if s.ng.dot(wi) <= 0.0 || nl <= 0.0 {
            return if nl < 0.0 && s.ng.dot(wi) < 0.0 { s.albedo * s.thin } else { V3::ZERO };
        }
        // Oren-Nayar pro hrubou bavlnu.
        let cos = wo.dot(wi) - nl * nv;
        let t = if cos > 0.0 { cos / nl.max(nv) } else { cos };
        let mut f = s.albedo * ((1.0 - s.thin) * (0.86 + 0.36 * t).max(0.0));
        if s.sheen > 0.0 {
            let nh = s.ns.dot((wo + wi).norm()).clamp(0.0, 1.0);
            let sin = (1.0 - nh * nh).max(0.0).sqrt();
            let inv = 1.0 / 0.42f32;
            let d = (2.0 + inv) * sin.powf(inv) * 0.5;
            let v = 0.25 / (nl + nv - nl * nv);
            let tint = V3::ONE * 0.05 + s.albedo * 0.35;
            f += tint * (s.sheen * d * v);
        }
        f
    }

    fn direct(&self, s: &Surface, wo: V3, l: &Light, rng: &mut Rng) -> V3 {
        let q = l.c + l.u * (rng.f() - 0.5) + l.v * (rng.f() - 0.5);
        let d = q - s.p;
        let r2 = d.dot(d);
        let r = r2.sqrt();
        let wi = d * (1.0 / r);
        let cl = -l.n.dot(wi);
        if cl <= 0.0 {
            return V3::ZERO;
        }
        let f = Scene::bsdf(s, wo, wi);
        if f == V3::ZERO {
            return f;
        }
        let up = if s.ng.dot(wi) > 0.0 { 0.02 } else { -0.02 };
        if self.bvh.blocked(s.p + s.ng * up, wi, r - 0.1) {
            return V3::ZERO;
        }
        f.mul(l.e) * (s.ns.dot(wi).abs() * cl * l.area / (r2 * PI))
    }

    fn sky(&self, d: V3) -> V3 {
        v3(0.96, 0.98, 1.0) * ((0.34 + 0.2 * d.y) * self.sky)
    }

    fn trace(&self, o: V3, d: V3, paint: &Paint, rng: &mut Rng, aov: &mut [f32]) -> V3 {
        let (mut o, mut d) = (o, d);
        let mut sum = V3::ZERO;
        let mut k = V3::ONE;
        let mut cap = V3::ONE * 6.0;
        for bounce in 0..3 {
            let Some(s) = self.surface(o, d, paint, bounce == 0) else {
                sum += k.mul(self.sky(d));
                break;
            };
            if bounce == 0 {
                cap = (s.albedo + V3::ONE * 0.02) * 7.0;
                let put = [s.albedo.x, s.albedo.y, s.albedo.z, s.ns.x, s.ns.y, s.ns.z, (s.p - o).len()];
                for (a, b) in aov.iter_mut().zip(put) {
                    *a += b;
                }
            }
            let wo = -d;
            if bounce == 0 {
                // Hlavni svetlo vzdy, z doplnkovych jedno nahodne.
                sum += self.direct(&s, wo, &self.lights[0], rng);
                let i = 1 + (rng.f() < 0.5) as usize;
                sum += self.direct(&s, wo, &self.lights[i], rng) * 2.0;
            } else {
                let i = (rng.f() * self.lights.len() as f32) as usize;
                sum += k.mul(self.direct(&s, wo, &self.lights[i], rng)) * self.lights.len() as f32;
            }
            if bounce == 2 {
                // Dalsi odrazy uz jen odhadem okolniho svetla.
                sum += k.mul(s.albedo) * (0.3 * self.sky);
                break;
            }
            let (r, phi) = (rng.f().sqrt(), rng.f() * 2.0 * PI);
            let (t, b) = s.ns.basis();
            let up = (1.0 - r * r).max(0.0).sqrt();
            let mut wi = t * (r * phi.cos()) + b * (r * phi.sin()) + s.ns * up;
            let mut weight = 1.0;
            if s.thin > 0.0 {
                let through = rng.f() < 0.15;
                weight = 1.0 / if through { 0.15 } else { 0.85 };
                if through {
                    wi = -wi;
                }
            }
            k = k.mul(Scene::bsdf(&s, wo, wi)) * weight;
            // Slabe odrazy se pocitaji jen obcas, zato s vetsi vahou. Pod tretinu
            // to nesmi klesnout, jinak jsou na cerne latce svetle tecky.
            let keep = (k.lum() * 4.0).clamp(0.35, 1.0);
            if rng.f() >= keep {
                break;
            }
            k = k * (1.0 / keep);
            let side = if s.ng.dot(wi) > 0.0 { 0.02 } else { -0.02 };
            o = s.p + s.ng * side;
            d = wi;
        }
        // Omezeni vzacnych prilis jasnych vzorku.
        sum.min(cap)
    }

    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// Vykresli radky `y0..y1`, `spp` vzorku na pixel.
    pub fn rows(&self, paint: &Paint, y0: usize, y1: usize, spp: u32, seed: u64) -> Vec<f32> {
        let mut out = vec![0.0; (y1 - y0) * self.w * CHANNELS];
        let right = self.look.cross(v3(0.0, 1.0, 0.0)).norm();
        let up = right.cross(self.look);
        for y in y0..y1 {
            for x in 0..self.w {
                let mut rng = Rng::new(seed.wrapping_add((y * self.w + x) as u64 * 7919));
                let at = ((y - y0) * self.w + x) * CHANNELS;
                let px = &mut out[at..at + CHANNELS];
                let (head, aov) = px.split_at_mut(3);
                let mut done = 0;
                let shift = (rng.f(), rng.f());
                for i in 0..spp {
                    // Ciste zdi staci par vzorku, zbytek vyhladi vyvolani.
                    if i == 4 && aov[2 + 3] >= 3.999 {
                        break;
                    }
                    done += 1;
                    // Rovnomerna posloupnost R2: i prvni ctyri vzorky pokryji cely pixel.
                    let jx = (shift.0 + (i + 1) as f32 * 0.754_877_7).fract();
                    let jy = (shift.1 + (i + 1) as f32 * 0.569_840_3).fract();
                    let sx = (x as f32 + jx - self.w as f32 * 0.5) * self.scale;
                    let sy = (self.h as f32 * 0.5 - y as f32 - jy) * self.scale;
                    let d = (self.look + right * sx + up * sy).norm();
                    let c = self.trace(self.eye, d, paint, &mut rng, aov);
                    head[0] += c.x;
                    head[1] += c.y;
                    head[2] += c.z;
                }
                px.iter_mut().for_each(|v| *v /= done as f32);
            }
        }
        out
    }
}

/// Odstrani zrno podle hran v barve, normale a hloubce a prevede na sRGB.
pub fn develop(px: &[f32], w: usize, h: usize, spp: u32, exposure: f32) -> Vec<u8> {
    let n = w * h;
    let at = |i: usize, c: usize| px[i * CHANNELS + c];
    let alb = |i: usize| v3(at(i, 3), at(i, 4), at(i, 5)).max(V3::ONE * 0.008);
    let mut light: Vec<V3> = (0..n)
        .map(|i| {
            let a = alb(i);
            v3(at(i, 0) / a.x, at(i, 1) / a.y, at(i, 2) / a.z)
        })
        .collect();
    let normal: Vec<V3> = (0..n).map(|i| v3(at(i, 6), at(i, 7), at(i, 8))).collect();
    let depth: Vec<f32> = (0..n).map(|i| at(i, 9)).collect();
    const K: [f32; 3] = [0.375, 0.25, 0.0625];
    let noise = 1.9 / (spp as f32).sqrt();
    for pass in 0..4 {
        let step = 1i32 << pass;
        let tol = noise / (1 << pass) as f32;
        let src = light.clone();
        // Jas k porovnani se bere z okoli, jinak by zrno chranilo samo sebe.
        let guide: Vec<f32> = (0..n)
            .map(|i| {
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                let (mut sum, mut weight) = (0.0, 0.0);
                for yy in (y - 1).max(0)..=(y + 1).min(h as i32 - 1) {
                    for xx in (x - 1).max(0)..=(x + 1).min(w as i32 - 1) {
                        let j = yy as usize * w + xx as usize;
                        let d = normal[i] - normal[j];
                        let k = 1.0 / (1.0 + d.dot(d) * 60.0 + (depth[i] - depth[j]).abs());
                        sum += src[j].lum() * k;
                        weight += k;
                    }
                }
                sum / weight
            })
            .collect();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let i = y as usize * w + x as usize;
                let (nn, z, mine) = (normal[i], depth[i], guide[i]);
                let lum = mine.max(0.06);
                let (mut sum, mut weight) = (V3::ZERO, 0.0);
                for dy in -2i32..=2 {
                    let yy = y + dy * step;
                    if yy < 0 || yy >= h as i32 {
                        continue;
                    }
                    for dx in -2i32..=2 {
                        let xx = x + dx * step;
                        if xx < 0 || xx >= w as i32 {
                            continue;
                        }
                        let j = yy as usize * w + xx as usize;
                        let q = src[j];
                        let dn = nn - normal[j];
                        let e = dn.dot(dn) * 160.0
                            + (z - depth[j]).abs() * 0.5 / step as f32
                            + (mine - guide[j]).abs() / (lum * tol);
                        if e > 8.0 {
                            continue;
                        }
                        // Levna nahrada exp(-e).
                        let f = 1.0 - e * 0.125;
                        let f = f * f * f * f;
                        let k = K[dx.unsigned_abs() as usize] * K[dy.unsigned_abs() as usize] * f * f;
                        sum += q * k;
                        weight += k;
                    }
                }
                light[i] = sum * (1.0 / weight);
            }
        }
    }
    let mut out = Vec::with_capacity(n * 4);
    let mut rng = Rng::new(9);
    for i in 0..n {
        let c = light[i].mul(alb(i)) * exposure;
        for v in [c.x, c.y, c.z] {
            // Jemne stlaceni nejvyssich jasu, jako na fotografii.
            let v = if v > 0.7 { 0.7 + 0.3 * (1.0 - (-(v - 0.7) / 0.3).exp()) } else { v.max(0.0) };
            let s = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
            out.push((s * 255.0 + rng.f()).min(255.0) as u8);
        }
        out.push(255);
    }
    out
}
