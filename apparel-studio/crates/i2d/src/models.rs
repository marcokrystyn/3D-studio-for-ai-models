//! Model manifest, resumable downloads and their verification.

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const BUILTIN: &str = include_str!("../../../models/manifest.json");

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Manifest {
    pub models: Vec<Model>,
    /// Files every model needs.
    pub shared: Vec<Asset>,
    /// ONNX Runtime for each system, `<os>-<arch>` as the key in `system`.
    pub runtime: Vec<Runtime>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub backend: String,
    pub tier: String,
    /// Higher is better, decides which of the usable models is picked.
    pub quality: u32,
    pub license: String,
    pub source: String,
    pub vram_mb: u64,
    pub ram_mb: u64,
    pub files: Vec<Asset>,
    /// Why this version does not offer the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Runtime {
    pub system: String,
    pub archive: Asset,
    /// Path of the library inside the archive.
    pub library: String,
}

impl Manifest {
    pub fn builtin() -> Manifest {
        serde_json::from_str(BUILTIN).expect("models/manifest.json is checked by a test")
    }

    pub fn find(&self, id: &str) -> Result<&Model> {
        let ids = || self.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(", ");
        self.models
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| Error::Unavailable(format!("unknown model `{id}`, available: {}", ids())))
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub id: String,
    pub name: String,
    pub tier: String,
    pub license: String,
    pub size_mb: u64,
    pub downloaded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
}

/// Folder with the downloaded files.
pub struct Store {
    pub dir: PathBuf,
    pub manifest: Manifest,
}

pub type Progress<'a> = &'a mut dyn FnMut(&str, u64, u64);

impl Store {
    pub fn new(dir: PathBuf) -> Store {
        Store {
            dir,
            manifest: Manifest::builtin(),
        }
    }

    pub fn path(&self, a: &Asset) -> PathBuf {
        self.dir.join(&a.name)
    }

    /// A file gets its final name only after the check, so its presence is enough.
    fn has(&self, a: &Asset) -> bool {
        std::fs::metadata(self.path(a)).is_ok_and(|m| m.len() == a.size)
    }

    fn runtime(&self) -> Result<&Runtime> {
        let system = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        self.manifest
            .runtime
            .iter()
            .find(|r| r.system == system)
            .ok_or_else(|| Error::Unavailable(format!("there is no ONNX Runtime for {system}")))
    }

    /// Path of the ONNX Runtime library. `APPAREL_STUDIO_ORT` overrides it.
    pub fn library(&self) -> Result<PathBuf> {
        if let Some(p) = std::env::var_os("APPAREL_STUDIO_ORT") {
            return Ok(p.into());
        }
        let r = self.runtime()?;
        let file = Path::new(&r.library).file_name().unwrap_or_default();
        Ok(self.dir.join("runtime").join(&r.archive.sha256[..12]).join(file))
    }

    pub fn downloaded(&self, m: &Model) -> bool {
        m.blocked.is_none() && m.files.iter().chain(&self.manifest.shared).all(|a| self.has(a)) && self.library().is_ok_and(|p| p.exists())
    }

    pub fn ready(&self, m: &Model) -> Result<()> {
        if let Some(why) = &m.blocked {
            return Err(Error::Unavailable(format!("{}: {why}", m.name)));
        }
        if self.downloaded(m) {
            Ok(())
        } else {
            Err(Error::Missing(m.id.clone()))
        }
    }

    pub fn status(&self) -> Vec<Status> {
        self.manifest
            .models
            .iter()
            .map(|m| Status {
                id: m.id.clone(),
                name: m.name.clone(),
                tier: m.tier.clone(),
                license: m.license.clone(),
                size_mb: m.files.iter().chain(&self.manifest.shared).map(|f| f.size).sum::<u64>() / 1_000_000,
                downloaded: self.downloaded(m),
                blocked: m.blocked.clone(),
            })
            .collect()
    }

    /// Downloads what is missing. An interrupted download continues next time.
    pub fn download(&self, m: &Model, progress: Progress) -> Result<()> {
        if let Some(why) = &m.blocked {
            return Err(Error::Unavailable(format!("{}: {why}", m.name)));
        }
        std::fs::create_dir_all(&self.dir)?;
        for a in m.files.iter().chain(&self.manifest.shared) {
            if !self.has(a) {
                self.fetch(a, progress)?;
            }
        }
        let library = self.library()?;
        if !library.exists() {
            let r = self.runtime()?;
            if !self.has(&r.archive) {
                self.fetch(&r.archive, progress)?;
            }
            let archive = self.path(&r.archive);
            unpack(&archive, &r.library, &library)?;
            std::fs::remove_file(archive)?;
        }
        Ok(())
    }

    pub fn remove(&self, m: &Model) -> Result<()> {
        for a in &m.files {
            for p in [self.path(a), self.part(a)] {
                match std::fs::remove_file(p) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn part(&self, a: &Asset) -> PathBuf {
        self.dir.join(format!("{}.part", a.name))
    }

    fn fetch(&self, a: &Asset, progress: Progress) -> Result<()> {
        let part = self.part(a);
        let size = || std::fs::metadata(&part).map_or(0, |m| m.len());
        if size() > a.size {
            std::fs::remove_file(&part)?;
        }
        if size() < a.size {
            // `curl` ships with Windows, macOS and nearly every Linux. It handles
            // proxies, redirects and resuming, and keeps a TLS stack out of the app.
            let mut c = Command::new("curl");
            c.args([
                "-fsSL",
                "--retry",
                "5",
                "--proto",
                "=https,file",
                "--proto-redir",
                "=https",
                "-C",
                "-",
                "-o",
            ])
            .arg(&part)
            .arg(&a.url);
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
            let mut child = c
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| Error::Download(format!("cannot start curl: {e}")))?;
            let done = loop {
                if let Some(s) = child.try_wait()? {
                    break s;
                }
                progress(&a.name, size(), a.size);
                std::thread::sleep(Duration::from_millis(200));
            };
            if !done.success() {
                let mut text = String::new();
                child.stderr.take().unwrap().read_to_string(&mut text)?;
                return Err(Error::Download(format!("{}: {}", a.name, text.trim())));
            }
        }
        progress(&a.name, size(), a.size);
        if hash(&part)? != a.sha256 {
            std::fs::remove_file(&part)?;
            return Err(Error::Download(format!(
                "{} is damaged or was changed, the checksum does not match",
                a.name
            )));
        }
        Ok(std::fs::rename(part, self.path(a))?)
    }
}

pub fn hash(p: &Path) -> Result<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        h.update(&buf[..n]);
    }
}

/// Takes one file out of a zip or tgz archive.
fn unpack(archive: &Path, name: &str, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to.parent().unwrap())?;
    let temp = to.with_extension("tmp");
    let bad = |e: String| Error::Download(format!("cannot unpack {}: {e}", archive.display()));
    let file = File::open(archive)?;
    let mut out = File::create(&temp)?;
    if archive.extension().is_some_and(|e| e == "zip") {
        let mut z = zip::ZipArchive::new(file).map_err(|e| bad(e.to_string()))?;
        std::io::copy(&mut z.by_name(name).map_err(|e| bad(e.to_string()))?, &mut out)?;
    } else {
        let mut t = tar::Archive::new(flate2::read::GzDecoder::new(file));
        let mut found = false;
        for e in t.entries()? {
            let mut e = e?;
            if e.path()?.to_string_lossy().trim_start_matches("./") == name {
                std::io::copy(&mut e, &mut out)?;
                found = true;
                break;
            }
        }
        if !found {
            return Err(bad(format!("{name} is missing")));
        }
    }
    drop(out);
    Ok(std::fs::rename(temp, to)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_complete() {
        let m = Manifest::builtin();
        for a in m
            .models
            .iter()
            .flat_map(|m| &m.files)
            .chain(&m.shared)
            .chain(m.runtime.iter().map(|r| &r.archive))
        {
            assert!(a.url.starts_with("https://") && a.sha256.len() == 64 && a.size > 0, "{}", a.name);
            assert!(!a.name.contains(['/', '\\']), "{}", a.name);
        }
        for id in ["triposr", "hunyuan3d-mini", "trellis"] {
            assert!(m.find(id).is_ok());
        }
        assert!(m.find("nope").is_err());
    }

    fn store(name: &str) -> (Store, Asset) {
        let dir = std::env::temp_dir().join(format!("apparel-studio-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source.bin");
        std::fs::write(&source, vec![7u8; 5000]).unwrap();
        let path = source.to_string_lossy().replace('\\', "/");
        let url = format!("file:///{}", path.trim_start_matches('/'));
        let asset = Asset {
            name: "a.bin".into(),
            url,
            sha256: hash(&source).unwrap(),
            size: 5000,
        };
        (Store::new(dir), asset)
    }

    #[test]
    fn download_resumes_and_verifies() {
        let (s, a) = store("ok");
        std::fs::write(s.part(&a), vec![7u8; 1234]).unwrap();
        s.fetch(&a, &mut |_, _, _| {}).unwrap();
        assert!(s.has(&a) && !s.part(&a).exists());
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn damaged_download_is_thrown_away() {
        let (s, a) = store("bad");
        std::fs::write(s.part(&a), vec![9u8; 5000]).unwrap();
        assert!(s.fetch(&a, &mut |_, _, _| {}).unwrap_err().to_string().contains("checksum"));
        assert!(!s.has(&a) && !s.part(&a).exists());
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn blocked_model_says_why() {
        let (s, _) = store("blocked");
        let m = s.manifest.find("hunyuan3d-mini").unwrap();
        assert!(s.download(m, &mut |_, _, _| {}).unwrap_err().to_string().contains("European Union"));
        std::fs::remove_dir_all(&s.dir).unwrap();
    }
}
