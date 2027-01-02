//! Binary glTF: metres, +Y up.

use super::Options;
use crate::texture;
use crate::{Error, Mesh, Result, V3};
use serde_json::{Value, json};
use std::io::Cursor;

#[derive(Default)]
struct Buffer {
    bytes: Vec<u8>,
    views: Vec<Value>,
}

impl Buffer {
    fn add(&mut self, data: Vec<u8>, target: Option<u32>) -> usize {
        let mut view = json!({ "buffer": 0, "byteOffset": self.bytes.len(), "byteLength": data.len() });
        if let Some(t) = target {
            view["target"] = json!(t);
        }
        self.views.push(view);
        self.bytes.extend(data);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        self.views.len() - 1
    }
}

fn png(i: &image::RgbImage) -> Result<Vec<u8>> {
    let mut out = Cursor::new(vec![]);
    i.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| Error::Format(e.to_string()))?;
    Ok(out.into_inner())
}

fn floats(v: impl IntoIterator<Item = f32>) -> Vec<u8> {
    v.into_iter().flat_map(|f| (f + 0.0).to_le_bytes()).collect()
}

pub fn glb(m: &Mesh, o: &Options) -> Result<Vec<u8>> {
    let turn = |p: V3| [p.0[0] as f32, p.0[2] as f32, -p.0[1] as f32];
    let normal = m.vertex_normals();
    let mut b = Buffer::default();
    let (mut attributes, mut accessors) = (json!({}), vec![]);
    let mut material = json!({ "name": "body", "pbrMetallicRoughness": { "metallicFactor": 0.0, "roughnessFactor": o.roughness } });
    let mut extra = json!({});

    // With a texture every face has its own corners, otherwise vertices are shared.
    let corners: Vec<u32> = if o.textured {
        m.f.iter().flatten().copied().collect()
    } else {
        (0..m.v.len() as u32).collect()
    };
    let points: Vec<[f32; 3]> = corners.iter().map(|&i| turn(m.v[i as usize]).map(|c| c / 1000.0)).collect();
    let lo = points.iter().fold([f32::MAX; 3], |a, p| std::array::from_fn(|i| a[i].min(p[i])));
    let hi = points.iter().fold([f32::MIN; 3], |a, p| std::array::from_fn(|i| a[i].max(p[i])));
    let mut attribute = |b: &mut Buffer, name: &str, data: Vec<u8>, kind: &str, component: u32| {
        let view = b.add(data, Some(34962));
        accessors.push(json!({ "bufferView": view, "componentType": component, "count": corners.len(), "type": kind }));
        if component == 5123 {
            accessors.last_mut().unwrap()["normalized"] = json!(true);
        }
        attributes[name] = json!(accessors.len() - 1);
    };
    attribute(&mut b, "POSITION", floats(points.iter().flatten().copied()), "VEC3", 5126);
    attribute(
        &mut b,
        "NORMAL",
        floats(corners.iter().flat_map(|&i| turn(normal[i as usize]))),
        "VEC3",
        5126,
    );
    if o.textured {
        let a = texture::bake(m, 2048);
        attribute(&mut b, "TEXCOORD_0", floats(a.uv.iter().flatten().flatten().copied()), "VEC2", 5126);
        let pbr = texture::pbr_from_albedo(&a.albedo, o.roughness);
        let images = [b.add(png(&a.albedo)?, None), b.add(png(&pbr)?, None)];
        extra = json!({
            "images": images.map(|v| json!({ "bufferView": v, "mimeType": "image/png" })),
            "textures": [{ "source": 0, "sampler": 0 }, { "source": 1, "sampler": 0 }],
            "samplers": [{ "magFilter": 9729, "minFilter": 9729, "wrapS": 33071, "wrapT": 33071 }],
        });
        material["pbrMetallicRoughness"] = json!({
            "baseColorTexture": { "index": 0 }, "metallicRoughnessTexture": { "index": 1 }, "metallicFactor": 1.0, "roughnessFactor": 1.0,
        });
    } else if !m.color.is_empty() {
        // glTF wants linear vertex colours.
        let linear = |c: u8| {
            let c = c as f64 / 255.0;
            let l = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
            (l * 65535.0).round() as u16
        };
        let data = m
            .color
            .iter()
            .flat_map(|c| [linear(c[0]), linear(c[1]), linear(c[2]), 65535])
            .flat_map(u16::to_le_bytes)
            .collect();
        attribute(&mut b, "COLOR_0", data, "VEC4", 5123);
    }
    accessors[0]["min"] = json!(lo);
    accessors[0]["max"] = json!(hi);
    let index: Vec<u32> = if o.textured {
        (0..corners.len() as u32).collect()
    } else {
        m.f.iter().flatten().copied().collect()
    };
    let count = index.len();
    let view = b.add(index.into_iter().flat_map(u32::to_le_bytes).collect(), Some(34963));
    accessors.push(json!({ "bufferView": view, "componentType": 5125, "count": count, "type": "SCALAR" }));

    let mut doc = json!({
        "asset": { "version": "2.0", "generator": "apparel-studio" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": o.name }],
        "meshes": [{ "primitives": [{ "attributes": attributes, "indices": accessors.len() - 1, "material": 0 }] }],
        "materials": [material],
        "accessors": accessors,
        "bufferViews": b.views,
        "buffers": [{ "byteLength": b.bytes.len() }],
    });
    doc.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let mut text = serde_json::to_vec(&doc).map_err(|e| Error::Format(e.to_string()))?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend((28 + text.len() as u32 + b.bytes.len() as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend((b.bytes.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(b.bytes);
    Ok(out)
}
