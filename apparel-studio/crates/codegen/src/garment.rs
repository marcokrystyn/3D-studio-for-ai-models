//! T-shirts from a sewn pattern, draped over an invisible body.

use crate::{Error, Result};
use apparel_engine::{Mesh, mesh::v3, repair};
use studio_engine::{baked, garment::Garment};

macro_rules! cuts {
    ($($cut:literal),+) => {
        &[$(($cut, include_bytes!(concat!("../../../../engine/web/garments/", $cut, "-ghost-heavy.bin")))),+]
    };
}

const CUTS: &[(&str, &[u8])] = cuts!["regular", "oversized", "slim", "cropped", "vneck"];

pub fn cuts() -> Vec<&'static str> {
    CUTS.iter().map(|c| c.0).collect()
}

/// A closed model `height_mm` tall with walls `wall_mm` thick.
pub fn tshirt(cut: &str, height_mm: f64, wall_mm: f64, color: [u8; 3]) -> Result<Mesh> {
    let data = CUTS
        .iter()
        .find(|c| c.0 == cut)
        .ok_or_else(|| Error::Input(format!("unknown cut `{cut}`, available: {}", cuts().join(", "))))?
        .1;
    if !(0.4..=10.0).contains(&wall_mm) || !(20.0..=2000.0).contains(&height_mm) {
        return Err(Error::Input("wall_mm must be 0.4 to 10 and height_mm 20 to 2000".into()));
    }
    let (pattern, points, pose) = baked::decode(data);
    let g = Garment::new(&pattern, &points, pose);
    // Centimetres with +Y up and the front towards +Z become a plate with +Z up.
    let v = g.p.iter().map(|p| v3(p.x as f64, -p.z as f64, p.y as f64)).collect();
    let mut m = Mesh {
        v,
        f: g.tris,
        color: vec![],
    };
    // The mockup engine gives the edges a rim. Without it the cloth is one clean
    // surface whose thickness is added here.
    m.f.truncate(pattern.tris.len() * 4);
    m.compact();
    m.place(Some(height_mm));
    // Folds and sleeves that touch join into one solid.
    let side = m.size().0.into_iter().fold(0.0, f64::max);
    let cells = (side / (wall_mm / 2.6)).clamp(140.0, 320.0) as usize;
    let mut m = repair::shell(&m, cells, wall_mm);
    repair::drop_specks(&mut m, 0.01);
    repair::smooth(&mut m, 3);
    m.place(Some(height_mm));
    m.color = vec![color; m.v.len()];
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apparel_engine::validate::{Limits, manifold, wall_thickness};

    #[test]
    fn every_cut_is_a_printable_solid() {
        for cut in cuts() {
            let m = tshirt(cut, 120.0, 1.6, [30, 60, 90]).unwrap();
            assert!(manifold(&m) && m.volume() > 0.0, "{cut}");
            assert!((m.size().0[2] - 120.0).abs() < 1e-6);
            let (_, thin) = wall_thickness(&m, 1.0);
            assert!(thin < 0.02, "{cut}: {thin}");
            // Hollow: far less material than a solid block of cloth would have.
            let s = m.size().0;
            assert!(m.volume() < s[0] * s[1] * s[2] * 0.25, "{cut}");
            assert_eq!(m.components().1, 1, "{cut}");
        }
        let _ = Limits::default();
    }

    #[test]
    fn bad_input_is_explained() {
        assert!(tshirt("kimono", 100.0, 1.6, [0; 3]).unwrap_err().to_string().contains("oversized"));
        assert!(tshirt("regular", 100.0, 0.0, [0; 3]).is_err());
    }
}
