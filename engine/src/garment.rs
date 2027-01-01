//! Z ustalene latky udela hladkou sit k vykresleni.

use crate::math::*;
use crate::cloth::Pose;
use crate::pattern::{zone, Cut, Mesh2, Side};
use std::collections::HashMap;

pub struct Garment {
    pub cut: Cut,
    pub pose: Pose,
    pub p: Vec<V3>,
    pub n: Vec<V3>,
    pub uv: Vec<[f32; 2]>,
    pub tris: Vec<[u32; 3]>,
    pub side: Vec<Side>,
}

/// Loopovo deleni: kazdy trojuhelnik na ctyri a vyhlazeni.
/// Souradnice strihu se hladi stejne jako tvar, jinak by se potisk vlnil. Ve svu,
/// kde se dily lisi, zustavaji na miste.
fn subdivide(p: &[V3], uv: &[[f32; 2]], tris: &[[u32; 3]], side: &[Side]) -> Garment {
    let mut mask = vec![0u8; p.len()];
    for (t, &s) in tris.iter().zip(side) {
        for v in t {
            mask[*v as usize] |= if s == Side::Front { 1 } else { 2 };
        }
    }
    let flat: Vec<V3> = uv.iter().map(|u| v3(u[0], u[1], 0.0)).collect();
    let mut edge: HashMap<(u32, u32), (u32, [u32; 2])> = HashMap::new();
    for t in tris {
        for e in 0..3 {
            let (a, b, c) = (t[e], t[(e + 1) % 3], t[(e + 2) % 3]);
            let n = edge.entry((a.min(b), a.max(b))).or_insert((0, [c, c]));
            n.1[(n.0 as usize).min(1)] = c;
            n.0 += 1;
        }
    }
    let mut keys: Vec<_> = edge.keys().copied().collect();
    keys.sort_unstable();
    let mut ring = vec![(V3::ZERO, 0u32); p.len()];
    let mut rim = vec![(V3::ZERO, 0u32); p.len()];
    for k in &keys {
        for (a, b) in [(k.0, k.1), (k.1, k.0)] {
            let r = &mut ring[a as usize];
            r.0 += p[b as usize];
            r.1 += 1;
            if edge[k].0 == 1 {
                let r = &mut rim[a as usize];
                r.0 += p[b as usize];
                r.1 += 1;
            }
        }
    }
    let mut flat_ring = vec![V3::ZERO; p.len()];
    for k in &keys {
        flat_ring[k.0 as usize] += flat[k.1 as usize];
        flat_ring[k.1 as usize] += flat[k.0 as usize];
    }
    let weight = |n: u32| {
        let c = 0.375 + 0.25 * (std::f32::consts::TAU / n as f32).cos();
        (0.625 - c * c) / n as f32
    };
    let mut np: Vec<V3> = (0..p.len())
        .map(|i| {
            if rim[i].1 == 2 {
                return p[i] * 0.75 + rim[i].0 * 0.125;
            }
            let b = weight(ring[i].1);
            p[i] * (1.0 - ring[i].1 as f32 * b) + ring[i].0 * b
        })
        .collect();
    let mut nuv: Vec<[f32; 2]> = (0..p.len())
        .map(|i| {
            if rim[i].1 > 0 || mask[i] == 3 {
                return uv[i];
            }
            let b = weight(ring[i].1);
            let q = flat[i] * (1.0 - ring[i].1 as f32 * b) + flat_ring[i] * b;
            [q.x, q.y]
        })
        .collect();
    let mut at = HashMap::new();
    for k in keys {
        let (n, o) = edge[&k];
        let (a, b) = (k.0 as usize, k.1 as usize);
        at.insert(k, np.len() as u32);
        np.push(if n == 1 {
            (p[a] + p[b]) * 0.5
        } else {
            (p[a] + p[b]) * 0.375 + (p[o[0] as usize] + p[o[1] as usize]) * 0.125
        });
        let m = (flat[a] + flat[b]) * 0.5;
        let q = if n == 1 || (mask[a] == 3 && mask[b] == 3) {
            m
        } else {
            m * 0.75 + (flat[o[0] as usize] + flat[o[1] as usize]) * 0.125
        };
        nuv.push([q.x, q.y]);
    }
    let mut nt = vec![];
    let mut ns = vec![];
    for (t, &s) in tris.iter().zip(side) {
        let m: [u32; 3] = std::array::from_fn(|e| {
            let (a, b) = (t[e], t[(e + 1) % 3]);
            at[&(a.min(b), a.max(b))]
        });
        nt.extend([[t[0], m[0], m[2]], [m[0], t[1], m[1]], [m[2], m[1], t[2]], m]);
        ns.extend([s; 4]);
    }
    Garment { cut: Cut::Regular, pose: Pose::Ghost, n: vec![], p: np, uv: nuv, tris: nt, side: ns }
}

fn normals(p: &[V3], tris: &[[u32; 3]]) -> Vec<V3> {
    let mut n = vec![V3::ZERO; p.len()];
    for t in tris {
        let [a, b, c] = t.map(|v| p[v as usize]);
        let f = (b - a).cross(c - a);
        for v in t {
            n[*v as usize] += f;
        }
    }
    n.into_iter().map(V3::norm).collect()
}

impl Garment {
    pub fn new(m: &Mesh2, p: &[V3], pose: Pose) -> Garment {
        let mut g = subdivide(p, &m.uv, &m.tris, &m.side);
        (g.cut, g.pose) = (m.cut, pose);
        let rib_width = m.cut.spec().rib;
        g.n = normals(&g.p, &g.tris);
        let mut sd = vec![Side::Front; g.p.len()];
        for (t, &s) in g.tris.iter().zip(&g.side) {
            for v in t {
                sd[*v as usize] = s;
            }
        }
        // Zebrovany limec a zalozeny lem vystupuji nad latku.
        for i in 0..g.p.len() {
            let z = zone(g.cut, sd[i], g.uv[i][0], g.uv[i][1]);
            let k = (z.neck / rib_width).clamp(0.0, 1.0);
            let rib = 0.3 * (1.0 - k.powi(6)) * (0.6 + 0.4 * (k * std::f32::consts::PI).sin());
            let hem = 0.1 * (1.0 - smoothstep(2.4, 3.0, z.hem.min(z.cuff)));
            g.p[i] += g.n[i] * (rib + hem);
        }
        g.n = normals(&g.p, &g.tris);
        g.edge_thickness(&sd);
        g
    }

    /// Okraje dostanou tloustku, jinak by latka vypadala jako papir.
    fn edge_thickness(&mut self, sd: &[Side]) {
        let mut edges: HashMap<(u32, u32), (u32, u32, u32, Side)> = HashMap::new();
        for (t, &s) in self.tris.iter().zip(&self.side) {
            for e in 0..3 {
                let (a, b) = (t[e], t[(e + 1) % 3]);
                edges.entry((a.min(b), a.max(b))).or_insert((0, a, b, s)).0 += 1;
            }
        }
        let mut rim: Vec<_> = edges.into_values().filter(|e| e.0 == 1).collect();
        rim.sort_unstable_by_key(|e| (e.1, e.2));
        let mut inner: HashMap<u32, u32> = HashMap::new();
        for (_, a, b, s) in rim {
            let [ia, ib] = [a, b].map(|v| {
                *inner.entry(v).or_insert_with(|| {
                    let i = v as usize;
                    let z = zone(self.cut, sd[i], self.uv[i][0], self.uv[i][1]);
                    let w = if z.neck < 1.0 { 0.45 } else { 0.2 };
                    self.p.push(self.p[i] - self.n[i] * w);
                    self.n.push(-self.n[i]);
                    self.uv.push(self.uv[i]);
                    self.p.len() as u32 - 1
                })
            });
            self.tris.extend([[b, a, ia], [b, ia, ib]]);
            self.side.extend([s, s]);
        }
    }
}
