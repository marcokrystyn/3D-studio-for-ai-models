//! Surface of a scalar field by marching tetrahedra. Unlike marching cubes it
//! has no ambiguous cases, so the result is always a closed manifold as long as
//! the field is negative on the border of the grid.

use super::{Mesh, V3, v3};
use std::collections::HashMap;

pub struct Grid {
    pub n: [usize; 3],
    pub origin: V3,
    pub step: f64,
}

impl Grid {
    pub fn len(&self) -> usize {
        self.n.iter().product()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n[1] + y) * self.n[0] + x
    }
    pub fn point(&self, i: usize) -> V3 {
        let [nx, ny, _] = self.n;
        self.origin + v3((i % nx) as f64, (i / nx % ny) as f64, (i / nx / ny) as f64) * self.step
    }
}

/// Six tetrahedra around the main diagonal of a cube. Bit 0 is x, 1 is y, 2 is z.
/// All of them have the same orientation.
const TETS: [[usize; 4]; 6] = [[0, 1, 3, 7], [0, 3, 2, 7], [0, 2, 6, 7], [0, 6, 4, 7], [0, 4, 5, 7], [0, 5, 1, 7]];

/// Triangles around the part where `value > 0`, facing away from it.
pub fn extract(g: &Grid, value: &[f32]) -> Mesh {
    let mut m = Mesh::default();
    let mut at: HashMap<[u32; 2], u32> = HashMap::new();
    let mut cut = |m: &mut Mesh, a: usize, b: usize| {
        let (a, b) = (a.min(b), a.max(b));
        *at.entry([a as u32, b as u32]).or_insert_with(|| {
            let (va, vb) = (value[a] as f64, value[b] as f64);
            // Keep away from the corners so that no triangle collapses.
            let t = (va / (va - vb)).clamp(0.05, 0.95);
            m.v.push(g.point(a) * (1.0 - t) + g.point(b) * t);
            m.v.len() as u32 - 1
        })
    };
    let [nx, ny, nz] = g.n;
    for z in 0..nz.saturating_sub(1) {
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let c: [usize; 8] = std::array::from_fn(|k| g.index(x + (k & 1), y + (k >> 1 & 1), z + (k >> 2)));
                let inside = c.iter().filter(|&&i| value[i] > 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                for t in TETS {
                    let p = t.map(|k| c[k]);
                    let (mut i, mut o) = (vec![], vec![]);
                    for (k, &q) in p.iter().enumerate() {
                        if value[q] > 0.0 { i.push(k) } else { o.push(k) }
                    }
                    // Parity of the permutation (inside corners first) decides the winding.
                    let order: Vec<usize> = i.iter().chain(&o).copied().collect();
                    let odd = (0..4)
                        .flat_map(|a| (a + 1..4).map(move |b| (a, b)))
                        .filter(|&(a, b)| order[a] > order[b])
                        .count()
                        % 2
                        == 1;
                    let q = |k: usize| p[order[k]];
                    let mut tris = match i.len() {
                        1 => vec![[cut(&mut m, q(0), q(1)), cut(&mut m, q(0), q(2)), cut(&mut m, q(0), q(3))]],
                        3 => vec![[cut(&mut m, q(0), q(3)), cut(&mut m, q(1), q(3)), cut(&mut m, q(2), q(3))]],
                        2 => {
                            let e = [
                                cut(&mut m, q(0), q(2)),
                                cut(&mut m, q(0), q(3)),
                                cut(&mut m, q(1), q(3)),
                                cut(&mut m, q(1), q(2)),
                            ];
                            vec![[e[0], e[1], e[2]], [e[0], e[2], e[3]]]
                        }
                        _ => continue,
                    };
                    if odd {
                        tris.iter_mut().for_each(|t| t.swap(1, 2));
                    }
                    m.f.extend(tris);
                }
            }
        }
    }
    m
}
