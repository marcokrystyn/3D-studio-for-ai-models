//! The five tools: what the model sees at first, and the details it can ask for.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use studio::engine::export::Format;
use studio::{ExportOptions, GenerateOptions, Studio, refine};

/// Name, sentence, required parameters, optional parameters.
type Brief = (&'static str, &'static str, &'static [&'static str], &'static [&'static str]);

const TOOLS: [Brief; 5] = [
    (
        "generate_3d",
        "Make a 3D model from a picture or a preset. Call get_schema(\"apparel-core\") first.",
        &["preset"],
        &["image_path", "options"],
    ),
    (
        "refine_3d",
        "Change a model: size, rotation, smoothing, repair.",
        &["mesh_id", "instruction"],
        &[],
    ),
    ("validate_for_print", "Check a model for 3D printing.", &["mesh_id"], &["options"]),
    (
        "export_mesh",
        "Save a model as stl, 3mf, glb or obj.",
        &["mesh_id", "format"],
        &["options"],
    ),
    ("get_schema", "Details of a tool, or the guide of a skill.", &["tool_name"], &[]),
];

fn kind(name: &str) -> Value {
    json!({ "type": if name == "options" { "object" } else { "string" } })
}

/// What `tools/list` sends: names, one sentence and bare parameters.
pub fn brief() -> Vec<(&'static str, &'static str, Map<String, Value>)> {
    TOOLS
        .iter()
        .map(|(name, text, required, optional)| {
            let properties: Map<String, Value> = required.iter().chain(*optional).map(|p| (p.to_string(), kind(p))).collect();
            let schema = json!({ "type": "object", "properties": properties, "required": required });
            (*name, *text, schema.as_object().unwrap().clone())
        })
        .collect()
}

pub fn full(name: &str, s: &Studio) -> Option<Value> {
    let text = TOOLS.iter().find(|t| t.0 == name)?.1;
    let id = json!({ "type": "string", "description": "mesh_id from an earlier answer" });
    let (required, properties) = match name {
        "generate_3d" => {
            let skills = s.skills();
            let presets: Map<String, Value> = skills
                .presets()
                .into_iter()
                .map(|(n, p)| (n.to_string(), json!(p.description)))
                .collect();
            (
                json!(["preset"]),
                json!({
                    "image_path": { "type": "string", "description": "Full path of a PNG, JPEG or WebP. Only for presets made from a picture." },
                    "preset": { "enum": presets.keys().collect::<Vec<_>>(), "description": presets },
                    "options": { "type": "object", "additionalProperties": false, "properties": {
                        "height_mm": { "type": "number", "minimum": 5, "maximum": 2000, "description": "Height of the finished model" },
                        "triangles": { "type": "integer", "minimum": 100 },
                        "smooth": { "type": "integer", "minimum": 0, "maximum": 50 },
                        "resolution": { "type": "integer", "minimum": 64, "maximum": 320, "description": "Detail from a picture, default 192. Time grows quickly." },
                        "model": { "type": "string", "description": "Leave out. Forces an image-to-3D model." },
                        "cut": { "enum": studio::codegen::garment::cuts() },
                        "wall_mm": { "type": "number", "minimum": 0.4, "maximum": 10, "description": "Cloth thickness for tee-pattern" },
                        "color": { "type": "string", "pattern": "^#[0-9a-fA-F]{6}$", "description": "For tee-pattern and scad" },
                        "script": { "type": "string", "description": "OpenSCAD code for preset scad, millimetres, +Z up, without include, use and import" }
                    } }
                }),
            )
        }
        "refine_3d" => (
            json!(["mesh_id", "instruction"]),
            json!({
                "mesh_id": id,
                "instruction": { "type": "string", "description": format!("Commands separated by `;`. {}", refine::COMMANDS), "examples": ["height 120; flat base 1", "rotate x 90; repair"] }
            }),
        ),
        "validate_for_print" => (
            json!(["mesh_id"]),
            json!({
                "mesh_id": id,
                "options": { "type": "object", "additionalProperties": false, "description": "Defaults come from the preset", "properties": {
                    "min_wall_mm": { "type": "number" },
                    "overhang_deg": { "type": "number", "description": "From the vertical" },
                    "bed_mm": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 }
                } }
            }),
        ),
        "export_mesh" => (
            json!(["mesh_id", "format"]),
            json!({
                "mesh_id": id,
                "format": { "enum": ["stl", "3mf", "glb", "obj"], "description": "3mf keeps colours and units, glb is for the web" },
                "options": { "type": "object", "additionalProperties": false, "properties": {
                    "path": { "type": "string", "description": "Full path with the right extension. Left out, the file goes to the exports folder." },
                    "overwrite": { "type": "boolean", "description": "Only when the user agreed" },
                    "name": { "type": "string" },
                    "textured": { "type": "boolean", "description": "glb only: texture with PBR maps instead of vertex colours" },
                    "roughness": { "type": "number", "minimum": 0, "maximum": 1 }
                } }
            }),
        ),
        _ => {
            let skills = s.skills();
            let guides: Map<String, Value> = skills
                .packs
                .values()
                .map(|p| (p.manifest.id.clone(), json!(p.manifest.description)))
                .collect();
            (
                json!(["tool_name"]),
                json!({ "tool_name": { "type": "string", "description": "A tool, a skill, or a file of a skill like apparel-core/references/printing.md", "skills": guides } }),
            )
        }
    };
    Some(json!({ "name": name, "description": text, "inputSchema": { "type": "object", "properties": properties, "required": required } }))
}

fn args<T: DeserializeOwned>(a: Map<String, Value>, tool: &str) -> Result<T, String> {
    serde_json::from_value(Value::Object(a)).map_err(|e| format!("{e}. See get_schema(\"{tool}\")"))
}

/// Some clients send nested objects as text.
fn object<'de, D: serde::Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    use serde::de::Error;
    match Value::deserialize(d)? {
        Value::Null => Ok(T::default()),
        Value::String(s) => serde_json::from_str(&s).map_err(D::Error::custom),
        v => serde_json::from_value(v).map_err(D::Error::custom),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Generate {
    image_path: Option<PathBuf>,
    preset: String,
    #[serde(default, deserialize_with = "object")]
    options: GenerateOptions,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Refine {
    mesh_id: String,
    instruction: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Validate {
    mesh_id: String,
    #[serde(default, deserialize_with = "object")]
    options: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    mesh_id: String,
    format: String,
    #[serde(default, deserialize_with = "object")]
    options: ExportOptions,
}

#[derive(Deserialize)]
struct Schema {
    tool_name: String,
}

pub fn call(s: &Studio, name: &str, a: Map<String, Value>) -> Result<String, String> {
    let text = |v: &dyn erased::Json| v.text();
    match name {
        "generate_3d" => {
            let g: Generate = args(a, name)?;
            let picture = g.image_path.filter(|p| !p.as_os_str().is_empty());
            s.generate(picture.as_deref(), &g.preset, &g.options, &mut |_| {})
                .map(|r| text(&r))
                .map_err(|e| e.to_string())
        }
        "refine_3d" => {
            let r: Refine = args(a, name)?;
            s.refine(&r.mesh_id, &r.instruction).map(|r| text(&r)).map_err(|e| e.to_string())
        }
        "validate_for_print" => {
            let v: Validate = args(a, name)?;
            // The user's values over those of the preset.
            let mut limits = serde_json::to_value(s.limits(&v.mesh_id).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            for (k, x) in v.options {
                *limits
                    .get_mut(&k)
                    .ok_or_else(|| format!("unknown option `{k}`. See get_schema(\"{name}\")"))? = x;
            }
            let limits = serde_json::from_value(limits).map_err(|e| e.to_string())?;
            s.validate(&v.mesh_id, Some(limits)).map(|r| text(&r)).map_err(|e| e.to_string())
        }
        "export_mesh" => {
            let e: Export = args(a, name)?;
            let format: Format = e.format.parse().map_err(|e: studio::engine::Error| e.to_string())?;
            s.export(&e.mesh_id, format, &e.options)
                .map(|p| json!({ "file_path": p }).to_string())
                .map_err(|e| e.to_string())
        }
        "get_schema" => {
            let q: Schema = args(a, name)?;
            match full(&q.tool_name, s) {
                Some(v) => Ok(v.to_string()),
                None => s
                    .skills()
                    .text(q.tool_name.trim_start_matches("skill:"))
                    .map(Into::into)
                    .map_err(|e| e.to_string()),
            }
        }
        _ => Err(format!("unknown tool `{name}`")),
    }
}

mod erased {
    pub trait Json {
        fn text(&self) -> String;
    }
    impl<T: serde::Serialize> Json for T {
        fn text(&self) -> String {
            serde_json::to_string(self).unwrap_or_else(|e| e.to_string())
        }
    }
}
