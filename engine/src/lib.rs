//! Mockup engine 3D studia. Zadne zavislosti, stejny kod bezi v prohlizeci i mimo nej.

pub mod baked;
pub mod bvh;
pub mod cloth;
pub mod fabric;
pub mod garment;
pub mod math;
pub mod pattern;
pub mod render;
pub mod web;

/// Hustota site strihu v cm.
pub const MESH: f32 = 1.0;
