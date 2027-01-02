//! Reads STL (binary and text) and OBJ.

use crate::mesh::{Mesh, V3, v3};
use crate::{Error, Result};
use std::path::Path;

pub fn read(path: &Path) -> Result<Mesh> {
    let bytes = std::fs::read(path)?;
    let m = match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "stl" => stl(&bytes)?,
        "obj" => obj(&String::from_utf8_lossy(&bytes))?,
        e => return Err(Error::Format(format!("cannot read `.{e}` files, only stl and obj"))),
    };
    if m.f.is_empty() { Err(Error::Empty) } else { Ok(m) }
}

pub fn stl(b: &[u8]) -> Result<Mesh> {
    let mut v: Vec<V3> = vec![];
    let count = b.get(80..84).map_or(0, |n| u32::from_le_bytes(n.try_into().unwrap()) as usize);
    // Some programs start binary files with "solid" too, so the length decides.
    if b.len() >= 84 && count.checked_mul(50).is_some_and(|n| n + 84 == b.len()) {
        for t in b[84..].as_chunks::<50>().0 {
            for p in t[12..48].as_chunks::<12>().0 {
                let c = |i: usize| f32::from_le_bytes(p[i * 4..i * 4 + 4].try_into().unwrap()) as f64;
                v.push(v3(c(0), c(1), c(2)));
            }
        }
    } else if b.trim_ascii_start().starts_with(b"solid") {
        for l in String::from_utf8_lossy(b).lines() {
            if let Some(r) = l.trim().strip_prefix("vertex") {
                v.push(numbers(r)?);
            }
        }
    } else {
        return Err(Error::Format("this is not a valid STL file".into()));
    }
    let mut m = Mesh {
        f: (0..v.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect(),
        v,
        color: vec![],
    };
    if m.v.iter().any(|p| p.0.iter().any(|c| !c.is_finite())) {
        return Err(Error::Format("the STL file contains invalid numbers".into()));
    }
    // STL repeats every vertex.
    if !m.v.is_empty() {
        m.weld((m.size().len() * 1e-7).max(1e-9));
    }
    Ok(m)
}

fn numbers(s: &str) -> Result<V3> {
    let n: Vec<f64> = s
        .split_whitespace()
        .take(3)
        .filter_map(|x| x.parse().ok())
        .filter(|x: &f64| x.is_finite())
        .collect();
    n.try_into().map(V3).map_err(|_| Error::Format(format!("bad coordinates: {s}")))
}

pub fn obj(s: &str) -> Result<Mesh> {
    let mut m = Mesh::default();
    for l in s.lines() {
        let l = l.trim();
        if let Some(r) = l.strip_prefix("v ") {
            m.v.push(numbers(r)?);
            let c: Vec<f64> = r.split_whitespace().skip(3).filter_map(|x| x.parse().ok()).collect();
            if let [r, g, b] = c[..] {
                m.color.push([r, g, b].map(|c| (c * 255.0).round() as u8));
            }
        } else if let Some(r) = l.strip_prefix("f ") {
            let at: Option<Vec<u32>> = r
                .split_whitespace()
                .map(|c| {
                    let i: i64 = c.split('/').next()?.parse().ok()?;
                    let i = if i < 0 { m.v.len() as i64 + i } else { i - 1 };
                    (0..m.v.len() as i64).contains(&i).then_some(i as u32)
                })
                .collect();
            let at = at.ok_or_else(|| Error::Format(format!("bad face: {l}")))?;
            m.f.extend((2..at.len()).map(|k| [at[0], at[k - 1], at[k]]));
        }
    }
    if m.color.len() != m.v.len() {
        m.color.clear();
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_damaged_files() {
        assert!(stl(b"nonsense").is_err());
        assert!(stl(&[0; 90]).is_err());
        assert!(obj("v 0 0 0\nf 1 2 3").is_err());
        assert!(obj("v 0 nan 0").is_err());
    }

    #[test]
    fn reads_text_stl_and_polygons() {
        let t = "solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid";
        assert_eq!(stl(t.as_bytes()).unwrap().f.len(), 1);
        assert_eq!(obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1/1 2/2 3/3 -1").unwrap().f.len(), 2);
    }
}
