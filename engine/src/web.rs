//! Rozhrani pro JavaScript. Kazdy worker ma vlastni pamet, proto staci jeden stav.

use crate::baked;
use crate::fabric::{color, look, Place, Print};
use crate::garment::Garment;
use crate::math::*;
use crate::pattern::{zone, Side};
use crate::render::*;
use std::cell::RefCell;

#[derive(Default)]
struct Studio {
    /// Pripravene tricko pro dany uhel; pri zmene barvy nebo svetla se nepocita znovu.
    scene: Option<(View, Scene)>,
    prints: Vec<Print>,
    base: V3,
    wall: V3,
    floats: Vec<f32>,
    bytes: Vec<u8>,
    words: Vec<u32>,
}

thread_local!(static STUDIO: RefCell<Studio> = RefCell::default());

fn with<T>(f: impl FnOnce(&mut Studio) -> T) -> T {
    STUDIO.with(|s| f(&mut s.borrow_mut()))
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    // Zarovnani na 4 bajty, aby se pamet dala cist i jako f32.
    Box::into_raw(vec![0u32; len.div_ceil(4)].into_boxed_slice()) as *mut u8
}

/// # Safety
/// `ptr` a `len` musi byt z `alloc`.
#[no_mangle]
pub unsafe extern "C" fn release(ptr: *mut u8, len: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr as *mut u32, len.div_ceil(4))));
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn set_scene(view: u32, w: usize, h: usize, zoom: f32, key: f32, fill: f32, top: f32, sky: f32) {
    let view = [View::Front, View::Back, View::Left, View::Right, View::ThreeQuarter][view.min(4) as usize];
    with(|s| {
        if s.scene.as_ref().is_none_or(|(v, _)| *v != view) {
            let (m, p) = baked::tshirt();
            s.scene = Some((view, Scene::new(Garment::new(&m, &p), view)));
        }
        if let Some((_, scene)) = &mut s.scene {
            scene.shoot(w, h, zoom, Rig { key, fill, top, sky });
        }
    });
}

#[no_mangle]
pub extern "C" fn set_colors(garment: u32, wall: u32) {
    with(|s| {
        s.base = color(garment);
        s.wall = color(wall);
        s.prints.clear();
    });
}

/// # Safety
/// `ptr` musi ukazovat na `w * h * 4` bajtu RGBA.
#[no_mangle]
pub unsafe extern "C" fn add_print(ptr: *const u8, w: usize, h: usize, place: u32, cm: f32, dx: f32, dy: f32) {
    let place = [Place::Front, Place::Back, Place::LeftSleeve, Place::RightSleeve][place.min(3) as usize];
    let p = Print::new(std::slice::from_raw_parts(ptr, w * h * 4), w, h, place, cm, dx, dy);
    with(|s| s.prints.push(p));
}

/// Radky obrazu, `CHANNELS` cisel f32 na pixel. Plati do dalsiho volani.
#[no_mangle]
pub extern "C" fn render_rows(y0: usize, y1: usize, spp: u32, seed: u32) -> *const f32 {
    with(|s| {
        let paint = Paint { base: s.base, wall: s.wall, prints: &s.prints };
        s.floats = s.scene.as_ref().expect("nejdriv set_scene").1.rows(&paint, y0, y1, spp, seed as u64);
        s.floats.as_ptr()
    })
}

/// # Safety
/// `ptr` musi ukazovat na `w * h * CHANNELS` cisel f32.
#[no_mangle]
pub unsafe extern "C" fn develop_rows(ptr: *const f32, w: usize, h: usize, spp: u32, exposure: f32) -> *const u8 {
    let px = std::slice::from_raw_parts(ptr, w * h * CHANNELS);
    with(|s| {
        s.bytes = develop(px, w, h, spp, exposure);
        s.bytes.as_ptr()
    })
}

/// Textura pro 3D model: vlevo predni dil, vpravo zadni. Ctverec `size` pixelu.
#[no_mangle]
pub extern "C" fn model_texture(size: usize) -> *const u8 {
    with(|s| {
        let mut out = Vec::with_capacity(size * size * 4);
        for j in 0..size {
            for i in 0..size {
                let (u, v) = ((i as f32 + 0.5) / size as f32, (j as f32 + 0.5) / size as f32);
                let side = if u < 0.5 { Side::Front } else { Side::Back };
                let (x, y) = ((u * 2.0).fract() * 90.0 - 45.0, 3.0 - v * 76.0);
                let c = look(s.base, &s.prints, side, x, y, &zone(side, x, y), true).albedo;
                for v in [c.x, c.y, c.z] {
                    let g = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
                    out.push((g * 255.0 + 0.5).clamp(0.0, 255.0) as u8);
                }
                out.push(255);
            }
        }
        s.bytes = out;
        s.bytes.as_ptr()
    })
}

/// Sit pro 3D model. Vrati pocet vrcholu; `model_data` pak dava pozici (3),
/// normalu (3) a texturu (2) na vrchol, `model_index` trojuhelniky.
#[no_mangle]
pub extern "C" fn model_mesh() -> usize {
    let (m, p) = baked::tshirt();
    let g = Garment::new(&m, &p);
    let mut ids = std::collections::HashMap::new();
    let (mut data, mut index) = (vec![], vec![]);
    for (t, &side) in g.tris.iter().zip(&g.side) {
        for &v in t {
            let i = v as usize;
            index.push(*ids.entry((v, side as u8)).or_insert_with(|| {
                let (q, n, uv) = (g.p[i] * 0.01, g.n[i], g.uv[i]);
                let u = ((uv[0] + 45.0) / 90.0 + side as u8 as f32) * 0.5;
                data.extend([q.x, q.y, q.z, n.x, n.y, n.z, u, (3.0 - uv[1]) / 76.0]);
                data.len() as u32 / 8 - 1
            }));
        }
    }
    with(|s| {
        s.floats = data;
        s.words = index;
        s.floats.len() / 8
    })
}

#[no_mangle]
pub extern "C" fn model_data() -> *const f32 {
    with(|s| s.floats.as_ptr())
}

#[no_mangle]
pub extern "C" fn model_index() -> *const u32 {
    with(|s| s.words.as_ptr())
}

#[no_mangle]
pub extern "C" fn model_index_len() -> usize {
    with(|s| s.words.len())
}
