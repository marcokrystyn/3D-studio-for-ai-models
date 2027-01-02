//! Quadric error edge collapse.

use crate::mesh::{Mesh, V3};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashSet};

/// Symmetric 4x4 matrix: xx xy xz xw yy yz yw zz zw ww.
type Quadric = [f64; 10];

fn plane(n: V3, p: V3, weight: f64) -> Quadric {
    let ([a, b, c], d) = (n.0, -n.dot(p));
    [a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|v| v * weight)
}

fn error(q: &Quadric, p: V3) -> f64 {
    let [x, y, z] = p.0;
    q[0] * x * x
        + 2.0 * (q[1] * x * y + q[2] * x * z + q[3] * x)
        + q[4] * y * y
        + 2.0 * (q[5] * y * z + q[6] * y)
        + q[7] * z * z
        + 2.0 * q[8] * z
        + q[9]
}

fn best(q: &Quadric, a: V3, b: V3) -> (f64, V3) {
    let (r0, r1, r2) = (V3([q[0], q[1], q[2]]), V3([q[1], q[4], q[5]]), V3([q[2], q[5], q[7]]));
    let det = r0.dot(r1.cross(r2));
    let mid = (a + b) * 0.5;
    let scale = (q[0] + q[4] + q[7]).powi(3);
    if det.abs() > 1e-6 * scale {
        let w = V3([-q[3], -q[6], -q[8]]);
        let p = (r1.cross(r2) * w.0[0] + r2.cross(r0) * w.0[1] + r0.cross(r1) * w.0[2]) * (1.0 / det);
        if (p - mid).len() < (a - b).len() * 2.0 {
            return (error(q, p).max(0.0), p);
        }
    }
    [a, b, mid]
        .into_iter()
        .map(|p| (error(q, p).max(0.0), p))
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .unwrap()
}

#[derive(PartialEq)]
struct Step {
    cost: f64,
    a: u32,
    b: u32,
    stamp: [u32; 2],
    to: V3,
}
impl Eq for Step {}
impl Ord for Step {
    fn cmp(&self, o: &Step) -> Ordering {
        o.cost.total_cmp(&self.cost).then(o.a.cmp(&self.a)).then(o.b.cmp(&self.b))
    }
}
impl PartialOrd for Step {
    fn partial_cmp(&self, o: &Step) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// Reduces the mesh to at most `target` faces, as far as its topology allows.
pub fn decimate(m: &mut Mesh, target: usize) {
    if m.f.len() <= target {
        return;
    }
    let mut q = vec![[0.0; 10]; m.v.len()];
    let mut faces: Vec<Vec<u32>> = vec![vec![]; m.v.len()];
    for f in 0..m.f.len() {
        let c = m.cross(f);
        let k = plane(c.unit(), m.v[m.f[f][0] as usize], c.len());
        for i in m.f[f] {
            q[i as usize].iter_mut().zip(k).for_each(|(a, b)| *a += b);
            faces[i as usize].push(f as u32);
        }
    }
    // Open borders hold their shape through planes that stand on them.
    for h in crate::mesh::HalfEdge::new(m).boundary {
        let (f, k) = (h as usize / 3, h as usize % 3);
        let (a, b) = (m.f[f][k] as usize, m.f[f][(k + 1) % 3] as usize);
        let e = m.v[b] - m.v[a];
        let p = plane(e.cross(m.cross(f)).unit(), m.v[a], e.dot(e) * 10.0);
        for i in [a, b] {
            q[i].iter_mut().zip(p).for_each(|(a, b)| *a += b);
        }
    }
    let mut stamp = vec![0u32; m.v.len()];
    let mut dead = vec![false; m.f.len()];
    let mut heap = BinaryHeap::new();
    let push = |heap: &mut BinaryHeap<Step>, q: &[Quadric], v: &[V3], stamp: &[u32], a: u32, b: u32| {
        let (a, b) = (a.min(b), a.max(b));
        let sum = std::array::from_fn(|i| q[a as usize][i] + q[b as usize][i]);
        let (cost, to) = best(&sum, v[a as usize], v[b as usize]);
        heap.push(Step {
            cost,
            a,
            b,
            stamp: [stamp[a as usize], stamp[b as usize]],
            to,
        });
    };
    let mut seen = HashSet::new();
    for t in &m.f {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if seen.insert([a.min(b), a.max(b)]) {
                push(&mut heap, &q, &m.v, &stamp, a, b);
            }
        }
    }
    let mut left = m.f.len();
    let ring = |m: &Mesh, faces: &[Vec<u32>], i: u32| {
        let mut r: Vec<u32> = faces[i as usize]
            .iter()
            .flat_map(|&f| m.f[f as usize])
            .filter(|&j| j != i)
            .collect();
        r.sort_unstable();
        r.dedup();
        r
    };
    while left > target {
        let Some(s) = heap.pop() else { break };
        let (a, b) = (s.a as usize, s.b as usize);
        if s.stamp != [stamp[a], stamp[b]] {
            continue;
        }
        let shared: Vec<u32> = faces[a].iter().copied().filter(|f| faces[b].contains(f)).collect();
        // Link condition: anything else would pinch the surface.
        let other = ring(m, &faces, s.b);
        let common = ring(m, &faces, s.a).iter().filter(|i| other.binary_search(i).is_ok()).count();
        if shared.is_empty() || common != shared.len() {
            continue;
        }
        let turns = [a, b].iter().any(|&i| {
            faces[i].iter().filter(|f| !shared.contains(f)).any(|&f| {
                let old = m.cross(f as usize);
                let t = m.f[f as usize].map(|j| if j as usize == i { s.to } else { m.v[j as usize] });
                let new = (t[1] - t[0]).cross(t[2] - t[0]);
                new.unit().dot(old.unit()) < 0.2 || new.len() < 1e-12
            })
        });
        if turns {
            continue;
        }
        for &f in &shared {
            dead[f as usize] = true;
            for i in m.f[f as usize] {
                faces[i as usize].retain(|&g| g != f);
            }
        }
        left -= shared.len();
        let moved = std::mem::take(&mut faces[b]);
        for &f in &moved {
            m.f[f as usize] = m.f[f as usize].map(|i| if i == s.b { s.a } else { i });
        }
        faces[a].extend(moved);
        let sum = q[b];
        q[a].iter_mut().zip(sum).for_each(|(x, y)| *x += y);
        m.v[a] = s.to;
        if !m.color.is_empty() {
            let (x, y) = (m.color[a], m.color[b]);
            m.color[a] = std::array::from_fn(|i| ((x[i] as u16 + y[i] as u16) / 2) as u8);
        }
        stamp[a] += 1;
        stamp[b] += 1;
        for i in ring(m, &faces, s.a) {
            push(&mut heap, &q, &m.v, &stamp, s.a, i);
        }
    }
    let mut d = dead.iter();
    m.f.retain(|_| !*d.next().unwrap());
    m.compact();
}
