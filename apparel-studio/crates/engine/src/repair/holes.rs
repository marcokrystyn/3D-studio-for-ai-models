//! Closes holes with the triangulation that has the smallest area.

use crate::mesh::{HalfEdge, Mesh, V3};
use std::collections::HashSet;

const LARGEST: usize = 90;

/// Returns the number of closed holes.
pub fn fill_holes(m: &mut Mesh) -> usize {
    let mut filled = 0;
    // Filling one hole can leave a smaller one behind when loops touch.
    for _ in 0..3 {
        let loops = HalfEdge::new(m).loops(m);
        if loops.is_empty() {
            break;
        }
        let mut edges: HashSet<[u32; 2]> = HashSet::new();
        let key = |a: u32, b: u32| [a.min(b), a.max(b)];
        for t in &m.f {
            for k in 0..3 {
                edges.insert(key(t[k], t[(k + 1) % 3]));
            }
        }
        for mut l in loops {
            // The fill runs against the border.
            l.reverse();
            let mut parts = vec![l];
            while let Some(l) = parts.pop() {
                if l.len() > LARGEST {
                    let (a, b) = halve(m, &l, &edges);
                    parts.extend([a, b]);
                    continue;
                }
                let tris = smallest(&m.v, &l, &edges);
                for t in &tris {
                    for k in 0..3 {
                        edges.insert(key(t[k], t[(k + 1) % 3]));
                    }
                }
                m.f.extend(tris);
            }
            filled += 1;
        }
    }
    filled
}

/// Splits a long loop along its shortest chord between the middle parts.
fn halve(m: &Mesh, l: &[u32], edges: &HashSet<[u32; 2]>) -> (Vec<u32>, Vec<u32>) {
    let n = l.len();
    let mut best = (f64::MAX, 0, n / 2);
    for i in 0..n {
        for j in i + n / 3..(i + n - n / 3).min(n) {
            let (a, b) = (l[i], l[j]);
            let d = (m.v[a as usize] - m.v[b as usize]).len();
            if d < best.0 && !edges.contains(&[a.min(b), a.max(b)]) {
                best = (d, i, j);
            }
        }
    }
    let (_, i, j) = best;
    (l[i..=j].to_vec(), l[j..].iter().chain(&l[..=i]).copied().collect())
}

fn smallest(v: &[V3], l: &[u32], edges: &HashSet<[u32; 2]>) -> Vec<[u32; 3]> {
    let n = l.len();
    let p = |i: usize| v[l[i] as usize];
    let mut cost = vec![0.0f64; n * n];
    let mut pick = vec![0usize; n * n];
    for gap in 2..n {
        for i in 0..n - gap {
            let k = i + gap;
            let (a, b) = (l[i], l[k]);
            // A chord that already is an edge would give it a third face.
            let taken = gap < n - 1 && edges.contains(&[a.min(b), a.max(b)]);
            let mut best = (f64::MAX, i + 1);
            for j in i + 1..k {
                let area = (p(j) - p(i)).cross(p(k) - p(i)).len();
                let c = cost[i * n + j] + cost[j * n + k] + area;
                if c < best.0 {
                    best = (c, j);
                }
            }
            cost[i * n + k] = best.0 + if taken { 1e12 } else { 0.0 };
            pick[i * n + k] = best.1;
        }
    }
    let mut out = vec![];
    let mut stack = vec![(0, n - 1)];
    while let Some((i, k)) = stack.pop() {
        if k - i < 2 {
            continue;
        }
        let j = pick[i * n + k];
        out.push([l[i], l[j], l[k]]);
        stack.extend([(i, j), (j, k)]);
    }
    out
}
