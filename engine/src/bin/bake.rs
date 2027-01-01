//! Spocita padani latky a ulozi ustalene tricko do assets/tshirt.bin:
//! cargo run --release --bin bake

use studio_engine::{baked, cloth::Cloth, pattern, MESH};

fn main() {
    let t = std::time::Instant::now();
    let m = pattern::tshirt(MESH, 1);
    let mut cloth = Cloth::new(&m, 1);
    while cloth.step() {}
    let out = baked::encode(&m, &cloth.p);
    std::fs::write("assets/tshirt.bin", &out).unwrap();
    println!("{} vrcholu, {} kB, protazeni {:.1} %, {:.1?}", m.uv.len(), out.len() / 1024, cloth.stretch() * 100.0, t.elapsed());
}
