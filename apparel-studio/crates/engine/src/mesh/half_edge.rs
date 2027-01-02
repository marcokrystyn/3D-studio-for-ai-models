//! Half-edge view of a mesh. Half-edge `h` belongs to face `h / 3` and runs from
//! `f[h / 3][h % 3]` to the next corner.

use super::Mesh;
use std::collections::HashMap;

pub const NONE: u32 = u32::MAX;

pub struct HalfEdge {
    /// Opposite half-edge, or `NONE` on a boundary and on non-manifold edges.
    pub twin: Vec<u32>,
    /// Edges that only one face uses.
    pub boundary: Vec<u32>,
    /// Edges used by more than two faces, as vertex pairs.
    pub crowded: Vec<[u32; 2]>,
    /// Edges that two faces run along in the same direction.
    pub flipped: usize,
}

pub fn next(h: u32) -> u32 {
    h - h % 3 + (h + 1) % 3
}

impl HalfEdge {
    pub fn new(m: &Mesh) -> HalfEdge {
        let from = |h: u32| m.f[h as usize / 3][h as usize % 3];
        let count = m.f.len() as u32 * 3;
        let mut first: HashMap<[u32; 2], [u32; 3]> = HashMap::with_capacity(count as usize / 2);
        for h in 0..count {
            let (a, b) = (from(h), from(next(h)));
            let e = first.entry([a.min(b), a.max(b)]).or_insert([0, NONE, NONE]);
            e[0] += 1;
            if e[0] < 3 {
                e[e[0] as usize] = h;
            }
        }
        let mut out = HalfEdge {
            twin: vec![NONE; count as usize],
            boundary: vec![],
            crowded: vec![],
            flipped: 0,
        };
        for h in 0..count {
            let (a, b) = (from(h), from(next(h)));
            let key = [a.min(b), a.max(b)];
            let [n, p, q] = first[&key];
            match n {
                1 => out.boundary.push(h),
                2 if from(p) != from(q) => out.twin[h as usize] = if h == p { q } else { p },
                2 if h == p => out.flipped += 1,
                _ if n > 2 && h == p => out.crowded.push(key),
                _ => {}
            }
        }
        out
    }

    /// Boundary loops as vertex lists, in the direction of the boundary half-edges.
    pub fn loops(&self, m: &Mesh) -> Vec<Vec<u32>> {
        let from = |h: u32| m.f[h as usize / 3][h as usize % 3];
        let mut out_of: HashMap<u32, Vec<u32>> = HashMap::new();
        for &h in self.boundary.iter().rev() {
            out_of.entry(from(h)).or_default().push(from(next(h)));
        }
        let mut loops = vec![];
        for &h in &self.boundary {
            let start = from(h);
            // Walk until a vertex repeats; cut the closed part off as a loop.
            let mut path = vec![start];
            while let Some(to) = out_of.get_mut(path.last().unwrap()).and_then(Vec::pop) {
                if let Some(i) = path.iter().position(|&p| p == to) {
                    loops.push(path.split_off(i));
                    if path.is_empty() {
                        break;
                    }
                    path.push(to);
                } else {
                    path.push(to);
                }
            }
        }
        loops.retain(|l| l.len() > 2);
        loops
    }

    pub fn closed(&self) -> bool {
        self.boundary.is_empty() && self.crowded.is_empty() && self.flipped == 0
    }
}
