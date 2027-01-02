//! Small language of changes, e.g. `height 120; smooth 3; flat base 1`.
//! The AI model translates wishes into it, so nothing here has to guess.

use crate::engine::{Mesh, mesh::v3, repair, validate};
use crate::{Error, Result, color};

/// Shown by `get_schema` and in every error about an unknown command.
pub const COMMANDS: &str = "height MM | scale FACTOR | stretch X Y Z | rotate x|y|z DEG | mirror x|y|z | smooth N | simplify TRIANGLES | flat base MM | thicken MM | remesh CELLS | keep largest | stand | color #RRGGBB | repair";

pub fn apply(m: &mut Mesh, text: &str, notes: &mut Vec<String>) -> Result<()> {
    let steps: Vec<&str> = text.split([';', '\n']).map(str::trim).filter(|s| !s.is_empty()).collect();
    if steps.is_empty() || steps.len() > 20 {
        return Err(Error::Input(format!("give 1 to 20 commands separated by `;`: {COMMANDS}")));
    }
    let closed = validate::manifold(m);
    for s in &steps {
        step(m, s)?;
    }
    if m.f.is_empty() {
        return Err(Error::Input("nothing was left of the model".into()));
    }
    // A change must not break a good model.
    if closed && (!validate::manifold(m) || m.volume() <= 0.0 || !repair::self_intersections(m).is_empty()) {
        let r = repair::repair(m);
        notes.push(
            if r.rebuilt {
                "The change broke the surface, it was rebuilt on a grid."
            } else {
                "The change broke the surface, it was repaired."
            }
            .into(),
        );
    }
    m.place(None);
    Ok(())
}

fn step(m: &mut Mesh, s: &str) -> Result<()> {
    let lower = s.to_lowercase();
    let w: Vec<&str> = lower.split_whitespace().collect();
    let bad = |why: &str| Error::Input(format!("`{s}`: {why}. Commands: {COMMANDS}"));
    let number = |t: &str, lo: f64, hi: f64| {
        let n: f64 = t
            .trim_end_matches("mm")
            .trim_end_matches('°')
            .parse()
            .map_err(|_| bad(&format!("`{t}` is not a number")))?;
        if (lo..=hi).contains(&n) {
            Ok(n)
        } else {
            Err(bad(&format!("must be between {lo} and {hi}")))
        }
    };
    let axis = |t: &str| {
        ["x", "y", "z"]
            .iter()
            .position(|a| *a == t)
            .ok_or_else(|| bad("the axis is x, y or z"))
    };
    match w[..] {
        ["height", n] => m.place(Some(number(n, 1.0, 5000.0)?)),
        ["scale", n] => {
            let k = number(n, 0.01, 100.0)?;
            m.map(|p| p * k);
        }
        ["stretch", x, y, z] => {
            let k = [number(x, 0.01, 100.0)?, number(y, 0.01, 100.0)?, number(z, 0.01, 100.0)?];
            m.map(|p| v3(p.0[0] * k[0], p.0[1] * k[1], p.0[2] * k[2]));
        }
        ["rotate", a, n] => {
            let (a, d) = (axis(a)?, number(n, -360.0, 360.0)?);
            // Right angles stay exact.
            let (s, c) = match d.rem_euclid(360.0) {
                0.0 => (0.0, 1.0),
                90.0 => (1.0, 0.0),
                180.0 => (0.0, -1.0),
                270.0 => (-1.0, 0.0),
                d => d.to_radians().sin_cos(),
            };
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            m.map(|mut p| {
                (p.0[u], p.0[v]) = (c * p.0[u] - s * p.0[v], s * p.0[u] + c * p.0[v]);
                p
            });
        }
        ["mirror", a] => {
            let a = axis(a)?;
            m.map(|mut p| {
                p.0[a] = -p.0[a];
                p
            });
            m.flip();
        }
        ["smooth", n] => repair::smooth(m, number(n, 1.0, 50.0)? as usize),
        ["simplify", n] => repair::decimate(m, number(n, 100.0, 5e6)? as usize),
        ["flat", "base", n] => {
            let mm = number(n, 0.05, 100.0)?;
            if mm * 2.0 > m.size().0[2] {
                return Err(bad("that is more than half of the model"));
            }
            repair::flatten_base(m, mm);
        }
        ["thicken", n] => {
            let mm = number(n, 0.1, 50.0)?;
            if validate::manifold(m) {
                // A solid grows outwards on all sides.
                let normal = m.vertex_normals();
                m.v.iter_mut().zip(normal).for_each(|(p, n)| *p += n * mm);
            } else {
                repair::thicken(m, mm);
            }
        }
        ["remesh", n] => *m = repair::remesh(m, number(n, 32.0, 300.0)? as usize),
        ["keep", "largest"] => drop(repair::drop_specks(m, 1.0)),
        ["color" | "colour", c] => m.color = vec![color(c)?; m.v.len()],
        ["stand"] => drop(repair::stand(m)),
        ["repair"] => drop(repair::repair(m)),
        _ => return Err(bad("unknown command")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mesh::cuboid;

    fn run(text: &str) -> Result<Mesh> {
        let mut m = cuboid(10.0, 20.0, 30.0);
        apply(&mut m, text, &mut vec![])?;
        Ok(m)
    }

    #[test]
    fn commands_do_what_they_say() {
        let size = |t: &str| run(t).unwrap().size().0.map(|v| (v * 1000.0).round() / 1000.0);
        assert_eq!(size("height 60mm"), [20.0, 40.0, 60.0]);
        assert_eq!(size("rotate x 90"), [10.0, 30.0, 20.0]);
        assert_eq!(size("Scale 2; stretch 1 1 0.5"), [20.0, 40.0, 30.0]);
        assert_eq!(size("thicken 1").map(|v| v > 10.0), [true; 3]);
        let m = run("mirror x\ncolor #ff0000").unwrap();
        assert!((m.volume() - 6000.0).abs() < 1e-6);
        assert_eq!(m.color, vec![[255, 0, 0]; 8]);
        assert_eq!(m.bounds().0.0[2], 0.0);
    }

    #[test]
    fn mistakes_list_the_commands() {
        for bad in [
            "make it nicer",
            "scale",
            "scale 0",
            "rotate q 9",
            "height nan",
            "",
            "flat base 20",
            "color red",
        ] {
            let e = run(bad).unwrap_err().to_string();
            assert!(bad == "color red" || e.contains("simplify TRIANGLES"), "{bad}: {e}");
        }
    }
}
