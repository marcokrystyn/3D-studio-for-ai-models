//! TripoSR (Tripo AI and Stability AI, MIT): picture -> triplane -> density field.

use super::{fail, session};
use crate::models::{Model, Store};
use crate::{Error, Options, Result};
use apparel_engine::mesh::surface::{Grid, extract};
use apparel_engine::{Mesh, V3, mesh::v3};
use ort::session::Session;
use ort::value::{Tensor, TensorRef};

const RADIUS: f64 = 0.87;
const DENSITY: f32 = 25.0;
const PLANES: [usize; 5] = [1, 3, 40, 64, 64];
const BATCH: usize = 65_536;
/// Fine samples per coarse one.
const SKIP: usize = 4;

pub fn run(store: &Store, model: &Model, input: &[f32], o: &Options, progress: &mut dyn FnMut(&str)) -> Result<Mesh> {
    let file = |part: &str| {
        let a = model
            .files
            .iter()
            .find(|a| a.name.contains(part))
            .ok_or_else(|| Error::Unavailable(format!("the manifest has no {part}")))?;
        Ok::<_, Error>(store.path(a))
    };
    progress("shape");
    let planes = {
        // The encoder takes most of the memory, so it goes away before sampling.
        let mut s = session(&file("encoder")?, o.cuda)?;
        super::tensor(&mut s, vec![("image", vec![1, 3, 512, 512], input.to_vec())], 0)?
    };
    if planes.len() != PLANES.iter().product::<usize>() || planes.iter().any(|v| !v.is_finite()) {
        return Err(Error::Inference("the encoder returned an unusable result".into()));
    }
    progress("surface");
    let mut field = Field {
        s: session(&file("decoder")?, o.cuda)?,
        planes: Tensor::from_array((PLANES, planes)).map_err(fail)?,
    };
    let (grid, value) = sample(o.resolution.clamp(64, 320), &mut |p| field.at(p, false))?;
    let mut m = extract(&grid, &value);
    drop(value);
    if m.f.is_empty() {
        return Err(Error::Inference("no surface was found, try a clearer picture of one object".into()));
    }
    progress("colour");
    m.color = field
        .at(&m.v, true)?
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
        .collect();
    // The model looks along +X, a printer plate is seen from -Y.
    m.map(|p| v3(p.0[1], -p.0[0], p.0[2]));
    Ok(m)
}

struct Field {
    s: Session,
    planes: Tensor<f32>,
}

impl Field {
    /// Density, or RGB when `colour` is set.
    fn at(&mut self, points: &[V3], colour: bool) -> Result<Vec<f32>> {
        let mut out = Vec::with_capacity(points.len() * if colour { 3 } else { 1 });
        for chunk in points.chunks(BATCH) {
            let xyz: Vec<f32> = chunk.iter().flat_map(|p| p.0.map(|c| c as f32)).collect();
            let xyz = TensorRef::from_array_view(([1, chunk.len(), 3], &xyz[..])).map_err(fail)?;
            let r = self
                .s
                .run(ort::inputs!["scene_codes" => &self.planes, "points" => xyz])
                .map_err(fail)?;
            out.extend_from_slice(
                r[if colour { "color" } else { "density" }]
                    .try_extract_tensor::<f32>()
                    .map_err(fail)?
                    .1,
            );
        }
        Ok(out)
    }
}

/// Samples the field densely only near the surface. A coarse pass finds the
/// blocks that matter, which saves most of the work.
pub fn sample(resolution: usize, density: &mut dyn FnMut(&[V3]) -> Result<Vec<f32>>) -> Result<(Grid, Vec<f32>)> {
    let blocks = resolution / SKIP;
    let n = blocks * SKIP + 1;
    let step = 2.0 * RADIUS / (n - 1) as f64;
    let grid = Grid {
        n: [n; 3],
        origin: v3(-RADIUS, -RADIUS, -RADIUS),
        step,
    };
    let rough = Grid {
        n: [blocks + 1; 3],
        origin: grid.origin,
        step: step * SKIP as f64,
    };
    let coarse = density(&(0..rough.len()).map(|i| rough.point(i)).collect::<Vec<_>>())?;

    // A block matters when its corners disagree. The low threshold and the
    // neighbours catch thin parts that slip between the samples.
    let mixed = |x: usize, y: usize, z: usize| {
        let c: [f32; 8] = std::array::from_fn(|k| coarse[rough.index(x + (k & 1), y + (k >> 1 & 1), z + (k >> 2))]);
        c.iter().any(|&d| d > DENSITY * 0.1) && c.iter().any(|&d| d < DENSITY * 2.0)
    };
    let mut wanted = vec![false; grid.len()];
    let block = Grid {
        n: [blocks; 3],
        origin: grid.origin,
        step: 1.0,
    };
    let hot: Vec<bool> = (0..block.len())
        .map(|i| mixed(i % blocks, i / blocks % blocks, i / blocks / blocks))
        .collect();
    for i in (0..block.len()).filter(|&i| hot[i]) {
        let c = [i % blocks, i / blocks % blocks, i / blocks / blocks];
        let (lo, hi) = (c.map(|v| v.saturating_sub(1) * SKIP), c.map(|v| (v + 2).min(blocks) * SKIP));
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                wanted[grid.index(lo[0], y, z)..=grid.index(hi[0], y, z)].fill(true);
            }
        }
    }
    // Elsewhere only the sign matters, the nearest coarse sample knows it.
    let mut value: Vec<f32> = (0..grid.len())
        .map(|i| {
            let c = [i % n, i / n % n, i / n / n].map(|v| (v + SKIP / 2) / SKIP);
            if coarse[rough.index(c[0], c[1], c[2])] > DENSITY {
                1.0
            } else {
                -1.0
            }
        })
        .collect();
    let list: Vec<usize> = (0..grid.len()).filter(|&i| wanted[i]).collect();
    for part in list.chunks(BATCH) {
        let d = density(&part.iter().map(|&i| grid.point(i)).collect::<Vec<_>>())?;
        for (&i, d) in part.iter().zip(d) {
            value[i] = d - DENSITY;
        }
    }
    // The border stays empty, so the surface always closes.
    for (i, v) in value.iter_mut().enumerate() {
        if [i % n, i / n % n, i / n / n].iter().any(|&c| c == 0 || c == n - 1) {
            *v = -1.0;
        }
    }
    Ok((grid, value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use apparel_engine::HalfEdge;

    #[test]
    fn sparse_sampling_finds_the_whole_surface() {
        let mut asked = 0;
        // A ball with a thin rod through it.
        let mut f = |p: &[V3]| {
            asked += p.len();
            Ok(p.iter()
                .map(|p| {
                    let ball = 0.4 - p.len();
                    let rod = (0.05 - (p.0[0].powi(2) + p.0[1].powi(2)).sqrt()).min(0.7 - p.0[2].abs());
                    (25.0 + 400.0 * ball.max(rod)).max(0.0) as f32
                })
                .collect())
        };
        let (g, v) = sample(128, &mut f).unwrap();
        let m = extract(&g, &v);
        assert!(HalfEdge::new(&m).closed() && m.components().1 == 1);
        assert!((m.size().0[2] - 1.4).abs() < 0.05, "{:?}", m.size());
        assert!(asked * 3 < g.len(), "{asked} of {}", g.len());
    }
}
