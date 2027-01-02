//! Runs OpenSCAD on code written by the AI model.
//!
//! The language cannot start programs or write files. It can read files through
//! `include`, `use`, `import` and `surface`, so those are refused.

use crate::{Error, Result};
use apparel_engine::{Mesh, import};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(180);

pub fn find() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("APPAREL_STUDIO_OPENSCAD") {
        return Some(p.into()).filter(|p: &PathBuf| p.is_file());
    }
    let name = if cfg!(windows) { "openscad.com" } else { "openscad" };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let usual = [r"C:\Program Files\OpenSCAD", "/Applications/OpenSCAD.app/Contents/MacOS"];
    std::env::split_paths(&path)
        .chain(usual.iter().map(PathBuf::from))
        .flat_map(|d| [d.join(name), d.join("OpenSCAD")])
        .find(|p| p.is_file())
}

/// Strips comments and strings, then looks for words that read files.
pub fn check(code: &str) -> Result<()> {
    let mut clean = String::new();
    let mut c = code.chars().peekable();
    while let Some(ch) = c.next() {
        match (ch, c.peek()) {
            ('"', _) => {
                while let Some(s) = c.next() {
                    match s {
                        '\\' => drop(c.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            ('/', Some('/')) => {
                c.by_ref().find(|&c| c == '\n');
                clean.push('\n');
            }
            ('/', Some('*')) => {
                c.next();
                let mut last = ' ';
                for s in c.by_ref() {
                    if last == '*' && s == '/' {
                        break;
                    }
                    last = s;
                }
                clean.push(' ');
            }
            _ => clean.push(ch),
        }
    }
    let words = clean.split(|c: char| !c.is_alphanumeric() && c != '_');
    for w in words {
        if ["include", "use", "import", "surface", "import_stl", "import_dxf", "import_off"].contains(&w) {
            return Err(Error::Input(format!(
                "`{w}` reads files and is not allowed, write the whole model in one script"
            )));
        }
    }
    Ok(())
}

/// `dir` receives the script and the raw STL.
pub fn run(code: &str, dir: &Path) -> Result<Mesh> {
    check(code)?;
    let exe = find().ok_or(Error::NoOpenScad)?;
    std::fs::create_dir_all(dir)?;
    let (source, out, log) = (dir.join("model.scad"), dir.join("model.stl"), dir.join("openscad.log"));
    std::fs::write(&source, code)?;
    let _ = std::fs::remove_file(&out);
    let mut c = Command::new(exe);
    c.arg("-o")
        .arg(&out)
        .arg(&source)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log)?);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let mut child = c.spawn()?;
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() > LIMIT {
            child.kill()?;
            child.wait()?;
            return Err(Error::OpenScad(format!(
                "the model took more than {} s, lower $fn or simplify it",
                LIMIT.as_secs()
            )));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !status.success() || !out.is_file() {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let useful: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("ERROR") || l.contains("WARNING") || l.contains("empty"))
            .take(5)
            .collect();
        return Err(Error::OpenScad(if useful.is_empty() {
            "no model came out".into()
        } else {
            useful.join(" ")
        }));
    }
    Ok(import::read(&out)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_that_reads_files_is_refused() {
        for bad in [
            "import(\"/etc/passwd\");",
            "include <a.scad>",
            "use<b.scad>",
            "/* x */ surface(file=\"a\");",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
        for good in [
            "cube(10); // import later",
            "text(\"use me\");",
            "/* include */ sphere(3);",
            "module reuse() {}",
        ] {
            assert!(check(good).is_ok(), "{good}");
        }
    }

    #[test]
    fn makes_an_exact_part() {
        // Runs for real only where OpenSCAD is installed, as in CI on Linux.
        if find().is_none() {
            println!("skipped: OpenSCAD is not installed");
            return;
        }
        let dir = std::env::temp_dir().join(format!("apparel-scad-{}", std::process::id()));
        let m = run(
            "difference() { cube([20, 30, 10]); translate([5, 5, -1]) cube([10, 10, 12]); }",
            &dir,
        )
        .unwrap();
        assert!((m.volume().abs() - 5000.0).abs() < 1.0, "{}", m.volume());
        assert!(run("cube(", &dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
