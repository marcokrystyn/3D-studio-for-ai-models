//! A skill pack teaches the AI model one kind of product and gives the engine
//! presets and checks for it. The format is described in docs/SKILL_PACK_FORMAT.md.

use apparel_engine::validate::{Issue, Limits, ValidationReport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Version of the pack format this build understands.
pub const FORMAT: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{pack}: {text}")]
    Pack { pack: String, text: String },
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub id: String,
    pub version: String,
    pub description: String,
    /// Image-to-3D models the pack was tuned for, empty for all.
    #[serde(default)]
    pub compatible_models: Vec<String>,
    #[serde(default = "free")]
    pub tier: String,
    #[serde(default)]
    pub presets: BTreeMap<String, Preset>,
    /// Python checks for pack authors, run by `skills validate --run-scripts`.
    #[serde(default)]
    pub scripts: Vec<String>,
}

fn free() -> String {
    "free".into()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Image,
    Garment,
    Scad,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preset {
    pub description: String,
    pub source: Source,
    /// Height of the finished model.
    pub height_mm: Option<f64>,
    pub triangles: usize,
    pub smooth: usize,
    /// Cloth only: cut of the garment and thickness of the printed wall.
    pub cut: String,
    pub wall_mm: f64,
    pub limits: Limits,
    /// Most separate parts the model may have.
    pub max_parts: Option<usize>,
    /// Allowed width divided by height.
    pub width_to_height: Option<[f64; 2]>,
}

impl Default for Preset {
    fn default() -> Preset {
        Preset {
            description: String::new(),
            source: Source::Image,
            height_mm: None,
            triangles: 60_000,
            smooth: 2,
            cut: "regular".into(),
            wall_mm: 1.6,
            limits: Limits::default(),
            max_parts: None,
            width_to_height: None,
        }
    }
}

impl Preset {
    /// Checks beyond printability: does the model look like the product?
    pub fn check(&self, r: &mut ValidationReport) {
        let mut add = |text: String| {
            r.issues.push(Issue {
                level: "warning",
                text,
                fix: None,
            })
        };
        if let Some(n) = self.max_parts.filter(|&n| r.parts > n) {
            add(format!("The product should have at most {n} part(s), this model has {}.", r.parts));
        }
        if let Some([lo, hi]) = self.width_to_height {
            let k = r.size_mm[0].max(r.size_mm[1]) / r.size_mm[2].max(1e-9);
            if k < lo || k > hi {
                add(format!(
                    "Width to height is {k:.2}, this product should be between {lo} and {hi}. The picture was probably misread."
                ));
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pack {
    pub manifest: Manifest,
    /// Texts for the AI model by their path in the pack, `SKILL.md` among them.
    pub texts: BTreeMap<String, String>,
    /// Empty for packs built into the application.
    pub dir: Option<PathBuf>,
}

macro_rules! builtin {
    ($($id:literal: $($file:literal),+;)+) => {
        &[$(($id, include_str!(concat!("../../../skills/", $id, "/manifest.json")),
            &[$(($file, include_str!(concat!("../../../skills/", $id, "/", $file)))),+])),+]
    };
}

type Files = &'static [(&'static str, &'static str)];
const BUILTIN: &[(&str, &str, Files)] = builtin! {
    "apparel-core": "SKILL.md", "references/printing.md", "references/pictures.md";
    "apparel-tee": "SKILL.md", "references/garment-specs.md";
    "apparel-hoodie": "SKILL.md";
};

impl Pack {
    fn new(json: &str, texts: BTreeMap<String, String>, dir: Option<PathBuf>, name: &str) -> Result<Pack> {
        let bad = |text: String| Error::Pack { pack: name.into(), text };
        let m: Manifest = serde_json::from_str(json).map_err(|e| bad(format!("manifest.json: {e}")))?;
        if m.format != FORMAT {
            return Err(bad(format!("uses format {}, this application knows format {FORMAT}", m.format)));
        }
        if m.id != name || !m.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(bad("the id must match the folder and use only a-z, 0-9 and -".into()));
        }
        if m.version.split('.').count() != 3 || m.version.split('.').any(|n| n.parse::<u32>().is_err()) {
            return Err(bad(format!("`{}` is not a version like 1.0.0", m.version)));
        }
        let skill = texts
            .get("SKILL.md")
            .ok_or_else(|| bad("SKILL.md is missing".into()))?
            .replace("\r\n", "\n");
        let head = skill
            .strip_prefix("---\n")
            .and_then(|s| s.split_once("\n---"))
            .map(|s| s.0)
            .unwrap_or("");
        for field in ["name:", "description:"] {
            if !head.lines().any(|l| l.starts_with(field) && l.len() > field.len() + 1) {
                return Err(bad(format!("SKILL.md has no `{field}` at the top")));
            }
        }
        for (name, p) in &m.presets {
            let sane = p.height_mm.is_none_or(|h| h > 0.0 && h < 2000.0) && p.triangles >= 100 && p.wall_mm > 0.0 && p.smooth <= 50;
            if !sane || p.description.is_empty() {
                return Err(bad(format!("preset `{name}` has no description or a value out of range")));
            }
        }
        for s in &m.scripts {
            if !dir.as_ref().is_some_and(|d| d.join("scripts").join(s).is_file()) && dir.is_some() || s.contains(['/', '\\']) {
                return Err(bad(format!("script `{s}` is not in scripts/")));
            }
        }
        Ok(Pack { manifest: m, texts, dir })
    }

    pub fn open(dir: &Path) -> Result<Pack> {
        let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let read = |p: &Path| {
            std::fs::read_to_string(p).map_err(|e| Error::Pack {
                pack: name.clone(),
                text: format!("{}: {e}", p.display()),
            })
        };
        let mut texts = BTreeMap::from([("SKILL.md".to_string(), read(&dir.join("SKILL.md"))?)]);
        if let Ok(list) = std::fs::read_dir(dir.join("references")) {
            for p in list
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "md"))
            {
                texts.insert(
                    format!("references/{}", p.file_name().unwrap_or_default().to_string_lossy()),
                    read(&p)?,
                );
            }
        }
        Pack::new(&read(&dir.join("manifest.json"))?, texts, Some(dir.into()), &name)
    }
}

/// All packs and the reasons why some could not be loaded.
#[derive(Default)]
pub struct Skills {
    pub packs: BTreeMap<String, Pack>,
    pub errors: Vec<String>,
}

impl Skills {
    /// Reads everything again on every call. The packs are small texts, so a
    /// change in a folder shows up at once without a watcher.
    pub fn load(dirs: &[PathBuf]) -> Skills {
        let mut s = Skills::default();
        for (id, json, files) in BUILTIN {
            let texts = files.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect();
            match Pack::new(json, texts, None, id) {
                Ok(p) => drop(s.packs.insert(id.to_string(), p)),
                Err(e) => s.errors.push(e.to_string()),
            }
        }
        for dir in dirs {
            let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.join("manifest.json").is_file())
                .collect();
            found.sort();
            for d in found
                .iter()
                .filter(|d| !d.file_name().unwrap_or_default().to_string_lossy().starts_with(['_', '.']))
            {
                match Pack::open(d) {
                    Ok(p) => drop(s.packs.insert(p.manifest.id.clone(), p)),
                    Err(e) => s.errors.push(e.to_string()),
                }
            }
        }
        s
    }

    pub fn preset(&self, name: &str) -> Result<(&Pack, &Preset)> {
        self.packs
            .values()
            .find_map(|p| p.manifest.presets.get(name).map(|q| (p, q)))
            .ok_or_else(|| {
                Error::NotFound(format!(
                    "unknown preset `{name}`, available: {}",
                    self.presets().into_iter().map(|p| p.0).collect::<Vec<_>>().join(", ")
                ))
            })
    }

    pub fn presets(&self) -> Vec<(&str, &Preset)> {
        self.packs
            .values()
            .flat_map(|p| p.manifest.presets.iter().map(|(n, q)| (n.as_str(), q)))
            .collect()
    }

    /// Text of a pack: `apparel-core` or `apparel-core/references/printing.md`.
    pub fn text(&self, path: &str) -> Result<&str> {
        let (id, file) = path.split_once('/').unwrap_or((path, "SKILL.md"));
        let pack = self.packs.get(id).ok_or_else(|| {
            Error::NotFound(format!(
                "unknown skill `{id}`, available: {}",
                self.packs.keys().cloned().collect::<Vec<_>>().join(", ")
            ))
        })?;
        let files = || pack.texts.keys().cloned().collect::<Vec<_>>().join(", ");
        pack.texts
            .get(file)
            .map(String::as_str)
            .ok_or_else(|| Error::NotFound(format!("`{id}` has no `{file}`, available: {}", files())))
    }
}

/// Unpacks a zipped pack into `dir` after checking it.
pub fn install(zip: &Path, dir: &Path) -> Result<Pack> {
    let bad = |text: String| Error::Pack {
        pack: zip.display().to_string(),
        text,
    };
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip)?).map_err(|e| bad(e.to_string()))?;
    let temp = dir.join(format!(".install-{}", std::process::id()));
    let mut unpack = || {
        let mut total = 0;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| bad(e.to_string()))?;
            // Refuses paths that lead out of the folder.
            let name = f.enclosed_name().ok_or_else(|| bad(format!("entry {i} has an unsafe path")))?;
            total += f.size();
            if total > 50_000_000 || f.is_symlink() {
                return Err(bad("the pack is too large or contains links".into()));
            }
            let to = temp.join(name);
            if f.is_dir() {
                std::fs::create_dir_all(to)?;
            } else {
                std::fs::create_dir_all(to.parent().unwrap())?;
                std::io::copy(&mut std::io::Read::take(&mut f, 50_000_000), &mut std::fs::File::create(to)?)?;
            }
        }
        let root = std::fs::read_dir(&temp)?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.join("manifest.json").is_file());
        let root = root.ok_or_else(|| bad("there is no folder with manifest.json inside".into()))?;
        let pack = Pack::open(&root)?;
        let to = dir.join(&pack.manifest.id);
        if to.exists() {
            return Err(bad(format!(
                "`{}` is already installed, remove {} first",
                pack.manifest.id,
                to.display()
            )));
        }
        std::fs::rename(root, &to)?;
        Pack::open(&to)
    };
    let result = unpack();
    let _ = std::fs::remove_dir_all(&temp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("apparel-skills-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const SKILL: &str = "---\nname: mug\ndescription: Mugs.\n---\n# Mug\n";
    const MANIFEST: &str = r#"{"format":1,"id":"mug","version":"1.0.0","description":"Mugs","presets":{"mug":{"description":"A mug"}}}"#;

    #[test]
    fn builtin_packs_are_valid() {
        let s = Skills::load(&[]);
        assert!(s.errors.is_empty(), "{:?}", s.errors);
        assert_eq!(s.packs.len(), 3);
        for p in ["default", "tee", "tee-pattern", "scad"] {
            assert!(s.preset(p).is_ok(), "{p}");
        }
        assert!(s.text("apparel-core").unwrap().contains("generate_3d"));
        assert!(
            s.text("apparel-core/nope.md")
                .unwrap_err()
                .to_string()
                .contains("references/printing.md")
        );
    }

    #[test]
    fn changes_in_a_folder_show_up_at_once() {
        let d = temp("reload");
        std::fs::create_dir_all(d.join("mug")).unwrap();
        std::fs::write(d.join("mug/SKILL.md"), SKILL).unwrap();
        std::fs::write(d.join("mug/manifest.json"), MANIFEST).unwrap();
        let dirs = [d.clone()];
        assert_eq!(Skills::load(&dirs).preset("mug").unwrap().1.description, "A mug");
        std::fs::write(d.join("mug/manifest.json"), MANIFEST.replace("A mug", "A cup")).unwrap();
        assert_eq!(Skills::load(&dirs).preset("mug").unwrap().1.description, "A cup");
        std::fs::write(d.join("mug/manifest.json"), MANIFEST.replace("1.0.0", "one")).unwrap();
        let s = Skills::load(&dirs);
        assert!(s.errors[0].contains("version") && s.preset("mug").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn installs_a_zip_and_refuses_paths_that_escape() {
        let d = temp("zip");
        let pack = |name: &str, files: &[(&str, &str)]| {
            let p = d.join(name);
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            for (n, t) in files {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(t.as_bytes()).unwrap();
            }
            z.finish().unwrap();
            p
        };
        let good = pack("good.zip", &[("mug/manifest.json", MANIFEST), ("mug/SKILL.md", SKILL)]);
        let to = d.join("skills");
        std::fs::create_dir_all(&to).unwrap();
        assert_eq!(install(&good, &to).unwrap().manifest.id, "mug");
        assert!(install(&good, &to).unwrap_err().to_string().contains("already installed"));
        let evil = pack("evil.zip", &[("../evil.txt", "x")]);
        assert!(install(&evil, &to).is_err() && !d.join("evil.txt").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
