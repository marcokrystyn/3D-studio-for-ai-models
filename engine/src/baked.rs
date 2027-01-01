//! Hotove tricko pribalene v binarce, aby prohlizec nemusel simulovat latku.

use crate::math::{v3, V3};
use crate::pattern::{Mesh2, Side};

static TSHIRT: &[u8] = include_bytes!("../assets/tshirt.bin");
/// Delka 1 cm v ulozenych celych cislech; presnost je 0,05 mm.
const UNIT: f32 = 200.0;

pub fn encode(m: &Mesh2, p: &[V3]) -> Vec<u8> {
    let mut out = vec![];
    out.extend((m.uv.len() as u32).to_le_bytes());
    out.extend((m.tris.len() as u32).to_le_bytes());
    for (uv, p) in m.uv.iter().zip(p) {
        for v in [uv[0], uv[1], p.x, p.y, p.z] {
            out.extend(((v * UNIT).round() as i16).to_le_bytes());
        }
    }
    for t in &m.tris {
        t.iter().for_each(|v| out.extend((*v as u16).to_le_bytes()));
    }
    out.extend(m.side.iter().map(|s| *s as u8));
    out
}

pub fn decode(b: &[u8]) -> (Mesh2, Vec<V3>) {
    let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
    let (nv, nt) = (n(0), n(4));
    let short = |i: usize| [b[i], b[i + 1]];
    let (tris_at, side_at) = (8 + nv * 10, 8 + nv * 10 + nt * 6);
    let mut uv = vec![];
    let mut p = vec![];
    for i in 0..nv {
        let f = |k: usize| i16::from_le_bytes(short(8 + i * 10 + k * 2)) as f32 / UNIT;
        uv.push([f(0), f(1)]);
        p.push(v3(f(2), f(3), f(4)));
    }
    let tris = (0..nt)
        .map(|i| std::array::from_fn(|k| u16::from_le_bytes(short(tris_at + i * 6 + k * 2)) as u32))
        .collect();
    let side = b[side_at..side_at + nt].iter().map(|s| if *s == 0 { Side::Front } else { Side::Back }).collect();
    (Mesh2 { uv, tris, side, seam: vec![], vside: vec![] }, p)
}

pub fn tshirt() -> (Mesh2, Vec<V3>) {
    decode(TSHIRT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_the_round_trip() {
        let m = crate::pattern::tshirt(3.0, 1);
        let p: Vec<V3> = m.uv.iter().map(|u| v3(u[0], u[1], 1.234)).collect();
        let (n, q) = decode(&encode(&m, &p));
        assert_eq!(m.tris, n.tris);
        assert!(m.side == n.side);
        assert!(p.iter().zip(&q).all(|(a, b)| (*a - *b).len() < 0.01));
    }

    #[test]
    fn packed_tshirt_is_valid() {
        let (m, p) = tshirt();
        assert!(p.len() > 5000 && m.tris.iter().flatten().all(|v| (*v as usize) < p.len()));
    }
}
