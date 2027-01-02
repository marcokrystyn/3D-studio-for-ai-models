//! 3MF package with vertex colours from the materials extension.

use super::Options;
use crate::{Error, Mesh, Result};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};
use zip::write::SimpleFileOptions;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn threemf(m: &Mesh, o: &Options) -> Result<Vec<u8>> {
    let mut x = String::from(concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?>"#,
        "\n",
        r#"<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:m="http://schemas.microsoft.com/3dmanufacturing/material/2015/02">"#,
    ));
    let name = escape(&o.name);
    write!(
        x,
        r#"<metadata name="Title">{name}</metadata><metadata name="Application">apparel-studio</metadata><resources>"#
    )
    .unwrap();
    // Slightly rounded colours keep the palette, and the file, small.
    let mut palette = vec![];
    let mut at = HashMap::new();
    let colour: Vec<usize> = m
        .color
        .iter()
        .map(|c| {
            let c = c.map(|v| ((v as u16 + 4) / 8 * 8).min(255) as u8);
            *at.entry(c).or_insert_with(|| {
                palette.push(c);
                palette.len() - 1
            })
        })
        .collect();
    if !palette.is_empty() {
        x.push_str(r#"<m:colorgroup id="2">"#);
        for [r, g, b] in &palette {
            write!(x, r##"<m:color color="#{r:02X}{g:02X}{b:02X}FF"/>"##).unwrap();
        }
        x.push_str("</m:colorgroup>");
    }
    let paint = if palette.is_empty() { "" } else { r#" pid="2" pindex="0""# };
    write!(x, r#"<object id="1" type="model" name="{name}"{paint}><mesh><vertices>"#).unwrap();
    for p in &m.v {
        let [a, b, c] = p.0.map(|c| c as f32);
        write!(x, r#"<vertex x="{a}" y="{b}" z="{c}"/>"#).unwrap();
    }
    x.push_str("</vertices><triangles>");
    for t in &m.f {
        write!(x, r#"<triangle v1="{}" v2="{}" v3="{}""#, t[0], t[1], t[2]).unwrap();
        if !colour.is_empty() {
            let c = t.map(|i| colour[i as usize]);
            write!(x, r#" pid="2" p1="{}" p2="{}" p3="{}""#, c[0], c[1], c[2]).unwrap();
        }
        x.push_str("/>");
    }
    x.push_str(r#"</triangles></mesh></object></resources><build><item objectid="1"/></build></model>"#);

    let types = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;
    let bad = |e: zip::result::ZipError| Error::Format(e.to_string());
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    // A fixed date, otherwise two exports would differ.
    let opts = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    for (path, text) in [("[Content_Types].xml", types), ("_rels/.rels", rels), ("3D/3dmodel.model", &x)] {
        z.start_file(path, opts).map_err(bad)?;
        z.write_all(text.as_bytes())?;
    }
    Ok(z.finish().map_err(bad)?.into_inner())
}
