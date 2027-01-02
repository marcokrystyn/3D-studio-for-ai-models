//! STL, 3MF, OBJ and GLB. The same mesh always gives the same bytes.

mod glb;
mod threemf;

pub use glb::glb;
pub use threemf::threemf;

use crate::mesh::Mesh;
use crate::{Error, Result};
use std::fmt::Write;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Stl,
    #[serde(rename = "3mf")]
    ThreeMf,
    Glb,
    Obj,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Stl => "stl",
            Format::ThreeMf => "3mf",
            Format::Glb => "glb",
            Format::Obj => "obj",
        }
    }
}

impl std::str::FromStr for Format {
    type Err = Error;
    fn from_str(s: &str) -> Result<Format> {
        match s.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "stl" => Ok(Format::Stl),
            "3mf" => Ok(Format::ThreeMf),
            "glb" => Ok(Format::Glb),
            "obj" => Ok(Format::Obj),
            _ => Err(Error::Format(format!("unknown format `{s}`, use stl, 3mf, glb or obj"))),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub name: String,
    /// GLB only: texture atlas with PBR maps instead of vertex colours.
    pub textured: bool,
    /// 0 is a mirror, 1 is chalk.
    pub roughness: f32,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            name: "model".into(),
            textured: false,
            roughness: 0.85,
        }
    }
}

/// Writes the model and, for OBJ, its material next to it.
pub fn write(m: &Mesh, path: &Path, format: Format, o: &Options) -> Result<()> {
    if m.f.is_empty() {
        return Err(Error::Empty);
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let bytes = match format {
        Format::Stl => stl(m),
        Format::ThreeMf => threemf(m, o)?,
        Format::Glb => glb(m, o)?,
        Format::Obj => {
            let mtl = path.with_extension("mtl");
            std::fs::write(&mtl, format!("newmtl body\nKd 0.8 0.8 0.8\nPr {}\nPm 0\n", o.roughness))?;
            obj(m, &mtl.file_name().unwrap_or_default().to_string_lossy()).into_bytes()
        }
    };
    Ok(std::fs::write(path, bytes)?)
}

/// Binary STL in millimetres.
pub fn stl(m: &Mesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(84 + m.f.len() * 50);
    let mut head = [0u8; 80];
    let text = b"apparel-studio, units: mm";
    head[..text.len()].copy_from_slice(text);
    out.extend(head);
    out.extend((m.f.len() as u32).to_le_bytes());
    for f in 0..m.f.len() {
        let t = m.tri(f);
        for p in [m.cross(f).unit(), t[0], t[1], t[2]] {
            for c in p.0 {
                out.extend((c as f32 + 0.0).to_le_bytes());
            }
        }
        out.extend([0, 0]);
    }
    out
}

/// OBJ in millimetres, vertex colours after the coordinates.
pub fn obj(m: &Mesh, mtl: &str) -> String {
    let mut s = format!("# units: mm\nmtllib {mtl}\nusemtl body\n");
    for (i, p) in m.v.iter().enumerate() {
        let [x, y, z] = p.0.map(|c| c as f32);
        write!(s, "v {x} {y} {z}").unwrap();
        if let Some(c) = m.color.get(i) {
            let [r, g, b] = c.map(|c| c as f32 / 255.0);
            write!(s, " {r:.4} {g:.4} {b:.4}").unwrap();
        }
        s.push('\n');
    }
    for t in &m.f {
        writeln!(s, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1).unwrap();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import;
    use crate::mesh::{cuboid, sphere};

    fn coloured() -> Mesh {
        let mut m = sphere(10.0, 12);
        m.color = (0..m.v.len()).map(|i| [(i % 250) as u8, 80, 160]).collect();
        m
    }

    #[test]
    fn stl_and_obj_survive_a_round_trip() {
        let m = coloured();
        let a = import::stl(&stl(&m)).unwrap();
        assert_eq!((a.f.len(), a.v.len()), (m.f.len(), m.v.len()));
        assert!((a.volume() - m.volume()).abs() < 0.01);
        let b = import::obj(&obj(&m, "x.mtl")).unwrap();
        assert_eq!((&b.f, &b.color), (&m.f, &m.color));
    }

    #[test]
    fn exports_are_bit_exact() {
        let (m, o) = (
            coloured(),
            Options {
                textured: true,
                ..Options::default()
            },
        );
        assert_eq!(stl(&m), stl(&m));
        assert_eq!(threemf(&m, &o).unwrap(), threemf(&m, &o).unwrap());
        assert_eq!(glb(&m, &o).unwrap(), glb(&m, &o).unwrap());
    }

    #[test]
    fn stl_has_the_documented_layout() {
        let b = stl(&cuboid(1.0, 2.0, 3.0));
        assert_eq!(b.len(), 84 + 12 * 50);
        assert_eq!(u32::from_le_bytes(b[80..84].try_into().unwrap()), 12);
        assert!(!b.starts_with(b"solid"));
    }

    #[test]
    fn glb_is_consistent() {
        for textured in [false, true] {
            let b = glb(
                &coloured(),
                &Options {
                    textured,
                    ..Options::default()
                },
            )
            .unwrap();
            let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
            assert_eq!((&b[..4], n(4), n(8)), (&b"glTF"[..], 2, b.len()));
            let json: serde_json::Value = serde_json::from_slice(&b[20..20 + n(12)]).unwrap();
            let bin = n(20 + n(12));
            assert_eq!(json["buffers"][0]["byteLength"].as_u64().unwrap() as usize, bin);
            for v in json["bufferViews"].as_array().unwrap() {
                assert!((v["byteOffset"].as_u64().unwrap() + v["byteLength"].as_u64().unwrap()) as usize <= bin);
            }
            assert_eq!(
                json["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"].is_object(),
                textured
            );
        }
    }

    #[test]
    fn threemf_keeps_units_and_colours() {
        let b = threemf(
            &coloured(),
            &Options {
                name: "a & <b>".into(),
                ..Options::default()
            },
        )
        .unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut z.by_name("3D/3dmodel.model").unwrap(), &mut xml).unwrap();
        assert!(xml.contains("unit=\"millimeter\"") && xml.contains("m:colorgroup") && xml.contains("a &amp; &lt;b&gt;"));
        assert!(z.by_name("[Content_Types].xml").is_ok() && z.by_name("_rels/.rels").is_ok());
    }
}
