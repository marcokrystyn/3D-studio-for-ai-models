//! Strom obalovych kvadru nad trojuhelniky (SAH) a pruseciky s paprskem.

use crate::math::*;

#[derive(Clone, Copy)]
struct Node {
    lo: V3,
    /// Prvni trojuhelnik listu, nebo pravy potomek.
    at: u32,
    hi: V3,
    /// Pocet trojuhelniku listu; 0 znamena vnitrni uzel.
    n: u16,
}

#[derive(Clone, Copy)]
struct Tri {
    a: V3,
    e1: V3,
    e2: V3,
    id: u32,
}

/// Ctyri potomci vedle sebe, prekladac je testuje jednou vektorovou instrukci.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Quad {
    lo: [[f32; 4]; 3],
    hi: [[f32; 4]; 3],
    at: [u32; 4],
    /// 0 je vnitrni uzel, jinak pocet trojuhelniku listu.
    n: [u32; 4],
}

pub struct Bvh {
    quads: Vec<Quad>,
    tris: Vec<Tri>,
}

#[derive(Clone, Copy)]
pub struct Hit {
    pub t: f32,
    pub u: f32,
    pub v: f32,
    pub id: u32,
}

const BINS: usize = 12;

impl Bvh {
    pub fn new(p: &[V3], idx: &[[u32; 3]]) -> Bvh {
        let mut tris: Vec<Tri> = idx
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let [a, b, c] = t.map(|v| p[v as usize]);
                Tri { a, e1: b - a, e2: c - a, id: i as u32 }
            })
            .collect();
        let mut nodes = Vec::with_capacity(tris.len());
        let n = tris.len();
        build(&mut nodes, &mut tris, 0, n);
        let mut quads = vec![];
        collapse(&nodes, 0, &mut quads);
        Bvh { quads, tris }
    }

    #[inline]
    fn trace<const ANY: bool>(&self, o: V3, d: V3, tmax: f32) -> Option<Hit> {
        let inv = [1.0 / d.x, 1.0 / d.y, 1.0 / d.z];
        let org = [o.x, o.y, o.z];
        let mut best = Hit { t: tmax, u: 0.0, v: 0.0, id: u32::MAX };
        let mut stack = [(0u32, 0.0f32); 64];
        let mut sp = 0;
        let mut at = 0u32;
        loop {
            let q = &self.quads[at as usize];
            let mut near = [0.0f32; 4];
            let mut far = [best.t; 4];
            for k in 0..3 {
                let (from, to) = if inv[k] < 0.0 { (&q.hi[k], &q.lo[k]) } else { (&q.lo[k], &q.hi[k]) };
                for i in 0..4 {
                    near[i] = hi(near[i], (from[i] - org[k]) * inv[k]);
                    far[i] = lo(far[i], (to[i] - org[k]) * inv[k]);
                }
            }
            let base = sp;
            for i in 0..4 {
                if near[i] > far[i] {
                    continue;
                }
                if q.n[i] > 0 {
                    for t in &self.tris[q.at[i] as usize..(q.at[i] + q.n[i]) as usize] {
                        let pv = d.cross(t.e2);
                        let det = t.e1.dot(pv);
                        if det.abs() < 1e-12 {
                            continue;
                        }
                        let k = 1.0 / det;
                        let s = o - t.a;
                        let u = s.dot(pv) * k;
                        if !(0.0..=1.0).contains(&u) {
                            continue;
                        }
                        let r = s.cross(t.e1);
                        let v = d.dot(r) * k;
                        if v < 0.0 || u + v > 1.0 {
                            continue;
                        }
                        let dist = t.e2.dot(r) * k;
                        if dist > 1e-3 && dist < best.t {
                            best = Hit { t: dist, u, v, id: t.id };
                            if ANY {
                                return Some(best);
                            }
                        }
                    }
                } else {
                    // Nejblizsi potomek zustava na vrcholu zasobniku.
                    let mut j = sp;
                    while j > base && stack[j - 1].1 < near[i] {
                        stack[j] = stack[j - 1];
                        j -= 1;
                    }
                    stack[j] = (q.at[i], near[i]);
                    sp += 1;
                }
            }
            loop {
                if sp == 0 {
                    return (best.id != u32::MAX).then_some(best);
                }
                sp -= 1;
                if stack[sp].1 <= best.t {
                    at = stack[sp].0;
                    break;
                }
            }
        }
    }

    pub fn hit(&self, o: V3, d: V3, tmax: f32) -> Option<Hit> {
        self.trace::<false>(o, d, tmax)
    }

    pub fn blocked(&self, o: V3, d: V3, tmax: f32) -> bool {
        self.trace::<true>(o, d, tmax).is_some()
    }
}

fn collapse(nodes: &[Node], root: usize, out: &mut Vec<Quad>) -> u32 {
    let size = |i: usize| area(nodes[i].lo, nodes[i].hi);
    let mut kids = vec![root];
    while kids.len() < 4 {
        // Rozbali se nejvetsi vnitrni potomek.
        let Some(k) = (0..kids.len())
            .filter(|&k| nodes[kids[k]].n == 0)
            .max_by(|&a, &b| size(kids[a]).total_cmp(&size(kids[b])))
        else {
            break;
        };
        let i = kids.swap_remove(k);
        kids.extend([i + 1, nodes[i].at as usize]);
    }
    let id = out.len();
    // Prazdne misto ma obraceny kvadr, ktery nic netrefi.
    out.push(Quad { lo: [[1e30; 4]; 3], hi: [[-1e30; 4]; 3], at: [0; 4], n: [1; 4] });
    for (k, &i) in kids.iter().enumerate() {
        let n = nodes[i];
        for a in 0..3 {
            out[id].lo[a][k] = n.lo.axis(a);
            out[id].hi[a][k] = n.hi.axis(a);
        }
        out[id].n[k] = n.n as u32;
        out[id].at[k] = if n.n > 0 { n.at } else { collapse(nodes, i, out) };
    }
    id as u32
}

fn area(lo: V3, hi: V3) -> f32 {
    let d = hi - lo;
    d.x * d.y + d.y * d.z + d.z * d.x
}

fn mid(t: &Tri) -> V3 {
    t.a + (t.e1 + t.e2) * (1.0 / 3.0)
}

fn grow(b: &mut (V3, V3), t: &Tri) {
    for p in [t.a, t.a + t.e1, t.a + t.e2] {
        b.0 = b.0.min(p);
        b.1 = b.1.max(p);
    }
}

fn build(nodes: &mut Vec<Node>, tris: &mut [Tri], from: usize, to: usize) -> u32 {
    const INF: (V3, V3) = (v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9));
    let (mut b, mut c) = (INF, INF);
    for t in &tris[from..to] {
        grow(&mut b, t);
        let m = mid(t);
        c = (c.0.min(m), c.1.max(m));
    }
    let id = nodes.len() as u32;
    let count = to - from;
    nodes.push(Node { lo: b.0, hi: b.1, at: from as u32, n: count as u16 });
    if count <= 2 {
        return id;
    }
    let mut best = (count as f32 * area(b.0, b.1), 3usize, 0.0f32);
    for ax in 0..3 {
        let (lo, hi) = (c.0.axis(ax), c.1.axis(ax));
        if hi - lo < 1e-5 {
            continue;
        }
        let k = BINS as f32 / (hi - lo);
        let mut bins = [(INF, 0usize); BINS];
        for t in &tris[from..to] {
            let i = (((mid(t).axis(ax) - lo) * k) as usize).min(BINS - 1);
            grow(&mut bins[i].0, t);
            bins[i].1 += 1;
        }
        for s in 1..BINS {
            let join = |r: std::ops::Range<usize>| {
                bins[r].iter().fold((INF, 0), |a, b| (((a.0).0.min((b.0).0), (a.0).1.max((b.0).1)), a.1 + b.1))
            };
            let (l, r) = (join(0..s), join(s..BINS));
            if l.1 == 0 || r.1 == 0 {
                continue;
            }
            let cost = area(b.0, b.1) * 1.2 + area((l.0).0, (l.0).1) * l.1 as f32 + area((r.0).0, (r.0).1) * r.1 as f32;
            if cost < best.0 || (count > 8 && best.1 == 3) {
                best = (cost, ax, lo + s as f32 / k);
            }
        }
    }
    let (_, ax, cut) = best;
    let split = if ax == 3 {
        if count <= 8 {
            return id;
        }
        from + count / 2
    } else {
        let mut i = from;
        for j in from..to {
            if mid(&tris[j]).axis(ax) < cut {
                tris.swap(i, j);
                i += 1;
            }
        }
        if i == from || i == to { from + count / 2 } else { i }
    };
    nodes[id as usize].n = 0;
    build(nodes, tris, from, split);
    let right = build(nodes, tris, split, to);
    nodes[id as usize].at = right;
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_same_hits_as_brute_force() {
        let mut r = Rng::new(3);
        let mut p = vec![];
        let mut t = vec![];
        for i in 0..400u32 {
            let c = v3(r.f(), r.f(), r.f()) * 10.0;
            for _ in 0..3 {
                p.push(c + v3(r.f(), r.f(), r.f()));
            }
            t.push([i * 3, i * 3 + 1, i * 3 + 2]);
        }
        let all = Bvh::new(&p, &t);
        let single: Vec<Bvh> = t.iter().map(|t| Bvh::new(&p, &[*t])).collect();
        let mut hits = 0;
        for _ in 0..500 {
            let o = v3(r.f(), r.f(), r.f()) * 30.0 - v3(10.0, 10.0, 10.0);
            let d = (v3(r.f(), r.f(), r.f()) * 10.0 - o).norm();
            let want = single.iter().filter_map(|b| b.hit(o, d, 1e9)).map(|h| h.t).fold(1e9, f32::min);
            let got = all.hit(o, d, 1e9).map_or(1e9, |h| h.t);
            assert!((want - got).abs() < 1e-4);
            assert_eq!(all.blocked(o, d, 1e9), want < 1e9);
            hits += (want < 1e9) as u32;
        }
        assert!(hits > 50);
    }
}
