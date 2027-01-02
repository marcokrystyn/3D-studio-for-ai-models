//! `apparel-studio`: everything the application can do, without a window.

use clap::{Args, Parser, Subcommand};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;
use studio::engine::export::Format;
use studio::engine::validate::Limits;
use studio::{ExportOptions, GenerateOptions, Studio, clients, i2d, skills, usage};

#[derive(Parser)]
#[command(
    name = "apparel-studio",
    version,
    about = "Pictures and code to printable 3D models, on this computer"
)]
struct Cli {
    /// Print JSON instead of text
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Make a model from a picture or a preset
    Generate(Generate),
    /// Check whether a file can be printed
    Validate {
        file: PathBuf,
        /// Exit with an error when the model cannot be printed
        #[arg(long)]
        for_print: bool,
        #[arg(long, value_name = "MM")]
        min_wall: Option<f64>,
        /// Printer size, e.g. 220x220x250
        #[arg(long)]
        bed: Option<String>,
    },
    /// Change a model in a file
    Refine {
        file: PathBuf,
        /// e.g. "height 120; flat base 1"
        instruction: String,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        overwrite: bool,
    },
    /// Convert a file to another format
    Export {
        file: PathBuf,
        #[arg(long)]
        format: String,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        overwrite: bool,
        /// GLB with a texture and PBR maps
        #[arg(long)]
        textured: bool,
    },
    /// MCP server on standard input and output
    Mcp {
        /// Run all tools once and print the size of the tool list
        #[arg(long)]
        selftest: bool,
    },
    /// Connect an AI application: claude-code, claude-desktop or chatgpt
    Register { client: Option<String> },
    /// Image-to-3D models
    Models {
        #[command(subcommand)]
        command: Models,
    },
    /// Skill packs
    Skills {
        #[command(subcommand)]
        command: Skills,
    },
    /// What this computer can run
    Info,
}

#[derive(Args)]
struct Generate {
    /// Picture, not needed for presets made from a pattern or code
    picture: Option<PathBuf>,
    /// .stl, .3mf, .glb or .obj
    #[arg(short, long)]
    output: PathBuf,
    #[arg(long, default_value = "default")]
    preset: String,
    /// Height in millimetres
    #[arg(long)]
    height: Option<f64>,
    #[arg(long)]
    triangles: Option<usize>,
    #[arg(long)]
    smooth: Option<usize>,
    /// Samples along each side, 64 to 320
    #[arg(long)]
    resolution: Option<usize>,
    #[arg(long)]
    model: Option<String>,
    #[arg(long)]
    cut: Option<String>,
    #[arg(long)]
    wall: Option<f64>,
    #[arg(long)]
    color: Option<String>,
    /// File with OpenSCAD code
    #[arg(long)]
    script: Option<PathBuf>,
    #[arg(long)]
    textured: bool,
    #[arg(long)]
    overwrite: bool,
}

#[derive(Subcommand)]
enum Models {
    List,
    Download { id: String },
    Remove { id: String },
}

#[derive(Subcommand)]
enum Skills {
    List,
    /// Check a pack by its name or folder
    Validate {
        pack: String,
        /// Also run the Python checks of the pack. Only for packs you trust.
        #[arg(long)]
        run_scripts: bool,
    },
    /// Install a pack from a zip file
    Install {
        file: PathBuf,
    },
}

type Done = Result<ExitCode, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let cli = Cli::parse();
    run(cli).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    })
}

fn format(path: &Path) -> Result<Format, Box<dyn std::error::Error>> {
    let e = path
        .extension()
        .and_then(|e| e.to_str())
        .ok_or("the output needs an extension: .stl, .3mf, .glb or .obj")?;
    Ok(e.to_lowercase().parse()?)
}

fn save(s: &Studio, id: &str, to: &Path, overwrite: bool, textured: bool) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let name = to.file_stem().map(|n| n.to_string_lossy().into_owned());
    let o = ExportOptions {
        path: Some(std::path::absolute(to)?),
        overwrite,
        name,
        textured,
        ..Default::default()
    };
    Ok(s.export(id, format(to)?, &o)?)
}

fn free(path: &Path, overwrite: bool) -> Result<(), String> {
    if path.exists() && !overwrite {
        Err(format!("{} already exists, add --overwrite to replace it", path.display()))
    } else {
        Ok(())
    }
}

fn run(cli: Cli) -> Done {
    let s = Studio::open(studio::default_home())?;
    let json = cli.json;
    match cli.command {
        Command::Generate(g) => generate(&s, g, json),
        Command::Validate {
            file,
            for_print,
            min_wall,
            bed,
        } => {
            let mut limits = Limits::default();
            limits.min_wall_mm = min_wall.unwrap_or(limits.min_wall_mm);
            if let Some(b) = bed {
                let n: Vec<f64> = b
                    .split(['x', 'X'])
                    .map(str::parse)
                    .collect::<Result<_, _>>()
                    .map_err(|_| "the bed looks like 220x220x250")?;
                limits.bed_mm = n.try_into().map_err(|_| "the bed looks like 220x220x250")?;
            }
            let m = studio::engine::import::read(&file)?;
            let r = studio::engine::validate::validate(&m, &limits);
            if json {
                println!("{}", serde_json::to_string_pretty(&r)?);
            } else {
                let [x, y, z] = r.size_mm;
                println!("{} triangles, {x:.1} x {y:.1} x {z:.1} mm", r.triangles);
                issues(&r.issues);
                println!("{}", if r.printable { "Ready to print." } else { "Not ready to print." });
            }
            Ok(if for_print && !r.printable {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            })
        }
        Command::Refine {
            file,
            instruction,
            output,
            overwrite,
        } => {
            format(&output)?;
            free(&output, overwrite)?;
            let r = s.refine(&s.import(&file)?.0, &instruction)?;
            let path = save(&s, &r.mesh_id, &output, overwrite, false)?;
            summary(&r, &path, json)
        }
        Command::Export {
            file,
            format,
            output,
            overwrite,
            textured,
        } => {
            let f: Format = format.parse()?;
            let to = output.unwrap_or_else(|| file.with_extension(f.extension()));
            free(&to, overwrite)?;
            let (id, _) = s.import(&file)?;
            println!("{}", save(&s, &id, &to, overwrite, textured)?.display());
            Ok(ExitCode::SUCCESS)
        }
        Command::Mcp { selftest: true } => {
            println!("{}", serde_json::to_string_pretty(&apparel_mcp::selftest(&s)?)?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Mcp { selftest: false } => {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
            rt.block_on(apparel_mcp::Server::new(Arc::new(s)).serve_stdio())?;
            // A generation the client no longer waits for must not keep the process.
            rt.shutdown_background();
            Ok(ExitCode::SUCCESS)
        }
        Command::Register { client: None } => {
            println!("{}", serde_json::to_string_pretty(&clients::status())?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Register { client: Some(c) } => {
            println!("{}", clients::register(c.parse()?, &std::env::current_exe()?)?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Models { command } => models(&s, command, json),
        Command::Skills { command } => packs(&s, command, json),
        Command::Info => {
            let info = serde_json::json!({
                "home": s.home,
                "hardware": i2d::gpu::info(&s.models.manifest),
                "license": s.license(),
                "openscad": studio::codegen::openscad::find(),
                "tokens": usage::Log(s.home.join("logs/usage.jsonl")).stats(),
            });
            println!("{}", serde_json::to_string_pretty(&info)?);
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn issues(list: &[studio::engine::validate::Issue]) {
    for i in list {
        println!(
            "{}: {}{}",
            i.level,
            i.text,
            i.fix.as_ref().map(|f| format!(" Fix: {f}")).unwrap_or_default()
        );
    }
}

fn summary(r: &studio::Summary, path: &Path, json: bool) -> Done {
    if json {
        let mut v = serde_json::to_value(r)?;
        v["file_path"] = serde_json::to_value(path)?;
        println!("{}", serde_json::to_string_pretty(&v)?);
    } else {
        let [x, y, z] = r.size_mm;
        println!(
            "{}\n{} triangles, {x:.1} x {y:.1} x {z:.1} mm, {}",
            path.display(),
            r.triangles,
            if r.printable { "ready to print" } else { "not ready to print" }
        );
        issues(&r.issues);
        r.notes.iter().for_each(|n| println!("note: {n}"));
    }
    Ok(ExitCode::SUCCESS)
}

fn generate(s: &Studio, g: Generate, json: bool) -> Done {
    // Minutes of work must not end with a wrong file name.
    format(&g.output)?;
    free(&g.output, g.overwrite)?;
    let o = GenerateOptions {
        height_mm: g.height,
        triangles: g.triangles,
        smooth: g.smooth,
        model: g.model,
        resolution: g.resolution,
        cut: g.cut,
        wall_mm: g.wall,
        color: g.color,
        script: g.script.map(std::fs::read_to_string).transpose()?,
    };
    let (start, mut last) = (Instant::now(), Instant::now());
    let mut stage = String::new();
    let mut show = |name: &str| {
        if !stage.is_empty() {
            eprintln!("{stage:>12}  {:.1} s", last.elapsed().as_secs_f64());
        }
        (stage, last) = (name.into(), Instant::now());
    };
    let r = s.generate(g.picture.as_deref(), &g.preset, &o, &mut show)?;
    show("");
    eprintln!("{:>12}  {:.1} s", "total", start.elapsed().as_secs_f64());
    let path = save(s, &r.mesh_id, &g.output, g.overwrite, g.textured)?;
    summary(&r, &path, json)
}

fn models(s: &Studio, c: Models, json: bool) -> Done {
    match c {
        Models::List if json => println!("{}", serde_json::to_string_pretty(&s.models.status())?),
        Models::List => {
            let picked = i2d::gpu::info(&s.models.manifest).selected_model;
            for m in s.models.status() {
                let state = if m.blocked.is_some() {
                    "unavailable"
                } else if m.downloaded {
                    "downloaded"
                } else {
                    "-"
                };
                let star = if picked.as_ref() == Some(&m.id) { "*" } else { " " };
                println!(
                    "{star} {:<16} {:>6} MB  {state:<12} {}",
                    m.id,
                    m.size_mb,
                    m.blocked.unwrap_or(m.license)
                );
            }
            println!("* picked for this computer");
        }
        Models::Download { id } => {
            let mut last = (String::new(), u64::MAX);
            s.models.download(s.models.manifest.find(&id)?, &mut |name, done, total| {
                let now = (name.to_string(), done * 100 / total.max(1));
                if now != last {
                    eprint!("\r{name}  {} %   ", now.1);
                    let _ = std::io::stderr().flush();
                    if now.1 == 100 {
                        eprintln!();
                    }
                    last = now;
                }
            })?;
            println!("{id} is ready");
        }
        Models::Remove { id } => {
            s.models.remove(s.models.manifest.find(&id)?)?;
            println!("{id} was removed");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn packs(s: &Studio, c: Skills, json: bool) -> Done {
    let all = s.skills();
    match c {
        Skills::List if json => println!(
            "{}",
            serde_json::to_string_pretty(&all.packs.values().map(|p| &p.manifest).collect::<Vec<_>>())?
        ),
        Skills::List => {
            for p in all.packs.values() {
                let m = &p.manifest;
                println!(
                    "{:<16} {:<7} {}\n{:25}presets: {}",
                    m.id,
                    m.version,
                    m.description,
                    "",
                    m.presets.keys().cloned().collect::<Vec<_>>().join(", ")
                );
            }
            all.errors.iter().for_each(|e| println!("error: {e}"));
        }
        Skills::Validate { pack, run_scripts } => {
            let dir = Path::new(&pack);
            let p = if dir.is_dir() {
                skills::Pack::open(&std::path::absolute(dir)?)?
            } else {
                all.packs.get(&pack).cloned().ok_or_else(|| all.text(&pack).unwrap_err())?
            };
            if run_scripts {
                let dir = p.dir.as_ref().ok_or("a built-in pack has no scripts to run")?;
                for f in &p.manifest.scripts {
                    let python = if cfg!(windows) { "python" } else { "python3" };
                    let ok = std::process::Command::new(python)
                        .arg(dir.join("scripts").join(f))
                        .arg(dir)
                        .status()?
                        .success();
                    if !ok {
                        return Err(format!("{f} failed").into());
                    }
                }
            }
            println!(
                "{} {} is valid, {} presets",
                p.manifest.id,
                p.manifest.version,
                p.manifest.presets.len()
            );
        }
        Skills::Install { file } => {
            let p = skills::install(&file, &s.home.join("skills"))?;
            println!("{} {} was installed", p.manifest.id, p.manifest.version);
        }
    }
    Ok(ExitCode::SUCCESS)
}
