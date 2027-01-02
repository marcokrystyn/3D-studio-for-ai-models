//! Operations that change the shape on purpose.

use crate::mesh::{HalfEdge, Mesh, V3, next_half};

/// Taubin smoothing: evens out noise without shrinking the model.
pub fn smooth(m: &mut Mesh, rounds: usize) {
    let mut ring: Vec<Vec<u32>> = vec![vec![]; m.v.len()];
    for t in &m.f {
        for k in 0..3 {
            ring[t[k] as usize].extend([t[(k + 1) % 3], t[(k + 2) % 3]]);
        }
    }
    for r in &mut ring {
        r.sort_unstable();
        r.dedup();
    }
    for _ in 0..rounds {
        for k in [0.5, -0.53] {
            m.v = (0..m.v.len())
                .map(|i| {
                    let p = m.v[i];
                    if ring[i].is_empty() {
                        return p;
                    }
                    let c = ring[i].iter().fold(V3::default(), |s, &j| s + m.v[j as usize]) * (1.0 / ring[i].len() as f64);
                    p + (c - p) * k
                })
                .collect();
        }
    }
}

/// Gives an open surface, such as cloth, a real thickness towards its back side.
pub fn thicken(m: &mut Mesh, mm: f64) {
    let border: Vec<[u32; 2]> = {
        let he = HalfEdge::new(m);
        let from = |h: u32| m.f[h as usize / 3][h as usize % 3];
        he.boundary.iter().map(|&h| [from(h), from(next_half(h))]).collect()
    };
    let n = m.v.len() as u32;
    let normal = m.vertex_normals();
    let back: Vec<V3> = m.v.iter().zip(&normal).map(|(&p, &k)| p - k * mm).collect();
    m.v.extend(back);
    if !m.color.is_empty() {
        m.color.extend_from_within(..);
    }
    let faces: Vec<[u32; 3]> = m.f.iter().map(|t| [t[0] + n, t[2] + n, t[1] + n]).collect();
    m.f.extend(faces);
    for [a, b] in border {
        m.f.extend([[b, a, a + n], [b, a + n, b + n]]);
    }
}

/// Cuts a flat base: everything below `mm` from the bottom is pressed onto one
/// plane, so the model stands on the bed.
pub fn flatten_base(m: &mut Mesh, mm: f64) {
    if m.v.is_empty() {
        return;
    }
    let z = m.bounds().0.0[2] + mm;
    m.map(|p| V3([p.0[0], p.0[1], p.0[2].max(z)]));
}
