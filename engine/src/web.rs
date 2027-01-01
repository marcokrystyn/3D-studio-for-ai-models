//! Rozhrani pro JavaScript. Kazdy worker ma vlastni pamet, proto staci jeden stav.

use crate::baked;
use crate::cloth::Pose;
use crate::fabric::{color, look, Fabric, Ground, Paint, Place, Print, FABRICS, GROUNDS, INKS, SLEEVE_CENTER};
use crate::garment::Garment;
use crate::math::*;
use crate::pattern::{zone, Cut, Mesh2, Side, CUTS};
use crate::render::*;
use std::cell::RefCell;

/// Vyrez strihu v texture 3D modelu: pul sirky, horni okraj a vyska v cm.
const SHEET: (f32, f32, f32) = (49.0, 3.0, 79.0);

#[derive(Default)]
struct Studio {
    shape: Option<(Mesh2, Vec<V3>, Pose)>,
    /// Pripravene tricko pro dany uhel; pri zmene barvy nebo svetla se nepocita znovu.
    scene: Option<(View, Scene)>,
    prints: Vec<Print>,
    base: V3,
    wall: V3,
    fabric: usize,
    ground: usize,
    floats: Vec<f32>,
    bytes: Vec<u8>,
    words: Vec<u32>,
}

thread_local!(static STUDIO: RefCell<Studio> = RefCell::default());

impl Studio {
    fn cut(&self) -> Cut {
        self.shape.as_ref().map_or(Cut::Regular, |s| s.0.cut)
    }
    fn paint(&self) -> Paint<'_> {
        let (fabric, ground): (Fabric, Ground) = (FABRICS[self.fabric], GROUNDS[self.ground]);
        Paint { base: self.base, wall: self.wall, fabric, ground, prints: &self.prints }
    }
}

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

/// Ustalene tricko ze slozky garments.
///
/// # Safety
/// `ptr` musi ukazovat na `len` bajtu souboru.
#[no_mangle]
pub unsafe extern "C" fn set_garment(ptr: *const u8, len: usize) {
    let shape = baked::decode(std::slice::from_raw_parts(ptr, len));
    with(|s| {
        s.shape = Some(shape);
        s.scene = None;
    });
}

/// `focus` je misto potisku, na ktere se kamera zameri (4 = zadne), `fx` a `fy`
/// posun od jeho stredu v cm.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn set_scene(
    view: u32, w: usize, h: usize, zoom: f32, focus: u32, fx: f32, fy: f32,
    key: f32, fill: f32, top: f32, sky: f32, rim: f32, left: f32, up: f32, size: f32,
) {
    let view = [View::Front, View::Back, View::Left, View::Right, View::ThreeQuarter][view.min(4) as usize];
    with(|s| {
        if s.scene.as_ref().is_none_or(|(v, _)| *v != view) {
            let (m, p, pose) = s.shape.as_ref().expect("nejdriv set_garment");
            s.scene = Some((view, Scene::new(Garment::new(m, p, *pose), view)));
        }
        if let Some((_, scene)) = &mut s.scene {
            let c = scene.cut().spec();
            let along = SLEEVE_CENTER + fy;
            let sleeve = (c.shoulder.0 + c.sleeve_dir.0 * along, c.shoulder.1 + c.sleeve_dir.1 * along - 0.5);
            let at = match focus {
                0 => Some(scene.find(Side::Front, fx, -c.front_center - fy)),
                1 => Some(scene.find(Side::Back, -fx, -c.back_center - fy)),
                2 => Some(scene.find(Side::Front, sleeve.0, sleeve.1)),
                3 => Some(scene.find(Side::Front, -sleeve.0, sleeve.1)),
                _ => None,
            };
            scene.shoot(w, h, zoom, at, Rig { key, fill, top, sky, rim, left, up, size });
        }
    });
}

/// Rozmery strihu v cm pro kontrolu potisku: viz `SIZES` v catalog.js.
#[no_mangle]
pub extern "C" fn cut_size(cut: usize, what: u32) -> f32 {
    let c = CUTS[cut % CUTS.len()].spec();
    match what {
        0 => c.neck_front + c.rib,
        1 => c.neck_back + c.rib,
        2 => -c.hem_y,
        3 => c.underarm.0 * 2.0,
        4 => c.sleeve_len,
        5 => c.front_center,
        6 => c.back_center,
        7 => c.cuff,
        8 => c.shoulder.0 * 2.0,
        _ => SLEEVE_CENTER,
    }
}

#[no_mangle]
pub extern "C" fn set_colors(garment: u32, wall: u32, fabric: usize, ground: usize) {
    with(|s| {
        s.base = color(garment);
        s.wall = color(wall);
        s.fabric = fabric % FABRICS.len();
        s.ground = ground % GROUNDS.len();
        s.prints.clear();
    });
}

/// # Safety
/// `ptr` musi ukazovat na `w * h * 4` bajtu RGBA.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn add_print(ptr: *const u8, w: usize, h: usize, place: u32, ink: usize, cm: f32, dx: f32, dy: f32) {
    let place = [Place::Front, Place::Back, Place::LeftSleeve, Place::RightSleeve, Place::AllOver][place.min(4) as usize];
    let p = Print::new(std::slice::from_raw_parts(ptr, w * h * 4), w, h, place, INKS[ink % INKS.len()], cm, dx, dy);
    with(|s| s.prints.push(p));
}

/// Velikost pixelu na tricku v cm.
#[no_mangle]
pub extern "C" fn pixel_size() -> f32 {
    with(|s| s.scene.as_ref().map_or(0.0, |(_, c)| c.pixel_size()))
}

/// Radky obrazu, `CHANNELS` cisel f32 na pixel. Plati do dalsiho volani.
#[no_mangle]
pub extern "C" fn render_rows(y0: usize, y1: usize, spp: u32, seed: u32) -> *const f32 {
    with(|s| {
        let rows = s.scene.as_ref().expect("nejdriv set_scene").1.rows(&s.paint(), y0, y1, spp, seed as u64);
        s.floats = rows;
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
        let (cut, paint) = (s.cut(), s.paint());
        let (half, top, tall) = SHEET;
        let mut out = Vec::with_capacity(size * size * 4);
        for j in 0..size {
            for i in 0..size {
                let (u, v) = ((i as f32 + 0.5) / size as f32, (j as f32 + 0.5) / size as f32);
                let side = if u < 0.5 { Side::Front } else { Side::Back };
                let (x, y) = ((u * 2.0).fract() * half * 2.0 - half, top - v * tall);
                let c = look(&paint, cut, side, x, y, &zone(cut, side, x, y), true).albedo;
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
    let (half, top, tall) = SHEET;
    let g = with(|s| {
        let (m, p, pose) = s.shape.as_ref().expect("nejdriv set_garment");
        Garment::new(m, p, *pose)
    });
    let mut ids = std::collections::HashMap::new();
    let (mut data, mut index) = (vec![], vec![]);
    for (t, &side) in g.tris.iter().zip(&g.side) {
        for &v in t {
            let i = v as usize;
            index.push(*ids.entry((v, side as u8)).or_insert_with(|| {
                let (q, n, uv) = (g.p[i] * 0.01, g.n[i], g.uv[i]);
                let u = ((uv[0] + half) / (half * 2.0) + side as u8 as f32) * 0.5;
                data.extend([q.x, q.y, q.z, n.x, n.y, n.z, u, (top - uv[1]) / tall]);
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
