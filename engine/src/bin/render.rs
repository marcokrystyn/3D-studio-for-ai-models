//! Vykresleni z prikazove radky pro vyvoj:
//! render <vystup.ppm> <view> <sirka> <vyska> <spp> <barva> [potisk.rgba sirka vyska cm dx dy] [zoom]

use std::io::Write;
use std::time::Instant;
use studio_engine::{fabric::*, garment::Garment, math::V3, render::*};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: f32| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let view = match a[2].as_str() {
        "back" => View::Back,
        "left" => View::Left,
        "right" => View::Right,
        "three-quarter" => View::ThreeQuarter,
        _ => View::Front,
    };
    let (w, h, spp) = (n(3, 600.0) as usize, n(4, 700.0) as usize, n(5, 32.0) as u32);
    let base = color(u32::from_str_radix(&a[6], 16).unwrap());
    let place = if view == View::Back { Place::Back } else { Place::Front };
    let prints: Vec<Print> = a
        .get(7)
        .filter(|f| *f != "-")
        .map(|f| Print::new(&std::fs::read(f).unwrap(), n(8, 1.0) as usize, n(9, 1.0) as usize, place, n(10, 28.0), n(11, 0.0), n(12, 0.0)))
        .into_iter()
        .collect();
    let (m, p) = studio_engine::baked::tshirt();
    let mut scene = Scene::new(Garment::new(&m, &p), view);
    scene.shoot(w, h, n(13, 1.0), Rig { key: 1.0, fill: 1.0, top: 1.0, sky: 1.0 });
    let t = Instant::now();
    let paint = Paint { base, wall: V3::ONE * 0.8, prints: &prints };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let parts = std::sync::Mutex::new(vec![vec![]; h.div_ceil(8)]);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i * 8 >= h {
                    break;
                }
                let r = scene.rows(&paint, i * 8, (i * 8 + 8).min(h), spp, 1);
                parts.lock().unwrap()[i] = r;
            });
        }
    });
    eprintln!("obraz {:.2?}", t.elapsed());
    let t = Instant::now();
    let rgba = develop(&parts.into_inner().unwrap().concat(), w, h, spp, 1.0);
    eprintln!("vyvolani {:.2?}", t.elapsed());
    let mut f = std::io::BufWriter::new(std::fs::File::create(&a[1]).unwrap());
    write!(f, "P6 {w} {h} 255\n").unwrap();
    for p in rgba.chunks(4) {
        f.write_all(&p[..3]).unwrap();
    }
}
