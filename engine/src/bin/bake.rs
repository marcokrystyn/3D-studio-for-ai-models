//! Spocita padani latky pro vsechny strihy a polohy a ulozi je do web/garments:
//! cargo run --release --bin bake [cast jmena]

use std::sync::atomic::{AtomicUsize, Ordering};
use studio_engine::{baked, cloth::{Cloth, Pose}, pattern, MESH};

fn main() {
    let only = std::env::args().nth(1).unwrap_or_default();
    let list: Vec<_> = baked::variants().into_iter().filter(|v| baked::name(v.0, v.1, v.2).contains(&only)).collect();
    std::fs::create_dir_all("web/garments").unwrap();
    let next = AtomicUsize::new(0);
    // Jen polovina vlaken, aby pocitac zustal pouzitelny.
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(&(cut, pose, heavy)) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let t = std::time::Instant::now();
                    let m = pattern::tshirt(cut, MESH, 1);
                    let bend = match pose {
                        Pose::Ghost if heavy => 1.8e-4,
                        Pose::Ghost => 1.4e-3,
                        _ => 5e-4,
                    };
                    // Nahoda rozhoduje o zahybech, u uzkeho strihu se s 3 ohybal roh lemu.
                    let seed = if cut == pattern::Cut::Slim { 8 } else { 1 + cut as u64 };
                    let mut cloth = Cloth::new(&m, seed, pose, bend);
                    while cloth.step() {}
                    let out = baked::encode(&m, &cloth.p, pose);
                    let name = baked::name(cut, pose, heavy);
                    std::fs::write(format!("web/garments/{name}"), &out).unwrap();
                    println!("{name}: {} kB, rychlost {:.2}, {:.0?}", out.len() / 1024, cloth.speed(), t.elapsed());
                }
            });
        }
    });
}
