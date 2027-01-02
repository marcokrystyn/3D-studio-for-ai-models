//! Turns broken meshes into closed, outward-facing solids.

mod decimate;
mod holes;
mod remesh;
mod shape;

pub use decimate::decimate;
pub use holes::fill_holes;
pub use remesh::{remesh, shell};
pub use shape::{flatten_base, smooth, stand, thicken};

use crate::bvh::{Bvh, cross, tri_bounds};
use crate::mesh::{HalfEdge, Mesh, V3, v3};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug, Default, serde::Serialize, PartialEq)]
pub struct Report {
    pub holes_filled: usize,
    pub faces_removed: usize,
    pub parts_removed: usize,
    /// The surface was rebuilt from a voxel grid because local repair was not enough.
    pub rebuilt: bool,
    pub closed: bool,
    pub self_intersections: usize,
}

/// Full repair. Details survive when local fixes are enough, otherwise the
/// surface is rebuilt on a grid, which always gives a closed solid.
pub fn repair(m: &mut Mesh) -> Report {
    let mut r = Report::default();
    let before = m.f.len();
    clean(m);
    r.parts_removed = drop_specks(m, 0.002);
    r.faces_removed = before - m.f.len();
    r.holes_filled = fill_holes(m);
    fix_normals(m);
    remove_self_intersections(m);
    let good = |m: &Mesh| !m.f.is_empty() && HalfEdge::new(m).closed() && m.volume() > 0.0;
    r.self_intersections = self_intersections(m).len();
    if (!good(m) || r.self_intersections > 0) && !m.f.is_empty() {
        let mut solid = remesh(m, 160);
        drop_specks(&mut solid, 0.002);
        if good(&solid) {
            *m = solid;
            r.rebuilt = true;
            r.self_intersections = self_intersections(m).len();
        }
    }
    r.closed = good(m);
    r
}

/// Welds vertices, removes duplicate and extra faces, makes the winding of
/// neighbours agree and separates parts that touch in a single vertex.
pub fn clean(m: &mut Mesh) {
    m.f.retain(|t| {
        t.iter()
            .all(|&i| m.v.get(i as usize).is_some_and(|p| p.0.iter().all(|c| c.is_finite())))
    });
    m.compact();
    if m.f.is_empty() {
        return;
    }
    m.weld((m.size().len() * 1e-6).max(1e-9));
    let mut seen = HashSet::new();
    m.f.retain(|t| {
        let mut k = *t;
        k.sort_unstable();
        seen.insert(k)
    });
    thin_out(m);
    align(m);
    split_vertices(m);
    m.compact();
}

/// Leaves at most two faces, the largest ones, on every edge.
fn thin_out(m: &mut Mesh) {
    loop {
        let crowded: HashSet<[u32; 2]> = HalfEdge::new(m).crowded.into_iter().collect();
        if crowded.is_empty() {
            return;
        }
        let mut on: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
        for (f, t) in m.f.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let e = [a.min(b), a.max(b)];
                if crowded.contains(&e) {
                    on.entry(e).or_default().push(f);
                }
            }
        }
        let mut gone = vec![false; m.f.len()];
        for faces in on.values_mut() {
            faces.sort_by(|&a, &b| m.cross(b).len().total_cmp(&m.cross(a).len()).then(a.cmp(&b)));
            faces[2..].iter().for_each(|&f| gone[f] = true);
        }
        let mut g = gone.iter();
        m.f.retain(|_| !*g.next().unwrap());
    }
}

/// Makes neighbouring faces wind the same way. Where that is impossible, as on a
/// Möbius strip, the surface is cut along the conflicting edges.
fn align(m: &mut Mesh) {
    let mut by_edge: HashMap<[u32; 2], Vec<u32>> = HashMap::new();
    for (f, t) in m.f.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            by_edge.entry([a.min(b), a.max(b)]).or_default().push(f as u32);
        }
    }
    let has = |t: &[u32; 3], a, b| (0..3).any(|k| t[k] == a && t[(k + 1) % 3] == b);
    let mut done = vec![false; m.f.len()];
    for s in 0..m.f.len() {
        if done[s] {
            continue;
        }
        done[s] = true;
        let mut queue = std::collections::VecDeque::from([s]);
        while let Some(f) = queue.pop_front() {
            let t = m.f[f];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                for &g in &by_edge[&[a.min(b), a.max(b)]] {
                    let g = g as usize;
                    if !done[g] {
                        done[g] = true;
                        if has(&m.f[g], a, b) {
                            m.f[g].swap(1, 2);
                        }
                        queue.push_back(g);
                    }
                }
            }
        }
    }
}

/// Gives every fan of faces around a vertex its own copy of the vertex. Faces
/// belong to one fan when they share an edge that both run along properly.
fn split_vertices(m: &mut Mesh) {
    let he = HalfEdge::new(m);
    let mut corners: Vec<Vec<u32>> = vec![vec![]; m.v.len()];
    for (f, t) in m.f.iter().enumerate() {
        for k in 0..3 {
            corners[t[k] as usize].push((f * 3 + k) as u32);
        }
    }
    let mut seen = vec![false; m.f.len() * 3];
    for (v, around) in corners.iter().enumerate() {
        let mut first = true;
        for &c in around {
            if seen[c as usize] {
                continue;
            }
            let mut stack = vec![c];
            let mut fan = vec![];
            while let Some(c) = stack.pop() {
                if std::mem::replace(&mut seen[c as usize], true) {
                    continue;
                }
                fan.push(c);
                // Across the outgoing and the incoming edge of this corner.
                let out = he.twin[c as usize];
                if out != u32::MAX {
                    stack.push(crate::mesh::next_half(out));
                }
                let into = he.twin[(c - c % 3 + (c + 2) % 3) as usize];
                if into != u32::MAX {
                    stack.push(into);
                }
            }
            if !first {
                let copy = m.v.len() as u32;
                m.v.push(m.v[v]);
                if !m.color.is_empty() {
                    m.color.push(m.color[v]);
                }
                for c in fan {
                    m.f[c as usize / 3][c as usize % 3] = copy;
                }
            }
            first = false;
        }
    }
}

/// Removes parts with less than `share` of the surface of the largest one.
pub fn drop_specks(m: &mut Mesh, share: f64) -> usize {
    let (of, n) = m.components();
    let mut area = vec![0.0; n];
    for (f, &c) in of.iter().enumerate() {
        area[c as usize] += m.cross(f).len();
    }
    let limit = area.iter().cloned().fold(0.0, f64::max) * share;
    let mut c = of.iter();
    m.f.retain(|_| area[*c.next().unwrap() as usize] >= limit);
    m.compact();
    area.iter().filter(|&&a| a < limit).count()
}

/// Points normals outwards. A part inside another one becomes a cavity.
pub fn fix_normals(m: &mut Mesh) {
    align(m);
    let (of, n) = m.components();
    let mut volume = vec![0.0; n];
    let mut start = vec![usize::MAX; n];
    for (f, &c) in of.iter().enumerate() {
        let [a, b, d] = m.tri(f);
        volume[c as usize] += a.dot(b.cross(d));
        start[c as usize] = start[c as usize].min(f);
    }
    let mut depth = vec![0; n];
    if n > 1 && n < 2000 {
        let tree = Bvh::new(m);
        for c in 0..n {
            let [a, b, d] = m.tri(start[c]);
            let o = (a + b + d) * (1.0 / 3.0);
            // An uneven direction, so the ray does not run along edges.
            let mut count = vec![0u32; n];
            tree.hits(o, v3(0.5377, 0.3141, 0.7825), |_, f| count[of[f as usize] as usize] += 1);
            depth[c] = count.iter().enumerate().filter(|&(k, x)| k != c && x % 2 == 1).count();
        }
    }
    for (f, &c) in of.iter().enumerate() {
        if (volume[c as usize] < 0.0) != (depth[c as usize] % 2 == 1) {
            m.f[f].swap(1, 2);
        }
    }
}

/// Faces that pass through another face.
pub fn self_intersections(m: &Mesh) -> BTreeSet<u32> {
    let tree = Bvh::new(m);
    let mut bad = BTreeSet::new();
    for f in 0..m.f.len() {
        let (lo, hi) = tri_bounds(m.tri(f));
        tree.touching(lo, hi, |g| {
            if g as usize > f && cross(m, f, g as usize) {
                bad.extend([f as u32, g]);
            }
        });
    }
    bad
}

/// Cuts out crossing faces with their neighbourhood and closes the gap. Gives up
/// and restores the mesh when a few rounds do not help.
pub fn remove_self_intersections(m: &mut Mesh) -> bool {
    let original = m.clone();
    for _ in 0..4 {
        let bad = self_intersections(m);
        if bad.is_empty() {
            return true;
        }
        if bad.len() * 5 > m.f.len() {
            break;
        }
        let near: HashSet<u32> = bad.iter().flat_map(|&f| m.f[f as usize]).collect();
        m.f.retain(|t| !t.iter().any(|i| near.contains(i)));
        clean(m);
        drop_specks(m, 0.002);
        fill_holes(m);
        fix_normals(m);
    }
    if m.f.is_empty() || !self_intersections(m).is_empty() {
        *m = original;
        return false;
    }
    true
}

pub(crate) fn centre(t: [V3; 3]) -> V3 {
    (t[0] + t[1] + t[2]) * (1.0 / 3.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{cuboid, sphere};

    fn solid(m: &Mesh) -> bool {
        HalfEdge::new(m).closed() && m.volume() > 0.0 && self_intersections(m).is_empty()
    }

    #[test]
    fn surface_of_a_sphere_is_closed_and_has_the_right_volume() {
        let m = sphere(10.0, 30);
        assert!(solid(&m));
        let v = 4.0 / 3.0 * std::f64::consts::PI * 1000.0;
        assert!((m.volume() - v).abs() < v * 0.02, "{}", m.volume());
    }

    #[test]
    fn fills_holes_and_restores_the_volume() {
        let mut m = cuboid(10.0, 20.0, 30.0);
        m.f.truncate(8);
        let r = repair(&mut m);
        assert!(r.closed && !r.rebuilt && solid(&m), "{r:?}");
        assert!((m.volume() - 6000.0).abs() < 1e-6);
    }

    #[test]
    fn turns_faces_outwards() {
        let mut m = sphere(5.0, 16);
        for t in m.f.iter_mut().step_by(3) {
            t.swap(0, 1);
        }
        let r = repair(&mut m);
        assert!(r.closed && !r.rebuilt && solid(&m), "{r:?}");
    }

    #[test]
    fn keeps_a_cavity_inside_out() {
        let mut m = cuboid(20.0, 20.0, 20.0);
        let mut hole = cuboid(10.0, 10.0, 10.0);
        hole.map(|p| p + v3(5.0, 5.0, 5.0));
        m.append(&hole);
        fix_normals(&mut m);
        assert!((m.volume() - 7000.0).abs() < 1e-6, "{}", m.volume());
    }

    #[test]
    fn merges_solids_that_cross() {
        let mut m = cuboid(20.0, 20.0, 20.0);
        let mut b = cuboid(20.0, 20.0, 20.0);
        b.map(|p| p + v3(10.3, 7.1, 5.7));
        m.append(&b);
        let r = repair(&mut m);
        assert!(r.closed && solid(&m), "{r:?}");
        let v = 16000.0 - 9.7 * 12.9 * 14.3;
        assert!((m.volume() - v).abs() < v * 0.03, "{} {v}", m.volume());
    }

    #[test]
    fn repairs_most_damaged_meshes() {
        // A fixed pseudo-random sequence, so the test is always the same.
        let mut s = 7u64;
        let mut rng = move |n: usize| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 33) as usize % n
        };
        let (mut ok, total) = (0, 40);
        for i in 0..total {
            let mut m = if i % 2 == 0 { sphere(20.0, 14) } else { cuboid(30.0, 20.0, 40.0) };
            let n = m.f.len();
            for _ in 0..1 + rng(n / 8 + 1) {
                let f = rng(m.f.len());
                match rng(5) {
                    0 => m.f[f].swap(0, 1),
                    1 => {
                        m.f.swap_remove(f);
                    }
                    2 => m.f.push(m.f[f]),
                    3 => {
                        // Tear a face off: own copies of its vertices.
                        let base = m.v.len() as u32;
                        m.v.extend(m.tri(f));
                        m.f[f] = [base, base + 1, base + 2];
                    }
                    _ => {
                        let v = rng(m.v.len());
                        m.v[v] += v3(rng(9) as f64 - 4.0, rng(9) as f64 - 4.0, rng(9) as f64 - 4.0);
                    }
                }
            }
            ok += (repair(&mut m).closed && solid(&m)) as usize;
        }
        println!("repaired {ok}/{total}");
        assert!(ok * 10 >= total * 8, "repaired {ok}/{total}");
    }

    #[test]
    fn decimates_to_the_target_and_stays_closed() {
        let mut m = sphere(10.0, 40);
        let v = m.volume();
        decimate(&mut m, 2000);
        assert!(m.f.len() <= 2000 && m.f.len() > 1500, "{}", m.f.len());
        assert!(solid(&m));
        assert!((m.volume() - v).abs() < v * 0.02);
    }

    #[test]
    fn thickens_an_open_surface_into_a_solid() {
        let mut m = cuboid(30.0, 30.0, 30.0);
        m.f.retain(|t| !t.iter().all(|&i| i >= 4));
        clean(&mut m);
        thicken(&mut m, 2.0);
        assert!(solid(&m));
    }

    #[test]
    fn repair_is_deterministic() {
        let make = || {
            let mut m = sphere(10.0, 20);
            m.f.drain(100..180);
            m.f.swap(5, 90);
            repair(&mut m);
            decimate(&mut m, 900);
            m
        };
        assert_eq!(make(), make());
    }
}
