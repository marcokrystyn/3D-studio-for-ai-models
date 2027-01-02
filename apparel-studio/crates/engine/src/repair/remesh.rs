//! Rebuilds a mesh as one closed solid on a voxel grid. Works for anything with
//! a recognisable inside, at the price of detail finer than a voxel.

use crate::mesh::{Mesh, V3, surface, v3};

/// `cells` is the number of voxels along the longest side.
pub fn remesh(m: &Mesh, cells: usize) -> Mesh {
    let Some(g) = grid(m, cells, 0.0) else { return Mesh::default() };
    let mut votes = vec![0u8; g.len()];
    for axis in 0..3 {
        vote(m, &g, axis, &mut votes);
    }
    let near = near(m, &g, 1.0);
    let value: Vec<f32> = near
        .iter()
        .zip(&votes)
        .map(|(d, &v)| if v >= 2 { d.0.max(1e-4) } else { -d.0.max(1e-4) })
        .collect();
    build(m, &g, &near, &value)
}

/// Everything closer than `mm / 2` to the surface becomes solid. Gives cloth a
/// wall that cannot cross itself, unlike moving the vertices would.
pub fn shell(m: &Mesh, cells: usize, mm: f64) -> Mesh {
    let Some(g) = grid(m, cells, mm) else { return Mesh::default() };
    let half = mm / 2.0 / g.step;
    let near = near(m, &g, half + 1.0);
    let value: Vec<f32> = near.iter().map(|d| half as f32 - d.0).collect();
    build(m, &g, &near, &value)
}

/// Grid around a mesh with `margin` more on every side.
fn grid(m: &Mesh, cells: usize, margin: f64) -> Option<surface::Grid> {
    let size = m.size() + v3(margin, margin, margin);
    let step = size.0.iter().cloned().fold(0.0, f64::max) / cells as f64;
    if step.is_nan() || step <= 0.0 {
        return None;
    }
    let n = size.0.map(|s| (s / step).ceil() as usize + 7);
    // A shift by an odd fraction keeps rays away from the vertices of tidy models.
    let origin = m.bounds().0 - v3(3.137, 3.271, 3.193) * step - v3(margin, margin, margin) * 0.5;
    Some(surface::Grid { n, origin, step })
}

/// Distance in voxels and the nearest face, within `band` voxels of the surface.
fn near(m: &Mesh, g: &surface::Grid, band: f64) -> Vec<(f32, u32)> {
    let (n, origin, step) = (g.n, g.origin, g.step);
    let mut near = vec![(band as f32 + 1.0, u32::MAX); g.len()];
    for f in 0..m.f.len() {
        let t = m.tri(f);
        let (lo, hi) = crate::bvh::tri_bounds(t);
        let at = |p: V3, i: usize, pad: f64| ((p.0[i] - origin.0[i]) / step + pad).clamp(0.0, n[i] as f64 - 1.0) as usize;
        let (a, b): ([usize; 3], [usize; 3]) = (
            std::array::from_fn(|i| at(lo, i, -band)),
            std::array::from_fn(|i| at(hi, i, band + 1.0)),
        );
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    let i = g.index(x, y, z);
                    let d = (distance(g.point(i), t) / step) as f32;
                    if d < near[i].0 {
                        near[i] = (d, f as u32);
                    }
                }
            }
        }
    }
    near
}

/// Surface of `value` with the colours of the original.
fn build(m: &Mesh, g: &surface::Grid, near: &[(f32, u32)], value: &[f32]) -> Mesh {
    let mut out = surface::extract(g, value);
    if !m.color.is_empty() {
        out.color = out
            .v
            .iter()
            .map(|&p| {
                let c: [usize; 3] = std::array::from_fn(|i| (((p - g.origin).0[i] / g.step).round() as usize).min(g.n[i] - 1));
                match near[g.index(c[0], c[1], c[2])].1 {
                    u32::MAX => [200; 3],
                    f => m.color[m.f[f as usize][0] as usize],
                }
            })
            .collect();
    }
    out
}

/// Casts rays along one axis and marks grid points with a non-zero winding number.
fn vote(m: &Mesh, g: &surface::Grid, axis: usize, votes: &mut [u8]) {
    let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
    let (nu, nw) = (g.n[u], g.n[w]);
    let mut rays: Vec<Vec<(f64, i32)>> = vec![vec![]; nu * nw];
    let grid = |p: V3, i: usize| (p.0[i] - g.origin.0[i]) / g.step;
    for f in 0..m.f.len() {
        let t = m.tri(f).map(|p| [grid(p, axis), grid(p, u), grid(p, w)]);
        let area = (t[1][1] - t[0][1]) * (t[2][2] - t[0][2]) - (t[1][2] - t[0][2]) * (t[2][1] - t[0][1]);
        if area == 0.0 {
            continue;
        }
        let span = |k: usize, n: usize| {
            let (lo, hi) = (t[0][k].min(t[1][k]).min(t[2][k]), t[0][k].max(t[1][k]).max(t[2][k]));
            lo.ceil().max(0.0) as usize..=(hi.floor().max(0.0) as usize).min(n - 1)
        };
        for j in span(2, nw) {
            for i in span(1, nu) {
                let (x, y) = (i as f64, j as f64);
                let e = |a: usize, b: usize| ((t[b][1] - t[a][1]) * (y - t[a][2]) - (t[b][2] - t[a][2]) * (x - t[a][1])) / area;
                let (c, a, b) = (e(0, 1), e(1, 2), e(2, 0));
                if a >= 0.0 && b >= 0.0 && c >= 0.0 {
                    rays[j * nu + i].push((a * t[0][0] + b * t[1][0] + c * t[2][0], if area > 0.0 { -1 } else { 1 }));
                }
            }
        }
    }
    for (r, hits) in rays.iter_mut().enumerate() {
        hits.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let (mut wind, mut k) = (0, 0);
        for s in 0..g.n[axis] {
            while k < hits.len() && hits[k].0 < s as f64 {
                wind += hits[k].1;
                k += 1;
            }
            if wind != 0 && k < hits.len() {
                let mut c = [0; 3];
                (c[axis], c[u], c[w]) = (s, r % nu, r / nu);
                votes[g.index(c[0], c[1], c[2])] += 1;
            }
        }
    }
}

/// Distance from a point to a triangle.
pub fn distance(p: V3, [a, b, c]: [V3; 3]) -> f64 {
    let n = (b - a).cross(c - a);
    let inside = [(a, b), (b, c), (c, a)].iter().all(|&(s, t)| (t - s).cross(p - s).dot(n) >= 0.0);
    if inside && n.len() > 0.0 {
        return (p - a).dot(n.unit()).abs();
    }
    let edge = |s: V3, t: V3| {
        let d = t - s;
        let k = ((p - s).dot(d) / d.dot(d).max(1e-300)).clamp(0.0, 1.0);
        (p - s - d * k).len()
    };
    edge(a, b).min(edge(b, c)).min(edge(c, a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::{manifold, wall_thickness};

    #[test]
    fn open_sheet_becomes_a_solid_plate() {
        let v = [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]]
            .map(|[x, y]| v3(x, y, 0.0))
            .to_vec();
        let m = shell(
            &Mesh {
                v,
                f: vec![[0, 1, 2], [0, 2, 3]],
                color: vec![[9, 8, 7]; 4],
            },
            80,
            2.0,
        );
        assert!(manifold(&m) && m.color.iter().all(|c| *c == [9, 8, 7]));
        // 40 x 30 x 2 and half a tube around the edge.
        let expected = 2400.0 + 140.0 * std::f64::consts::PI / 2.0;
        assert!((m.volume() - expected).abs() < expected * 0.04, "{} {expected}", m.volume());
        assert!(wall_thickness(&m, 1.5).0 > 1.0);
    }
}
