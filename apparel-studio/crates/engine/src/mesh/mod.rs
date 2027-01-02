//! Triangle mesh and its topology.

mod half_edge;
pub mod surface;

pub use half_edge::{HalfEdge, next as next_half};
use std::collections::HashMap;
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3(pub [f64; 3]);

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3([x, y, z])
}

impl V3 {
    pub fn dot(self, o: V3) -> f64 {
        self.0[0] * o.0[0] + self.0[1] * o.0[1] + self.0[2] * o.0[2]
    }
    pub fn cross(self, o: V3) -> V3 {
        let ([a, b, c], [x, y, z]) = (self.0, o.0);
        v3(b * z - c * y, c * x - a * z, a * y - b * x)
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    /// Unit vector, or zero when the input has no direction.
    pub fn unit(self) -> V3 {
        let l = self.len();
        if l > 1e-30 { self * (1.0 / l) } else { V3::default() }
    }
    pub fn min(self, o: V3) -> V3 {
        V3(std::array::from_fn(|i| self.0[i].min(o.0[i])))
    }
    pub fn max(self, o: V3) -> V3 {
        V3(std::array::from_fn(|i| self.0[i].max(o.0[i])))
    }
}
impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        V3(std::array::from_fn(|i| self.0[i] + o.0[i]))
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        V3(std::array::from_fn(|i| self.0[i] - o.0[i]))
    }
}
impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, k: f64) -> V3 {
        V3(self.0.map(|v| v * k))
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        self * -1.0
    }
}

/// Indexed triangles. Counter-clockwise seen from outside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub v: Vec<V3>,
    pub f: Vec<[u32; 3]>,
    /// sRGB colour of each vertex. Empty, or as long as `v`.
    pub color: Vec<[u8; 3]>,
}

impl Mesh {
    pub fn tri(&self, f: usize) -> [V3; 3] {
        self.f[f].map(|i| self.v[i as usize])
    }

    /// Face normal with the length of twice the area.
    pub fn cross(&self, f: usize) -> V3 {
        let [a, b, c] = self.tri(f);
        (b - a).cross(c - a)
    }

    pub fn bounds(&self) -> (V3, V3) {
        self.v.iter().fold(
            (v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN)),
            |(a, b), &p| (a.min(p), b.max(p)),
        )
    }

    pub fn size(&self) -> V3 {
        if self.v.is_empty() {
            return V3::default();
        }
        let (a, b) = self.bounds();
        b - a
    }

    /// Signed volume. Meaningful for closed meshes, positive when normals face out.
    pub fn volume(&self) -> f64 {
        (0..self.f.len())
            .map(|f| {
                let [a, b, c] = self.tri(f);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    pub fn area(&self) -> f64 {
        (0..self.f.len()).map(|f| self.cross(f).len() / 2.0).sum()
    }

    pub fn vertex_normals(&self) -> Vec<V3> {
        let mut n = vec![V3::default(); self.v.len()];
        for f in 0..self.f.len() {
            let c = self.cross(f);
            for i in self.f[f] {
                n[i as usize] += c;
            }
        }
        n.into_iter().map(V3::unit).collect()
    }

    pub fn map(&mut self, f: impl Fn(V3) -> V3) {
        for p in &mut self.v {
            *p = f(*p);
        }
    }

    pub fn flip(&mut self) {
        for t in &mut self.f {
            t.swap(1, 2);
        }
    }

    /// Scales uniformly so that the height is `mm`, and puts the model on the
    /// bed (z = 0), centred on the origin.
    pub fn place(&mut self, height_mm: Option<f64>) {
        if self.v.is_empty() {
            return;
        }
        let (a, b) = self.bounds();
        let k = height_mm.map_or(1.0, |h| h / (b.0[2] - a.0[2]).max(1e-9));
        let o = v3((a.0[0] + b.0[0]) / 2.0, (a.0[1] + b.0[1]) / 2.0, a.0[2]);
        self.map(|p| (p - o) * k);
    }

    /// Merges vertices closer than `eps` (on a grid) and drops faces that collapse.
    pub fn weld(&mut self, eps: f64) {
        let mut seen: HashMap<[i64; 3], u32> = HashMap::with_capacity(self.v.len());
        let mut keep = vec![];
        let map: Vec<u32> = (0..self.v.len())
            .map(|i| {
                let key = self.v[i].0.map(|c| (c / eps).round() as i64);
                *seen.entry(key).or_insert_with(|| {
                    keep.push(i);
                    keep.len() as u32 - 1
                })
            })
            .collect();
        self.v = keep.iter().map(|&i| self.v[i]).collect();
        if !self.color.is_empty() {
            self.color = keep.iter().map(|&i| self.color[i]).collect();
        }
        for t in &mut self.f {
            *t = t.map(|i| map[i as usize]);
        }
        self.f.retain(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]);
    }

    /// Removes vertices that no face uses. Keeps the order of the rest.
    pub fn compact(&mut self) {
        let mut used = vec![false; self.v.len()];
        for i in self.f.iter().flatten() {
            used[*i as usize] = true;
        }
        let mut next = 0;
        let map: Vec<u32> = used
            .iter()
            .map(|&u| {
                next += u as u32;
                next.wrapping_sub(1)
            })
            .collect();
        let mut k = used.iter();
        self.v.retain(|_| *k.next().unwrap());
        if !self.color.is_empty() {
            let mut k = used.iter();
            self.color.retain(|_| *k.next().unwrap());
        }
        for t in &mut self.f {
            *t = t.map(|i| map[i as usize]);
        }
    }

    /// Component number of every face and the number of components.
    pub fn components(&self) -> (Vec<u32>, usize) {
        let mut root: Vec<u32> = (0..self.v.len() as u32).collect();
        fn find(r: &mut [u32], mut i: u32) -> u32 {
            while r[i as usize] != i {
                r[i as usize] = r[r[i as usize] as usize];
                i = r[i as usize];
            }
            i
        }
        for t in &self.f {
            for k in 1..3 {
                let (a, b) = (find(&mut root, t[0]), find(&mut root, t[k]));
                root[a.max(b) as usize] = a.min(b);
            }
        }
        let mut id = HashMap::new();
        let of = self
            .f
            .iter()
            .map(|t| {
                let r = find(&mut root, t[0]);
                let n = id.len() as u32;
                *id.entry(r).or_insert(n)
            })
            .collect();
        (of, id.len())
    }

    pub fn append(&mut self, o: &Mesh) {
        let n = self.v.len() as u32;
        let (mine, theirs) = (!self.color.is_empty(), !o.color.is_empty());
        if mine || theirs {
            self.color.resize(self.v.len(), [200; 3]);
            self.color.extend(if theirs { o.color.clone() } else { vec![[200; 3]; o.v.len()] });
        }
        self.v.extend(&o.v);
        self.f.extend(o.f.iter().map(|t| t.map(|i| i + n)));
    }
}

/// Axis-aligned box, used by tests and tools.
pub fn cuboid(x: f64, y: f64, z: f64) -> Mesh {
    let v = (0..8)
        .map(|i| v3((i & 1) as f64 * x, (i >> 1 & 1) as f64 * y, (i >> 2) as f64 * z))
        .collect();
    let q = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let f = q.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect();
    Mesh { v, f, color: vec![] }
}

/// Sphere from `surface::extract`, used by tests.
pub fn sphere(radius: f64, cells: usize) -> Mesh {
    let n = cells + 1;
    let h = radius * 2.4 / cells as f64;
    let o = -radius * 1.2;
    let grid = surface::Grid {
        n: [n; 3],
        origin: v3(o, o, o),
        step: h,
    };
    let d: Vec<f32> = (0..n * n * n).map(|i| (radius - grid.point(i).len()) as f32).collect();
    surface::extract(&grid, &d)
}
