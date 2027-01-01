//! Vykresleni z prikazove radky pro vyvoj:
//! render <vystup.ppm> klic=hodnota ...
//! file view w h spp color wall fabric ground print pw ph cm dx dy ink zoom exposure key fill top sky rim left up size

use std::collections::HashMap;
use std::io::Write;
use studio_engine::{baked, fabric::*, garment::Garment, pattern::Side, render::*};

fn main() {
    let out = std::env::args().nth(1).expect("chybi vystup");
    let a: HashMap<String, String> = std::env::args().skip(2).filter_map(|s| s.split_once('=').map(|(k, v)| (k.into(), v.into()))).collect();
    let text = |k: &str, d: &str| a.get(k).cloned().unwrap_or(d.into());
    let n = |k: &str, d: f32| a.get(k).map_or(d, |v| v.parse().expect(k));
    let hex = |k: &str, d: &str| color(u32::from_str_radix(&text(k, d), 16).unwrap());
    let view = match text("view", "front").as_str() {
        "back" => View::Back,
        "left" => View::Left,
        "right" => View::Right,
        "three-quarter" => View::ThreeQuarter,
        _ => View::Front,
    };
    let (w, h, spp) = (n("w", 600.0) as usize, n("h", 700.0) as usize, n("spp", 10.0) as u32);
    let place = if view == View::Back { Place::Back } else { Place::Front };
    let ink = INKS[n("ink", 0.0) as usize];
    let prints: Vec<Print> = a
        .get("print")
        .map(|f| Print::new(&std::fs::read(f).unwrap(), n("pw", 1.0) as usize, n("ph", 1.0) as usize, place, ink, n("cm", 28.0), n("dx", 0.0), n("dy", 0.0)))
        .into_iter()
        .collect();
    let (m, p, pose) = baked::decode(&std::fs::read(format!("web/garments/{}.bin", text("file", "regular-ghost-light"))).unwrap());
    let c = m.cut.spec();
    let mut scene = Scene::new(Garment::new(&m, &p, pose), view);
    let zoom = n("zoom", 1.0);
    let focus = (zoom > 2.0).then(|| match view {
        View::Back => scene.find(Side::Back, 0.0, -c.back_center),
        _ => scene.find(Side::Front, n("dx", 0.0) - n("cm", 28.0) * 0.3, -c.front_center - n("dy", 0.0)),
    });
    let d = Rig::default();
    scene.shoot(w, h, zoom, focus, Rig {
        key: n("key", d.key), fill: n("fill", d.fill), top: n("top", d.top), sky: n("sky", d.sky),
        rim: n("rim", d.rim), left: n("left", d.left), up: n("up", d.up), size: n("size", d.size),
    });
    let paint = Paint {
        base: hex("color", "f2f0ea"), wall: hex("wall", "e6e6e6"), prints: &prints,
        fabric: FABRICS[n("fabric", 0.0) as usize], ground: GROUNDS[n("ground", 0.0) as usize],
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() * 3 / 4).max(1));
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
    let px = parts.into_inner().unwrap().concat();
    let exposure = n("exposure", 0.0);
    let rgba = develop(&px, w, h, spp, if exposure > 0.0 { exposure } else { expose(&px) });
    let mut f = std::io::BufWriter::new(std::fs::File::create(&out).unwrap());
    write!(f, "P6 {w} {h} 255\n").unwrap();
    for p in rgba.chunks(4) {
        f.write_all(&p[..3]).unwrap();
    }
}
