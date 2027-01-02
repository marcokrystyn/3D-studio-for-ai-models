//! Generate, refine, validate and export. The command line, the MCP server and
//! the desktop application are thin layers over this crate.

pub mod clients;
pub mod library;
pub mod refine;
pub mod usage;

pub use apparel_codegen as codegen;
pub use apparel_engine as engine;
pub use apparel_i2d as i2d;
pub use apparel_license as license;
pub use apparel_skills as skills;

use engine::export::{self, Format};
use engine::validate::{Limits, ValidationReport, validate};
use engine::{Mesh, repair};
use library::{Entry, Library, digest};
use serde::{Deserialize, Serialize};
use skills::{Preset, Skills, Source};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Input(String),
    #[error("{0}")]
    Engine(#[from] engine::Error),
    #[error("{0}")]
    I2d(#[from] i2d::Error),
    #[error("{0}")]
    Codegen(#[from] codegen::Error),
    #[error("{0}")]
    Skills(#[from] skills::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenerateOptions {
    pub height_mm: Option<f64>,
    pub triangles: Option<usize>,
    pub smooth: Option<usize>,
    pub model: Option<String>,
    pub resolution: Option<usize>,
    pub cut: Option<String>,
    pub wall_mm: Option<f64>,
    pub color: Option<String>,
    pub script: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExportOptions {
    /// Where to save. By default the `exports` folder of the application.
    pub path: Option<PathBuf>,
    pub overwrite: bool,
    pub name: Option<String>,
    /// GLB with a texture atlas and PBR maps.
    pub textured: bool,
    pub roughness: Option<f32>,
}

/// Short answer for the AI model and for the interface.
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub mesh_id: String,
    pub size_mm: [f64; 3],
    pub triangles: usize,
    pub printable: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<engine::validate::Issue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

pub struct Studio {
    pub home: PathBuf,
    pub library: Library,
    pub models: i2d::models::Store,
    /// Inference needs most of the memory, so only one runs at a time.
    busy: Mutex<()>,
}

/// `~/.apparel-studio`, or `APPAREL_STUDIO_HOME`.
pub fn default_home() -> PathBuf {
    if let Some(h) = std::env::var_os("APPAREL_STUDIO_HOME") {
        return h.into();
    }
    std::env::home_dir().unwrap_or_default().join(".apparel-studio")
}

pub fn color(hex: &str) -> Result<[u8; 3]> {
    let h = hex.trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).ok().filter(|_| h.len() == 6 && h.is_ascii());
    n.map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
        .ok_or_else(|| Error::Input(format!("`{hex}` is not a colour like #1f3d2f")))
}

impl Studio {
    pub fn open(home: PathBuf) -> Result<Studio> {
        for d in ["models", "cache", "library", "skills", "logs", "exports"] {
            std::fs::create_dir_all(home.join(d))?;
        }
        Ok(Studio {
            library: Library::new(home.join("library"), home.join("cache")),
            models: i2d::models::Store::new(home.join("models")),
            home,
            busy: Mutex::new(()),
        })
    }

    /// Packs built in, installed and, for their authors, from `APPAREL_STUDIO_SKILLS`.
    pub fn skills(&self) -> Skills {
        let extra = std::env::var_os("APPAREL_STUDIO_SKILLS").map(PathBuf::from);
        Skills::load(&[Some(self.home.join("skills")), extra].into_iter().flatten().collect::<Vec<_>>())
    }

    pub fn license(&self) -> license::Status {
        license::status(&self.home.join("license.jwt"))
    }

    pub fn generate(&self, picture: Option<&Path>, preset: &str, o: &GenerateOptions, progress: &mut dyn FnMut(&str)) -> Result<Summary> {
        let skills = self.skills();
        let p = skills.preset(preset)?.1;
        let height = o.height_mm.or(p.height_mm);
        if height.is_some_and(|h| !(5.0..=2000.0).contains(&h)) {
            return Err(Error::Input("height_mm must be between 5 and 2000".into()));
        }
        let mut notes = vec![];
        let mut m = match p.source {
            Source::Image => {
                let picture = picture.ok_or_else(|| Error::Input(format!("preset `{preset}` needs image_path")))?;
                if !picture.is_file() {
                    return Err(Error::Input(format!("there is no picture at {}", picture.display())));
                }
                notes.push("The sides the picture does not show are a guess.".into());
                self.from_picture(picture, o, progress)?
            }
            Source::Garment => {
                let cut = o.cut.as_deref().unwrap_or(&p.cut);
                let rgb = color(o.color.as_deref().unwrap_or("#d8d8d8"))?;
                progress("pattern");
                codegen::garment::tshirt(cut, height.unwrap_or(120.0), o.wall_mm.unwrap_or(p.wall_mm), rgb)?
            }
            Source::Scad => {
                let code = o
                    .script
                    .as_deref()
                    .ok_or_else(|| Error::Input(format!("preset `{preset}` needs OpenSCAD code in options.script")))?;
                progress("openscad");
                codegen::openscad::run(code, &self.home.join("cache").join(format!("scad-{}", digest(&[code.as_bytes()]))))?
            }
        };
        progress("repair");
        if p.source == Source::Image {
            let deg = repair::stand(&mut m);
            if deg > 0.0 {
                notes.push(format!(
                    "Stood up by {deg:.0}° to remove the tilt of the camera. If it leans now, use `rotate x {deg:.0}`."
                ));
            }
        }
        let triangles = o.triangles.unwrap_or(p.triangles).clamp(100, 2_000_000);
        finish(&mut m, height, o.smooth.unwrap_or(p.smooth).min(50), triangles, &mut notes)?;
        if let (Some(c), Source::Scad) = (&o.color, &p.source) {
            m.color = vec![color(c)?; m.v.len()];
        }
        let source = match p.source {
            Source::Image => picture.map(|p| p.display().to_string()).unwrap_or_default(),
            _ => serde_json::to_string(o).unwrap_or_default(),
        };
        let id = self.library.save(
            &m,
            Entry {
                preset: preset.into(),
                source,
                ..Entry::default()
            },
        )?;
        Ok(self.summary(id, &m, p, notes))
    }

    /// The raw model of a picture is cached: another size takes no new inference.
    fn from_picture(&self, picture: &Path, o: &GenerateOptions, progress: &mut dyn FnMut(&str)) -> Result<Mesh> {
        let info = i2d::gpu::info(&self.models.manifest);
        let id = o
            .model
            .clone()
            .or(info.selected_model)
            .ok_or_else(|| Error::Input(info.reason.clone()))?;
        let model = self.models.manifest.find(&id)?;
        self.models.ready(model)?;
        let options = i2d::Options {
            resolution: o.resolution.unwrap_or(192).clamp(64, 320),
            cuda: info.backend == "cuda",
        };
        let key = digest(&[&std::fs::read(picture)?, model.id.as_bytes(), &options.resolution.to_le_bytes()]);
        if let Some(m) = self.library.cached(&key) {
            return Ok(m);
        }
        let _one = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        let m = i2d::run(&self.models, model, picture, &options, progress)?;
        self.library.cache(&key, &m)?;
        Ok(m)
    }

    pub fn refine(&self, id: &str, instruction: &str) -> Result<Summary> {
        let (mut m, entry) = self.library.load(id)?;
        let mut notes = vec![];
        refine::apply(&mut m, instruction, &mut notes)?;
        let skills = self.skills();
        let preset = skills.preset(&entry.preset).map(|p| p.1.clone()).unwrap_or_default();
        let next = Entry {
            preset: entry.preset,
            source: entry.source,
            parent: Some(id.into()),
            instruction: Some(instruction.into()),
            ..Entry::default()
        };
        let new = self.library.save(&m, next)?;
        Ok(self.summary(new, &m, &preset, notes))
    }

    pub fn validate(&self, id: &str, limits: Option<Limits>) -> Result<ValidationReport> {
        let (m, entry) = self.library.load(id)?;
        let skills = self.skills();
        let preset = skills.preset(&entry.preset).map(|p| p.1.clone()).unwrap_or_default();
        Ok(report(&m, limits.as_ref().unwrap_or(&preset.limits), &preset))
    }

    /// Limits of the preset a model was made with, as a base for the user's own.
    pub fn limits(&self, id: &str) -> Result<Limits> {
        let entry = self.library.load(id)?.1;
        Ok(self.skills().preset(&entry.preset).map(|p| p.1.limits.clone()).unwrap_or_default())
    }

    pub fn export(&self, id: &str, format: Format, o: &ExportOptions) -> Result<PathBuf> {
        let (m, entry) = self.library.load(id)?;
        let name = o.name.clone().unwrap_or_else(|| entry.preset.clone());
        let safe: String = name
            .chars()
            .map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '-' })
            .take(60)
            .collect();
        let (path, own) = match &o.path {
            Some(p) => (p.clone(), false),
            None => (
                self.home
                    .join("exports")
                    .join(format!("{}-{id}.{}", safe.trim(), format.extension())),
                true,
            ),
        };
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_none_or(|e| !e.eq_ignore_ascii_case(format.extension()))
        {
            return Err(Error::Input(format!("the path must end with .{}", format.extension())));
        }
        if !path.is_absolute() {
            return Err(Error::Input("the path must be absolute".into()));
        }
        if !own && !o.overwrite && path.exists() {
            return Err(Error::Input(format!(
                "{} already exists, pass overwrite to replace it",
                path.display()
            )));
        }
        let options = export::Options {
            name,
            textured: o.textured,
            roughness: o.roughness.unwrap_or(0.85).clamp(0.0, 1.0),
        };
        export::write(&m, &path, format, &options)?;
        Ok(path)
    }

    /// Brings a file made elsewhere into the library.
    pub fn import(&self, path: &Path) -> Result<(String, Mesh)> {
        let m = engine::import::read(path)?;
        let id = self.library.save(
            &m,
            Entry {
                preset: "default".into(),
                source: path.display().to_string(),
                ..Entry::default()
            },
        )?;
        Ok((id, m))
    }

    fn summary(&self, mesh_id: String, m: &Mesh, p: &Preset, notes: Vec<String>) -> Summary {
        let r = report(m, &p.limits, p);
        Summary {
            mesh_id,
            size_mm: r.size_mm,
            triangles: r.triangles,
            printable: r.printable,
            issues: r.issues,
            notes,
        }
    }
}

fn report(m: &Mesh, limits: &Limits, p: &Preset) -> ValidationReport {
    let mut r = validate(m, limits);
    p.check(&mut r);
    r
}

fn finish(m: &mut Mesh, height: Option<f64>, smooth: usize, triangles: usize, notes: &mut Vec<String>) -> Result<()> {
    repair::clean(m);
    repair::drop_specks(m, 0.01);
    // Simplifying first makes everything after it faster.
    repair::decimate(m, triangles.max(1000));
    repair::smooth(m, smooth);
    let r = repair::repair(m);
    if r.rebuilt {
        notes.push("The surface was rebuilt on a grid, very fine details are gone.".into());
    }
    repair::decimate(m, triangles);
    if m.f.is_empty() {
        return Err(engine::Error::Empty.into());
    }
    m.place(height);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn studio(name: &str) -> Studio {
        let home = std::env::temp_dir().join(format!("apparel-service-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        Studio::open(home).unwrap()
    }

    #[test]
    fn a_shirt_goes_from_pattern_to_files() {
        let s = studio("shirt");
        let o = GenerateOptions {
            cut: Some("oversized".into()),
            color: Some("#1f3d2f".into()),
            ..Default::default()
        };
        let a = s.generate(None, "tee-pattern", &o, &mut |_| {}).unwrap();
        assert!(a.printable && a.size_mm[2] == 120.0, "{a:?}");
        // The same input gives the same model and the same id.
        assert_eq!(s.generate(None, "tee-pattern", &o, &mut |_| {}).unwrap().mesh_id, a.mesh_id);
        let b = s.refine(&a.mesh_id, "height 90; simplify 20000").unwrap();
        assert!(b.size_mm[2] == 90.0 && b.triangles <= 20000 && b.mesh_id != a.mesh_id, "{b:?}");
        for f in [Format::Stl, Format::ThreeMf, Format::Glb, Format::Obj] {
            let p = s.export(&b.mesh_id, f, &ExportOptions::default()).unwrap();
            assert!(std::fs::metadata(p).unwrap().len() > 10_000);
        }
        let own = ExportOptions {
            path: Some(s.home.join("mine.stl")),
            ..Default::default()
        };
        s.export(&b.mesh_id, Format::Stl, &own).unwrap();
        assert!(
            s.export(&b.mesh_id, Format::Stl, &own)
                .unwrap_err()
                .to_string()
                .contains("overwrite")
        );
        assert!(s.export(&b.mesh_id, Format::Glb, &own).is_err());
        std::fs::remove_dir_all(&s.home).unwrap();
    }

    #[test]
    fn errors_say_what_to_do() {
        let s = studio("errors");
        let none = GenerateOptions::default();
        let text = |r: Result<Summary>| r.unwrap_err().to_string();
        assert!(text(s.generate(None, "default", &none, &mut |_| {})).contains("image_path"));
        assert!(text(s.generate(None, "nope", &none, &mut |_| {})).contains("tee-pattern"));
        assert!(text(s.generate(None, "scad", &none, &mut |_| {})).contains("options.script"));
        assert!(text(s.refine("abc", "repair")).contains("abc"));
        assert!(color("#12345").is_err() && color("žluťá").is_err());
        std::fs::remove_dir_all(&s.home).unwrap();
    }
}
