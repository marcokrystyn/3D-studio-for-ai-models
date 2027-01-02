//! Is the mesh ready for a 3D printer?

use crate::bvh::Bvh;
use crate::mesh::{HalfEdge, Mesh};
use crate::repair::{centre, self_intersections};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    pub min_wall_mm: f64,
    /// Steepest overhang, measured from the vertical, that prints without support.
    pub overhang_deg: f64,
    /// Printer volume.
    pub bed_mm: [f64; 3],
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            min_wall_mm: 1.2,
            overhang_deg: 45.0,
            bed_mm: [220.0, 220.0, 250.0],
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Issue {
    /// `error` stops the print, `warning` needs a decision.
    pub level: &'static str,
    pub text: String,
    /// Instruction for `refine_3d` that helps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ValidationReport {
    pub printable: bool,
    pub size_mm: [f64; 3],
    pub triangles: usize,
    pub parts: usize,
    pub volume_cm3: f64,
    pub open_edges: usize,
    pub non_manifold_edges: usize,
    pub self_intersections: usize,
    /// Thickness that 99 % of the surface exceeds.
    pub wall_mm: f64,
    pub overhang_percent: f64,
    pub issues: Vec<Issue>,
}

fn round(v: f64, k: f64) -> f64 {
    (v * k).round() / k
}

/// Closed and consistently oriented.
pub fn manifold(m: &Mesh) -> bool {
    !m.f.is_empty() && HalfEdge::new(m).closed()
}

/// (thickness that 99 % of the area exceeds, share of the area under `min`).
pub fn wall_thickness(m: &Mesh, min: f64) -> (f64, f64) {
    let tree = Bvh::new(m);
    let step = m.f.len().div_ceil(20_000).max(1);
    let mut walls: Vec<(f64, f64)> = (0..m.f.len())
        .step_by(step)
        .filter_map(|f| {
            let c = m.cross(f);
            let n = c.unit();
            let mut t = f64::MAX;
            tree.hits(centre(m.tri(f)), -n, |d, g| {
                // Only the far side of the wall counts.
                if g as usize != f && d < t && m.cross(g as usize).dot(n) < 0.0 {
                    t = d;
                }
            });
            (c.len() > 0.0 && t < f64::MAX).then_some((t, c.len()))
        })
        .collect();
    walls.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = walls.iter().map(|w| w.1).sum();
    let mut sum = 0.0;
    let first = walls.iter().find(|w| {
        sum += w.1;
        sum >= total * 0.01
    });
    let thin: f64 = walls.iter().filter(|w| w.0 < min).map(|w| w.1).sum();
    (first.map_or(0.0, |w| w.0), if total > 0.0 { thin / total } else { 1.0 })
}

/// Share of the surface that hangs more than `deg` from the vertical. The side
/// that lies on the bed does not count.
pub fn overhang(m: &Mesh, deg: f64) -> f64 {
    let limit = -deg.to_radians().sin() - 1e-9;
    let bed = m.bounds().0.0[2] + 0.3;
    let (mut hang, mut total) = (0.0, 0.0);
    for f in 0..m.f.len() {
        let c = m.cross(f);
        total += c.len();
        if c.unit().0[2] < limit && centre(m.tri(f)).0[2] > bed {
            hang += c.len();
        }
    }
    if total > 0.0 { hang / total } else { 0.0 }
}

pub fn validate(m: &Mesh, l: &Limits) -> ValidationReport {
    let mut issues = vec![];
    let mut add = |level, text: String, fix: Option<String>| issues.push(Issue { level, text, fix });
    let he = HalfEdge::new(m);
    let closed = !m.f.is_empty() && he.closed();
    let size = m.size().0;
    let crossing = self_intersections(m).len();
    if m.f.is_empty() {
        add("error", "The mesh is empty.".into(), None);
    } else if !closed {
        add(
            "error",
            format!(
                "The surface is not closed: {} open and {} non-manifold edges.",
                he.boundary.len(),
                he.crowded.len()
            ),
            Some("repair".into()),
        );
    }
    if he.flipped > 0 || (closed && m.volume() <= 0.0) {
        add("error", "Some faces are turned inside out.".into(), Some("repair".into()));
    }
    if crossing > 0 {
        add("error", format!("{crossing} faces pass through each other."), Some("repair".into()));
    }
    let (wall, thin) = if closed { wall_thickness(m, l.min_wall_mm) } else { (0.0, 0.0) };
    if thin > 0.01 {
        let text = format!("{:.1} % of the walls are thinner than {} mm.", thin * 100.0, l.min_wall_mm);
        add(
            if thin > 0.15 { "error" } else { "warning" },
            text,
            Some(format!("scale {:.2}", (l.min_wall_mm / wall.max(0.05)).clamp(1.05, 10.0))),
        );
    }
    // Any orientation on the bed is fine.
    let (mut a, mut b) = (size, l.bed_mm);
    a[..2].sort_by(f64::total_cmp);
    b[..2].sort_by(f64::total_cmp);
    if (0..3).any(|i| a[i] > b[i]) {
        let k = (0..3).map(|i| b[i] / a[i].max(1e-9)).fold(1.0, f64::min);
        add(
            "error",
            format!(
                "The model does not fit the printer ({:.0} x {:.0} x {:.0} mm).",
                l.bed_mm[0], l.bed_mm[1], l.bed_mm[2]
            ),
            Some(format!("scale {:.3}", (k * 1000.0).floor() / 1000.0)),
        );
    }
    let hang = overhang(m, l.overhang_deg);
    if hang > 0.02 {
        add(
            "warning",
            format!(
                "{:.0} % of the surface needs support (over {}° from the vertical).",
                hang * 100.0,
                l.overhang_deg
            ),
            None,
        );
    }
    let parts = m.components().1;
    if parts > 1 {
        add(
            "warning",
            format!("The model has {parts} separate parts."),
            Some("keep largest".into()),
        );
    }
    ValidationReport {
        printable: !issues.iter().any(|i| i.level == "error"),
        size_mm: size.map(|v| round(v, 10.0)),
        triangles: m.f.len(),
        parts,
        volume_cm3: round(m.volume() / 1000.0, 100.0),
        open_edges: he.boundary.len(),
        non_manifold_edges: he.crowded.len(),
        self_intersections: crossing,
        wall_mm: round(wall, 100.0),
        overhang_percent: round(hang * 100.0, 10.0),
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{cuboid, sphere, v3};

    #[test]
    fn accepts_a_plain_box() {
        let r = validate(&cuboid(20.0, 30.0, 40.0), &Limits::default());
        assert!(r.printable && r.issues.is_empty(), "{r:?}");
        assert_eq!((r.size_mm, r.volume_cm3, r.wall_mm), ([20.0, 30.0, 40.0], 24.0, 20.0));
    }

    #[test]
    fn finds_thin_walls_holes_and_models_too_large() {
        let l = Limits::default();
        let thin = validate(&cuboid(50.0, 50.0, 0.5), &l);
        assert!(!thin.printable && (thin.wall_mm - 0.5).abs() < 1e-6, "{thin:?}");
        let mut open = cuboid(20.0, 20.0, 20.0);
        open.f.pop();
        let r = validate(&open, &l);
        assert!(!r.printable && r.open_edges == 3 && r.issues[0].fix.as_deref() == Some("repair"));
        let big = validate(&cuboid(300.0, 20.0, 20.0), &l);
        assert_eq!(big.issues[0].fix.as_deref(), Some("scale 0.733"));
    }

    #[test]
    fn measures_overhang() {
        // A T shape: the underside of the bar needs support, the foot does not.
        let mut m = cuboid(10.0, 10.0, 20.0);
        let mut bar = cuboid(40.0, 10.0, 5.0);
        bar.map(|p| p + v3(-15.0, 0.0, 20.5));
        m.append(&bar);
        assert!(overhang(&m, 45.0) > 0.1);
        assert_eq!(overhang(&cuboid(5.0, 5.0, 5.0), 45.0), 0.0);
        let s = overhang(&sphere(10.0, 30), 45.0);
        assert!((s - 0.146).abs() < 0.02, "{s}");
    }
}
