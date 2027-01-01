//! Strih tricka v centimetrech. Pocatek je u krku v ose tricka, x doprava
//! z pohledu zepredu, y nahoru. Predni a zadni dil maji stejny obrys, lisi se
//! jen vykrojem krku. Rukavy jsou soucasti dilu a sev prurameniku se kresli.

use crate::math::{smoothstep, Rng};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Rozmery jednoho strihu ve velikosti L.
pub struct Spec {
    pub neck_half: f32,
    pub neck_front: f32,
    pub neck_back: f32,
    pub vee: bool,
    pub rib: f32,
    pub hem_y: f32,
    pub shoulder: (f32, f32),
    pub underarm: (f32, f32),
    pub sleeve_dir: (f32, f32),
    pub sleeve_len: f32,
    pub cuff: f32,
    /// Stredy potisku v cm pod nejvyssim bodem ramene.
    pub front_center: f32,
    pub back_center: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cut {
    Regular,
    Oversized,
    Slim,
    Cropped,
    Vneck,
}

pub const CUTS: [Cut; 5] = [Cut::Regular, Cut::Oversized, Cut::Slim, Cut::Cropped, Cut::Vneck];

const REGULAR: Spec = Spec {
    neck_half: 9.4, neck_front: 10.2, neck_back: 2.2, vee: false, rib: 2.1, hem_y: -71.0,
    shoulder: (24.0, -5.0), underarm: (26.5, -28.5), sleeve_dir: (0.866, -0.5), sleeve_len: 22.0, cuff: 18.5,
    front_center: 37.0, back_center: 35.0,
};
static SPECS: [Spec; 5] = [
    REGULAR,
    // Siroky, spadle rameno, delsi a sirsi rukav, silnejsi limec.
    Spec {
        neck_half: 9.6, neck_front: 9.4, rib: 2.6, hem_y: -74.0,
        shoulder: (28.0, -5.6), underarm: (30.5, -32.0), sleeve_dir: (0.82, -0.572), sleeve_len: 24.0, cuff: 21.0,
        front_center: 38.0, back_center: 37.0, ..REGULAR
    },
    Spec {
        neck_half: 9.0, neck_front: 10.4, rib: 1.8, hem_y: -70.0,
        shoulder: (22.0, -4.8), underarm: (24.5, -27.0), sleeve_len: 19.0, cuff: 16.0,
        front_center: 36.0, back_center: 34.0, ..REGULAR
    },
    Spec {
        neck_front: 9.6, hem_y: -56.0,
        shoulder: (26.0, -5.2), underarm: (28.3, -29.5), sleeve_len: 20.5, cuff: 19.5,
        front_center: 30.0, back_center: 28.0, ..REGULAR
    },
    Spec { neck_front: 16.0, vee: true, rib: 1.7, front_center: 40.0, ..REGULAR },
];

impl Cut {
    pub fn spec(self) -> &'static Spec {
        &SPECS[self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Front,
    Back,
}

/// Vyska okraje krku v dane vzdalenosti od osy.
pub fn neck_y(cut: Cut, side: Side, x: f32) -> f32 {
    let c = cut.spec();
    let t = (x.abs() / c.neck_half).min(1.0);
    if side == Side::Front && c.vee {
        return -c.neck_front * (1.0 - t.powf(1.2));
    }
    let depth = if side == Side::Front { c.neck_front } else { c.neck_back };
    -depth * (1.0 - t.powf(2.2)).max(0.0).powf(0.5)
}

/// Kde v dilu lezi bod a jak daleko ma k okrajum a svum.
#[derive(Clone, Copy, Default)]
pub struct Zone {
    pub neck: f32,
    pub neck_along: f32,
    pub hem: f32,
    pub cuff: f32,
    /// Zaporne na tele, kladne na rukavu.
    pub armhole: f32,
    /// Vzdalenost od ramenniho svu smerem dolu.
    pub shoulder: f32,
    /// Podel rukavu od ramene a kolmo od horni hrany rukavu.
    pub sleeve_s: f32,
    pub sleeve_t: f32,
}

type Piece = ((f32, f32), (f32, f32), f32, f32, f32);

fn neck_curve(cut: Cut, side: Side) -> &'static [Piece; 30] {
    static CURVES: OnceLock<[[[Piece; 30]; 2]; 5]> = OnceLock::new();
    &CURVES.get_or_init(|| {
        CUTS.map(|cut| [Side::Front, Side::Back].map(|side| {
            let at = |i: usize| {
                let x = cut.spec().neck_half * (i as f32 / 30.0 * std::f32::consts::FRAC_PI_2).sin();
                (x, neck_y(cut, side, x))
            };
            let mut run = 0.0;
            std::array::from_fn(|i| {
                let (p, q) = (at(i), at(i + 1));
                let e = (q.0 - p.0, q.1 - p.1);
                let l2 = e.0 * e.0 + e.1 * e.1;
                run += l2.sqrt();
                (p, e, l2, run - l2.sqrt(), l2.sqrt())
            })
        }))
    })[cut as usize][side as usize]
}

pub fn zone(cut: Cut, side: Side, x: f32, y: f32) -> Zone {
    let c = cut.spec();
    let ax = x.abs();
    let (dx, dy) = c.sleeve_dir;
    let (rx, ry) = (ax - c.shoulder.0, y - c.shoulder.1);
    let s = rx * dx + ry * dy;
    let t = -(rx * -dy + ry * dx);
    // Pruramenik se mirne prohyba k telu.
    let k = ((c.shoulder.1 - y) / (c.shoulder.1 - c.underarm.1)).clamp(0.0, 1.0);
    let line = c.shoulder.0 + (c.underarm.0 - c.shoulder.0) * k - 2.6 * (k * std::f32::consts::PI).sin();
    let mut neck = 9801.0f32;
    let mut along = 0.0;
    if ax < c.neck_half + 5.0 && y > -c.neck_front - 5.0 {
        // (zacatek, smer, delka na druhou, ubehnuta vzdalenost, delka)
        for &(p, e, l2, run, l) in neck_curve(cut, side) {
            let (qx, qy) = (ax - p.0, y - p.1);
            let u = ((qx * e.0 + qy * e.1) / l2).clamp(0.0, 1.0);
            let d = (qx - e.0 * u).powi(2) + (qy - e.1 * u).powi(2);
            if d < neck {
                neck = d;
                along = run + l * u;
            }
        }
        neck = neck.sqrt();
    }
    let slope = (c.shoulder.1) / (c.shoulder.0 - c.neck_half);
    Zone {
        neck: neck.min(99.0),
        neck_along: along * x.signum(),
        hem: y - c.hem_y,
        cuff: if ax > line { c.sleeve_len - s } else { 99.0 },
        armhole: ax - line,
        shoulder: if ax < c.shoulder.0 { slope * (ax - c.neck_half) - y } else { 99.0 },
        sleeve_s: s,
        sleeve_t: t,
    }
}

#[derive(Clone)]
pub struct Mesh2 {
    pub cut: Cut,
    /// Souradnice ve strihu.
    pub uv: Vec<[f32; 2]>,
    pub tris: Vec<[u32; 3]>,
    pub side: Vec<Side>,
    /// Vzdalenost od svu, podle ni se dil na zacatku nafoukne.
    pub seam: Vec<f32>,
    pub vside: Vec<i8>,
}

fn walk(out: &mut Vec<(f32, f32)>, pts: &[(f32, f32)], h: f32) {
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = (l / h).round().max(1.0) as usize;
        for i in 0..n {
            let t = i as f32 / n as f32;
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
}

fn curve(p: [(f32, f32); 4], n: usize) -> Vec<(f32, f32)> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let c = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            (
                (0..4).map(|k| c[k] * p[k].0).sum(),
                (0..4).map(|k| c[k] * p[k].1).sum(),
            )
        })
        .collect()
}

/// Prevzorkuje lomenou caru na stejne dlouhe useky.
fn even(pts: &[(f32, f32)], h: f32) -> Vec<(f32, f32)> {
    let mut run = vec![0.0f32];
    for w in pts.windows(2) {
        run.push(run.last().unwrap() + ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt());
    }
    let total = *run.last().unwrap();
    let n = (total / h).round().max(1.0) as usize;
    let mut k = 0;
    (0..=n)
        .map(|i| {
            let at = total * i as f32 / n as f32;
            while k + 2 < run.len() && run[k + 1] < at {
                k += 1;
            }
            let t = ((at - run[k]) / (run[k + 1] - run[k]).max(1e-6)).clamp(0.0, 1.0);
            (
                pts[k].0 + (pts[k + 1].0 - pts[k].0) * t,
                pts[k].1 + (pts[k + 1].1 - pts[k].1) * t,
            )
        })
        .collect()
}

fn inside(poly: &[(f32, f32)], p: (f32, f32)) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

fn seg_dist(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    let (ex, ey) = (b.0 - a.0, b.1 - a.1);
    let u = (((p.0 - a.0) * ex + (p.1 - a.1) * ey) / (ex * ex + ey * ey).max(1e-9)).clamp(0.0, 1.0);
    ((p.0 - a.0 - ex * u).powi(2) + (p.1 - a.1 - ey * u).powi(2)).sqrt()
}

/// Delaunayova triangulace (Bowyer-Watson s prochazenim po sousedech).
fn delaunay(p: &[(f64, f64)]) -> Vec<[u32; 3]> {
    const NONE: u32 = u32::MAX;
    let n = p.len();
    let mut pts = p.to_vec();
    pts.extend([(-9000.0, -9000.0), (9000.0, -9000.0), (0.0, 9000.0)]);
    let orient = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let mut tri: Vec<[u32; 3]> = vec![[n as u32, n as u32 + 1, n as u32 + 2]];
    let mut nb: Vec<[u32; 3]> = vec![[NONE; 3]];
    let mut dead = vec![false];
    let mut last = 0usize;
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| {
        let (gx, gy) = ((p[i].0 / 4.0).floor() as i64, (p[i].1 / 4.0).floor() as i64);
        (gy, if gy & 1 == 0 { gx } else { -gx })
    });
    for i in order {
        let q = pts[i];
        let mut t = last;
        'walk: loop {
            for e in 0..3 {
                let (a, b) = (pts[tri[t][e] as usize], pts[tri[t][(e + 1) % 3] as usize]);
                if orient(a, b, q) < 0.0 && nb[t][e] != NONE {
                    t = nb[t][e] as usize;
                    continue 'walk;
                }
            }
            break;
        }
        let mut stack = vec![t];
        let mut bad = vec![];
        dead[t] = true;
        let mut rim: Vec<(u32, u32, u32)> = vec![];
        while let Some(t) = stack.pop() {
            bad.push(t);
            for e in 0..3 {
                let o = nb[t][e];
                if o != NONE && dead[o as usize] {
                    continue;
                }
                let hit = o != NONE && {
                    let [a, b, c] = tri[o as usize].map(|v| pts[v as usize]);
                    let (ax, ay, bx, by, cx, cy) = (a.0 - q.0, a.1 - q.1, b.0 - q.0, b.1 - q.1, c.0 - q.0, c.1 - q.1);
                    let det = (ax * ax + ay * ay) * (bx * cy - cx * by) - (bx * bx + by * by) * (ax * cy - cx * ay)
                        + (cx * cx + cy * cy) * (ax * by - bx * ay);
                    det > 0.0
                };
                if hit {
                    dead[o as usize] = true;
                    stack.push(o as usize);
                } else {
                    rim.push((tri[t][e], tri[t][(e + 1) % 3], o));
                }
            }
        }
        let mut from: HashMap<u32, u32> = HashMap::new();
        let mut fresh = vec![];
        for &(a, b, o) in &rim {
            let id = match bad.pop() {
                Some(id) => {
                    dead[id] = false;
                    tri[id] = [a, b, i as u32];
                    nb[id] = [o, NONE, NONE];
                    id
                }
                None => {
                    tri.push([a, b, i as u32]);
                    nb.push([o, NONE, NONE]);
                    dead.push(false);
                    tri.len() - 1
                }
            };
            if o != NONE {
                let o = o as usize;
                for e in 0..3 {
                    if tri[o][e] == b && tri[o][(e + 1) % 3] == a {
                        nb[o][e] = id as u32;
                    }
                }
            }
            from.insert(a, id as u32);
            fresh.push(id);
        }
        for &id in &fresh {
            let next = from[&tri[id][1]];
            nb[id][1] = next;
            nb[next as usize][2] = id as u32;
        }
        last = fresh[0];
    }
    (0..tri.len())
        .filter(|&t| !dead[t] && tri[t].iter().all(|&v| (v as usize) < n))
        .map(|t| tri[t])
        .collect()
}

/// Polotovar tricka: dva dily spojene ve svech do jedne site.
pub fn tshirt(cut: Cut, h: f32, seed: u64) -> Mesh2 {
    let c = cut.spec();
    let (n, s, u) = (c.neck_half, c.shoulder, c.underarm);
    let top_cuff = (s.0 + c.sleeve_dir.0 * c.sleeve_len, s.1 + c.sleeve_dir.1 * c.sleeve_len);
    let low_cuff = (top_cuff.0 + c.sleeve_dir.1 * c.cuff, top_cuff.1 - c.sleeve_dir.0 * c.cuff);
    let mut rng = Rng::new(seed);
    // Prava polovina svu: od krku pres rameno k manzete, podpazi a bok k lemu.
    let top = even(
        &[
            vec![(n, 0.0)],
            curve([(n + 1.0, -0.3), (n + (s.0 - n) * 0.52, s.1 * 0.52), (s.0 - 1.5, s.1 * 0.8), (s.0 + 3.0, s.1 - 1.6)], 16),
            vec![top_cuff],
        ]
        .concat(),
        h,
    );
    let low = even(
        &[
            vec![low_cuff],
            curve([(u.0 + 3.7, u.1 - 1.3), (u.0 + 1.1, u.1 + 0.3), (u.0 - 0.1, u.1 - 1.1), (u.0 - 0.2, u.1 - 4.5)], 12),
            vec![(u.0 - 0.6, (u.1 + c.hem_y) * 0.5), (u.0 + 0.1, c.hem_y)],
        ]
        .concat(),
        h,
    );
    let mut uv: Vec<[f32; 2]> = vec![];
    let mut seams: Vec<Vec<(f32, f32)>> = vec![];
    let mut ids: HashMap<(i32, i32), u32> = HashMap::new();
    let key = |p: (f32, f32)| ((p.0 * 1000.0).round() as i32, (p.1 * 1000.0).round() as i32);
    for m in [1.0f32, -1.0] {
        for s in [&top, &low] {
            let s: Vec<_> = s.iter().map(|p| (p.0 * m, p.1)).collect();
            for p in &s {
                ids.insert(key(*p), uv.len() as u32);
                uv.push([p.0, p.1]);
            }
            seams.push(s);
        }
    }
    let shared = uv.len();
    let mut seam = vec![0.0; shared];
    let mut vside = vec![0i8; shared];
    let mut tris = vec![];
    let mut side = vec![];
    for sd in [Side::Front, Side::Back] {
        let neck = even(
            &(0..=60)
                .map(|i| {
                    let a = (i as f32 / 60.0 - 0.5) * std::f32::consts::PI;
                    let x = n * a.sin();
                    (x, neck_y(cut, sd, x))
                })
                .collect::<Vec<_>>(),
            h * 0.8,
        );
        let mut ring: Vec<(f32, f32)> = vec![];
        ring.extend(&neck[..neck.len() - 1]);
        ring.extend(&seams[0]);
        walk(&mut ring, &[*seams[0].last().unwrap(), seams[1][0]], h);
        ring.extend(&seams[1]);
        walk(&mut ring, &[*seams[1].last().unwrap(), *seams[3].last().unwrap()], h);
        ring.extend(seams[3].iter().rev());
        walk(&mut ring, &[seams[3][0], *seams[2].last().unwrap()], h);
        ring.extend(seams[2].iter().rev());
        let mut clean: Vec<(f32, f32)> = vec![];
        for p in ring {
            if clean.iter().rev().take(2).chain(clean.first()).all(|q| key(*q) != key(p)) {
                clean.push(p);
            }
        }
        let ring = clean;
        let mut pts = ring.clone();
        let rows = ((6.0 - c.hem_y) / (h * 0.866)) as i32;
        for r in 0..rows {
            let y = 2.0 - r as f32 * h * 0.866;
            let cols = ((top_cuff.0 + 3.0) / h) as i32;
            for c in -cols..=cols {
                let x = (c as f32 + if r & 1 == 1 { 0.5 } else { 0.0 }) * h;
                let p = (x + (rng.f() - 0.5) * h * 0.35, y + (rng.f() - 0.5) * h * 0.35);
                if inside(&ring, p) && (0..ring.len()).all(|i| seg_dist(ring[i], ring[(i + 1) % ring.len()], p) > h * 0.55) {
                    pts.push(p);
                }
            }
        }
        // Nepatrny posun brani degenerovanym pripadum na rovnych okrajich.
        let d: Vec<(f64, f64)> = pts
            .iter()
            .map(|p| (p.0 as f64 + (rng.f() as f64 - 0.5) * 1e-4, p.1 as f64 + (rng.f() as f64 - 0.5) * 1e-4))
            .collect();
        let global: Vec<u32> = pts
            .iter()
            .map(|p| {
                *ids.get(&key(*p)).unwrap_or(&u32::MAX)
            })
            .collect::<Vec<_>>()
            .into_iter()
            .enumerate()
            .map(|(i, g)| {
                if g != u32::MAX {
                    return g;
                }
                let p = pts[i];
                uv.push([p.0, p.1]);
                vside.push(if sd == Side::Front { 1 } else { -1 });
                seam.push(
                    seams
                        .iter()
                        .flat_map(|s| s.windows(2))
                        .map(|w| seg_dist(w[0], w[1], p))
                        .fold(99.0, f32::min),
                );
                uv.len() as u32 - 1
            })
            .collect();
        for t in delaunay(&d) {
            let c = t.iter().fold((0.0, 0.0), |c, &v| (c.0 + pts[v as usize].0 / 3.0, c.1 + pts[v as usize].1 / 3.0));
            let [a, b, e] = t.map(|v| pts[v as usize]);
            let area = (b.0 - a.0) * (e.1 - a.1) - (b.1 - a.1) * (e.0 - a.0);
            if !inside(&ring, c) || area.abs() < 1e-3 * h * h {
                continue;
            }
            let g = t.map(|v| global[v as usize]);
            tris.push(if sd == Side::Front { g } else { [g[0], g[2], g[1]] });
            side.push(sd);
        }
    }
    Mesh2 { cut, uv, tris, side, seam, vside }
}

/// Zeber u krku je mensi nez vykroj, proto krk drzi tvar.
pub fn tightness(cut: Cut, side: Side, x: f32, y: f32) -> f32 {
    let z = zone(cut, side, x, y);
    let rib = cut.spec().rib;
    1.0 - 0.07 * (1.0 - smoothstep(rib * 0.7, rib * 1.3, z.neck))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_are_sewn_and_cover_the_outline() {
        CUTS.into_iter().for_each(check);
    }

    fn check(cut: Cut) {
        let m = tshirt(cut, 1.6, 1);
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        let mut area = 0.0;
        for t in &m.tris {
            let [a, b, c] = t.map(|v| m.uv[v as usize]);
            area += ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0;
            for e in 0..3 {
                let (a, b) = (t[e], t[(e + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        assert!(edges.values().all(|&n| n <= 2), "{cut:?}: sit musi byt plocha bez vetveni");
        // Otevrene smi byt jen krk, lem a dve manzety: kazdy okraj je uzavrena smycka.
        let open: Vec<_> = edges.iter().filter(|(_, &n)| n == 1).map(|(e, _)| *e).collect();
        let mut parent: HashMap<u32, u32> = HashMap::new();
        fn root(p: &mut HashMap<u32, u32>, v: u32) -> u32 {
            let q = *p.entry(v).or_insert(v);
            if q == v { v } else { let r = root(p, q); p.insert(v, r); r }
        }
        for (a, b) in &open {
            let (ra, rb) = (root(&mut parent, *a), root(&mut parent, *b));
            parent.insert(ra, rb);
        }
        let keys: Vec<u32> = parent.keys().copied().collect();
        let loops: std::collections::HashSet<u32> = keys.into_iter().map(|v| root(&mut parent, v)).collect();
        assert_eq!(loops.len(), 4, "{cut:?}: krk, lem a dve manzety");
        let c = cut.spec();
        let want = -4.0 * c.underarm.0 * c.hem_y;
        assert!(area > want * 0.95 && area < want * 1.35, "{cut:?}: plocha {area}, trup {want}");
    }
}
