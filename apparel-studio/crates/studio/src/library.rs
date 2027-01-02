//! History of models: one folder per model with the mesh and a JSON description.
//! The id comes from the content, so the same model is never stored twice.

use crate::engine::{Mesh, mesh::v3};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const CACHE_LIMIT: u64 = 5_000_000_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub id: String,
    pub preset: String,
    pub source: String,
    pub parent: Option<String>,
    pub instruction: Option<String>,
    pub created: u64,
    pub size_mm: [f64; 3],
    pub triangles: usize,
}

pub struct Library {
    dir: PathBuf,
    cache: PathBuf,
}

/// Twelve hexadecimal characters.
pub fn digest(parts: &[&[u8]]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize()[..6].iter().map(|b| format!("{b:02x}")).collect()
}

fn encode(m: &Mesh) -> Vec<u8> {
    let mut b = b"ASM1".to_vec();
    for n in [m.v.len(), m.f.len(), m.color.len()] {
        b.extend((n as u32).to_le_bytes());
    }
    m.v.iter().flat_map(|p| p.0).for_each(|c| b.extend(c.to_le_bytes()));
    m.f.iter().flatten().for_each(|i| b.extend(i.to_le_bytes()));
    m.color.iter().for_each(|c| b.extend(c));
    b
}

fn decode(b: &[u8]) -> Option<Mesh> {
    let n = |i: usize| Some(u32::from_le_bytes(b.get(4 + i * 4..8 + i * 4)?.try_into().ok()?) as usize);
    let (v, f, c) = (n(0)?, n(1)?, n(2)?);
    if !b.starts_with(b"ASM1") || b.len() != 16 + v * 24 + f * 12 + c * 3 || (c != 0 && c != v) {
        return None;
    }
    let (pv, rest) = b[16..].split_at(v * 24);
    let (pf, pc) = rest.split_at(f * 12);
    let num = |b: &[u8]| f64::from_le_bytes(b.try_into().unwrap());
    let m = Mesh {
        v: pv
            .as_chunks::<24>()
            .0
            .iter()
            .map(|c| v3(num(&c[..8]), num(&c[8..16]), num(&c[16..])))
            .collect(),
        f: pf
            .as_chunks::<12>()
            .0
            .iter()
            .map(|t| std::array::from_fn(|i| u32::from_le_bytes(t[i * 4..i * 4 + 4].try_into().unwrap())))
            .collect(),
        color: pc.as_chunks::<3>().0.to_vec(),
    };
    m.f.iter().flatten().all(|&i| (i as usize) < v).then_some(m)
}

impl Library {
    pub fn new(dir: PathBuf, cache: PathBuf) -> Library {
        Library { dir, cache }
    }

    pub fn save(&self, m: &Mesh, mut e: Entry) -> Result<String> {
        let bytes = encode(m);
        // The preset decides about limits, so it is a part of the identity.
        e.id = digest(&[&bytes, e.preset.as_bytes()]);
        let dir = self.dir.join(&e.id);
        if !dir.join("entry.json").exists() {
            std::fs::create_dir_all(&dir)?;
            e.created = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            (e.size_mm, e.triangles) = (m.size().0, m.f.len());
            std::fs::write(dir.join("mesh.bin"), bytes)?;
            std::fs::write(
                dir.join("entry.json"),
                serde_json::to_vec_pretty(&e).map_err(|e| Error::Input(e.to_string()))?,
            )?;
        }
        Ok(e.id)
    }

    pub fn load(&self, id: &str) -> Result<(Mesh, Entry)> {
        let missing = || Error::Input(format!("there is no model `{id}`"));
        // The id becomes a path, so nothing else may pass.
        if id.len() != 12 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(missing());
        }
        let dir = self.dir.join(id);
        let m = std::fs::read(dir.join("mesh.bin"))
            .ok()
            .and_then(|b| decode(&b))
            .ok_or_else(missing)?;
        let e = std::fs::read(dir.join("entry.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .ok_or_else(missing)?;
        Ok((m, e))
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Entry> {
        let mut all: Vec<Entry> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|d| serde_json::from_slice(&std::fs::read(d.path().join("entry.json")).ok()?).ok())
            .collect();
        all.sort_by(|a, b| b.created.cmp(&a.created).then(a.id.cmp(&b.id)));
        all
    }

    pub fn cached(&self, key: &str) -> Option<Mesh> {
        let p = self.cache.join(format!("{key}.bin"));
        let m = decode(&std::fs::read(&p).ok()?)?;
        // The time of the last use decides what goes first.
        let _ = std::fs::File::options()
            .write(true)
            .open(p)
            .and_then(|f| f.set_modified(SystemTime::now()));
        Some(m)
    }

    pub fn cache(&self, key: &str, m: &Mesh) -> Result<()> {
        std::fs::write(self.cache.join(format!("{key}.bin")), encode(m))?;
        self.trim(CACHE_LIMIT)
    }

    fn trim(&self, limit: u64) -> Result<()> {
        let mut files: Vec<_> = std::fs::read_dir(&self.cache)?
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e == "bin"))
            .filter_map(|f| f.metadata().ok().map(|m| (m.modified().unwrap_or(UNIX_EPOCH), m.len(), f.path())))
            .collect();
        files.sort();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        for (_, size, path) in files {
            if total <= limit {
                break;
            }
            std::fs::remove_file(path)?;
            total -= size;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mesh::cuboid;

    #[test]
    fn stores_lists_and_trims() {
        let d = std::env::temp_dir().join(format!("apparel-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let l = Library::new(d.join("l"), d.join("c"));
        std::fs::create_dir_all(d.join("c")).unwrap();
        let mut m = cuboid(1.0, 2.0, 3.0);
        m.color = vec![[1, 2, 3]; 8];
        let id = l.save(&m, Entry::default()).unwrap();
        assert_eq!(l.save(&m, Entry::default()).unwrap(), id);
        assert_eq!(l.load(&id).unwrap().0, m);
        assert_eq!(l.list().len(), 1);
        for bad in ["../secret123", "zzzzzzzzzzzz", ""] {
            assert!(l.load(bad).is_err());
        }
        l.cache("a", &m).unwrap();
        assert_eq!(l.cached("a"), Some(m));
        l.trim(10).unwrap();
        assert_eq!(l.cached("a"), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn damaged_files_do_not_pass() {
        let b = encode(&cuboid(1.0, 1.0, 1.0));
        assert!(decode(&b).is_some());
        assert!(decode(&b[..b.len() - 1]).is_none());
        let mut wrong = b.clone();
        let at = 16 + 8 * 24;
        wrong[at] = 200;
        assert!(decode(&wrong).is_none());
    }
}
