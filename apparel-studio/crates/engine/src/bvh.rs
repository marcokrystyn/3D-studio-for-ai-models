//! Bounding volume tree over the triangles of a mesh.

use crate::mesh::{Mesh, V3};

struct Node {
    lo: V3,
    hi: V3,
    /// Leaf: first item. Inner node: right child, the left one follows directly.
    at: u32,
    count: u32,
}

pub struct Bvh<'a> {
    mesh: &'a Mesh,
    nodes: Vec<Node>,
    items: Vec<u32>,
}

fn overlap(a: V3, b: V3, lo: V3, hi: V3) -> bool {
    (0..3).all(|i| a.0[i] <= hi.0[i] && b.0[i] >= lo.0[i])
}

pub fn tri_bounds(t: [V3; 3]) -> (V3, V3) {
    (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]))
}

impl<'a> Bvh<'a> {
    pub fn new(mesh: &'a Mesh) -> Bvh<'a> {
        let mid: Vec<V3> = (0..mesh.f.len())
            .map(|f| mesh.tri(f).into_iter().fold(V3::default(), |a, b| a + b))
            .collect();
        let mut b = Bvh {
            mesh,
            nodes: vec![],
            items: (0..mesh.f.len() as u32).collect(),
        };
        if !mesh.f.is_empty() {
            b.split(0, mesh.f.len(), &mid);
        }
        b
    }

    fn split(&mut self, from: usize, to: usize, mid: &[V3]) {
        let (mut lo, mut hi) = tri_bounds(self.mesh.tri(self.items[from] as usize));
        for &i in &self.items[from..to] {
            let (a, b) = tri_bounds(self.mesh.tri(i as usize));
            (lo, hi) = (lo.min(a), hi.max(b));
        }
        let me = self.nodes.len();
        self.nodes.push(Node {
            lo,
            hi,
            at: from as u32,
            count: (to - from) as u32,
        });
        if to - from <= 4 {
            return;
        }
        let d = (hi - lo).0;
        let axis = if d[0] >= d[1] && d[0] >= d[2] {
            0
        } else if d[1] >= d[2] {
            1
        } else {
            2
        };
        let half = (from + to) / 2;
        self.items[from..to].select_nth_unstable_by(half - from, |&a, &b| {
            mid[a as usize].0[axis].total_cmp(&mid[b as usize].0[axis]).then(a.cmp(&b))
        });
        self.split(from, half, mid);
        self.nodes[me].at = self.nodes.len() as u32;
        self.nodes[me].count = 0;
        self.split(half, to, mid);
    }

    fn visit(&self, mut enter: impl FnMut(V3, V3) -> bool, mut face: impl FnMut(u32)) {
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = vec![0u32];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n as usize];
            if !enter(node.lo, node.hi) {
                continue;
            }
            if node.count > 0 {
                let at = node.at as usize;
                self.items[at..at + node.count as usize].iter().for_each(|&f| face(f));
            } else {
                stack.extend([node.at, n + 1]);
            }
        }
    }

    /// Faces whose boxes touch the given box.
    pub fn touching(&self, lo: V3, hi: V3, mut face: impl FnMut(u32)) {
        self.visit(
            |a, b| overlap(a, b, lo, hi),
            |f| {
                let (a, b) = tri_bounds(self.mesh.tri(f as usize));
                if overlap(a, b, lo, hi) {
                    face(f)
                }
            },
        );
    }

    /// Every hit of a ray as (distance, face).
    pub fn hits(&self, o: V3, d: V3, mut hit: impl FnMut(f64, u32)) {
        let inv = d.0.map(|c| 1.0 / c);
        self.visit(
            |lo, hi| {
                let (mut near, mut far) = (0.0f64, f64::MAX);
                for i in 0..3 {
                    if d.0[i] == 0.0 {
                        if o.0[i] < lo.0[i] || o.0[i] > hi.0[i] {
                            return false;
                        }
                        continue;
                    }
                    let (a, b) = ((lo.0[i] - o.0[i]) * inv[i], (hi.0[i] - o.0[i]) * inv[i]);
                    (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
                }
                near <= far * (1.0 + 1e-12)
            },
            |f| {
                let [a, b, c] = self.mesh.tri(f as usize);
                let (e1, e2) = (b - a, c - a);
                let p = d.cross(e2);
                let det = e1.dot(p);
                if det.abs() < 1e-18 {
                    return;
                }
                let s = o - a;
                let u = s.dot(p) / det;
                let q = s.cross(e1);
                let v = d.dot(q) / det;
                let t = e2.dot(q) / det;
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 {
                    hit(t, f)
                }
            },
        );
    }
}

/// Do two triangles cross? Triangles that share a vertex only count when an edge
/// of one passes through the inside of the other.
pub fn cross(m: &Mesh, f: usize, g: usize) -> bool {
    let shared = m.f[f].iter().filter(|i| m.f[g].contains(i)).count();
    if shared >= 2 {
        return false;
    }
    let pierce = |f: usize, g: usize| {
        let [a, b, c] = m.tri(g);
        let n = m.cross(g);
        (0..3).any(|k| {
            let (i, j) = (m.f[f][k], m.f[f][(k + 1) % 3]);
            if m.f[g].contains(&i) || m.f[g].contains(&j) {
                return false;
            }
            let (p, q) = (m.v[i as usize], m.v[j as usize]);
            let (dp, dq) = ((p - a).dot(n), (q - a).dot(n));
            if dp * dq >= 0.0 {
                return false;
            }
            let x = p + (q - p) * (dp / (dp - dq));
            let e = 1e-9 * n.dot(n);
            [(a, b), (b, c), (c, a)].iter().all(|&(s, t)| (t - s).cross(x - s).dot(n) > e)
        })
    };
    pierce(f, g) || pierce(g, f)
}
