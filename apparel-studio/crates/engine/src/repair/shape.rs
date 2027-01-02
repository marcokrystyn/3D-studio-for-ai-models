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

/// Models made from a picture keep the tilt of the camera. Turns the model
/// backwards until it stands on its widest base and returns the angle in degrees,
/// 0 when no angle is clearly better.
pub fn stand(m: &mut Mesh) -> f64 {
    let faces: Vec<(V3, V3)> = (0..m.f.len())
        .map(|f| {
            let [a, b, c] = m.tri(f);
            ((a + b + c) * (1.0 / 3.0), m.cross(f) * 0.5)
        })
        .collect();
    let layer = m.size().0.into_iter().fold(0.0, f64::max) * 0.03;
    let turn = |p: V3, (s, c): (f64, f64)| [p.0[1] * c + p.0[2] * s, p.0[2] * c - p.0[1] * s];
    // Area that faces down and lies in the lowest layer.
    let contact = |deg: f64| {
        let r = deg.to_radians().sin_cos();
        let low = faces.iter().map(|(p, _)| turn(*p, r)[1]).fold(f64::MAX, f64::min);
        let down = |p: V3, n: V3| {
            let k = -turn(n, r)[1];
            if k > n.len() * 0.9 && turn(p, r)[1] < low + layer { k } else { 0.0 }
        };
        faces.iter().map(|&(p, n)| down(p, n)).sum::<f64>()
    };
    let best = |list: &mut dyn Iterator<Item = f64>| list.map(|d| (contact(d), d)).fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
    let rough = best(&mut (0..=30).map(|i| i as f64 * 2.0));
    if rough.0 < contact(0.0) * 1.3 {
        return 0.0;
    }
    // The middle of the angles that are almost as good, a base is never quite flat.
    let good: Vec<f64> = (-16..=16)
        .map(|i| rough.1 + i as f64 * 0.5)
        .filter(|&d| d >= 0.0 && contact(d) > rough.0 * 0.9)
        .collect();
    let deg = good.iter().sum::<f64>() / good.len().max(1) as f64;
    let r = deg.to_radians().sin_cos();
    m.map(|p| {
        let [y, z] = turn(p, r);
        crate::mesh::v3(p.0[0], y, z)
    });
    deg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilted_model_stands_up() {
        let tilt = |deg: f64| {
            let (s, c) = deg.to_radians().sin_cos();
            let mut m = crate::mesh::cuboid(20.0, 30.0, 60.0);
            m.map(|p| crate::mesh::v3(p.0[0], p.0[1] * c - p.0[2] * s, p.0[2] * c + p.0[1] * s));
            m
        };
        let mut m = tilt(24.0);
        assert!((stand(&mut m) - 24.0).abs() < 1.5);
        assert!((m.size().0[2] - 60.0).abs() < 1.5 && m.volume() > 0.0);
        assert_eq!(stand(&mut tilt(0.0)), 0.0);
    }
}
