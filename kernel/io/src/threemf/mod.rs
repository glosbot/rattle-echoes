// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! 3MF files (3D Manufacturing Format, core standard 1.3), for printing.
//!
//! [`write`] makes a file of exact bodies: an object for each one, with its name and color, and the places where it stands.
//! [`read`] gives the triangles of any file as a [`Model`](crate::Model), and [`write_model`] writes one.
//!
//! What the extensions add stands in a [`Package`]: colours, mixed materials and pictures (materials 1.2), several files
//! and lasting names (production 1.1), slices (slice 1.0), and lattices of beams and balls (beam lattice 1.2). Settings of
//! a slicer are not read.

mod flat;
mod package;
mod parse;
mod read;
mod store;

pub use package::{
    Ball, Beam, Blend, Cap, Clip, Content, Group, Kind, Lattice, Outline, Package, Pick, Placed, Set, Slice, Stack,
    Thing, Tile, Use, Wrap,
};
pub(crate) use read::plain;
pub use read::{read, read_package};
pub use store::write_model;

use crate::exact::Color;
use crate::xml::xml;
use crate::zip::{self, File};
use crate::{Error, Part, Scene};
use body::topology;
use num::{Matrix, Vec3};
use std::fmt::Write;

const TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>
"#;

const LINKS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;

/// The metadata names that the standard knows without a namespace of their own.
const KNOWN: [&str; 9] = [
    "Title",
    "Designer",
    "Description",
    "Copyright",
    "LicenseTerms",
    "Rating",
    "CreationDate",
    "ModificationDate",
    "Application",
];
/// The colour of the faces without a look of their own on a body without one, where other faces have one.
const UNPAINTED: &str = "      <base name=\"default\" displaycolor=\"#C0C0C0\"/>\n";

/// A 3MF file of a scene. The same scene gives the same bytes.
///
/// `facts` are lines about the file, each with its name and text. The standard knows Title, Designer, Description,
/// Copyright, LicenseTerms, Rating, CreationDate and ModificationDate. Title and Application come from the scene and can
/// be replaced; an empty text leaves a line out.
///
/// An error when the scene does not hold together, a fact has another name than the standard knows, a place mirrors
/// its body, or a look belongs to a face that is not there.
pub fn write(scene: &Scene, facts: &[(&str, &str)]) -> Result<Vec<u8>, Error> {
    let model = model(scene, facts)?;
    let files = [("[Content_Types].xml", TYPES), ("_rels/.rels", LINKS), ("3D/3dmodel.model", &model)];
    zip::write(&files.map(|(name, text)| File { name, data: text.as_bytes(), compressed: true }))
}

/// The one file in a 3MF archive that says something.
fn model(scene: &Scene, facts: &[(&str, &str)]) -> Result<String, Error> {
    scene.check()?;
    let mut out = String::new();
    out += "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
    out += "<model unit=\"millimeter\" xml:lang=\"en-US\" ";
    out += "xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n";
    let mut lines = vec![("Title", scene.name), ("Designer", ""), ("Application", scene.program)];
    for &(name, text) in facts {
        if !KNOWN.contains(&name) {
            return Err(Error::new(name, "this is not a fact that the standard of 3MF knows"));
        }
        match lines.iter_mut().find(|line| line.0 == name) {
            Some(line) => line.1 = text,
            None => lines.push((name, text)),
        }
    }
    for (name, text) in lines.into_iter().filter(|line| !line.1.is_empty()) {
        let _ = writeln!(out, "  <metadata name=\"{}\">{}</metadata>", xml(name), xml(text));
    }
    out += "  <resources>\n";
    if !scene.looks.is_empty() {
        out += "    <basematerials id=\"1\">\n";
        for look in &scene.looks {
            let _ = writeln!(
                out,
                "      <base name=\"{}\" displaycolor=\"{}\"/>",
                xml(&look.color.name),
                hexadecimal(&look.color)
            );
        }
        if scene.parts.iter().any(|part| part.look.is_none() && !part.faces.is_empty()) {
            out += UNPAINTED;
        }
        out += "    </basematerials>\n";
    }
    for (number, part) in scene.parts.iter().enumerate() {
        object(&mut out, scene, number + 2, part)?;
    }
    out += "  </resources>\n  <build>\n";
    for item in &scene.items {
        let _ = write!(out, "    <item objectid=\"{}\"", item.part + 2);
        if let Some(place) = &item.place {
            if place.determinant() < 0.0 {
                return Err(Error::new(item.name, "a 3MF file cannot mirror a body at its place"));
            }
            let Matrix { x, y, z, origin } = place;
            let axes = axes(x, y, z);
            let origin = [origin.x, origin.y, origin.z].map(short).join(" ");
            let _ = write!(out, " transform=\"{axes} {origin}\"");
        }
        out += "/>\n";
    }
    out += "  </build>\n</model>\n";
    Ok(out)
}

fn object(out: &mut String, scene: &Scene, id: usize, part: &Part) -> Result<(), Error> {
    let mesh = &part.body.mesh;
    // The object of a solid has to be closed in a 3MF file
    if part.body.solid && !crate::step::closed(mesh) {
        return Err(Error::new(part.name, "the solid is open"));
    }
    let mut looks: Vec<Option<usize>> = Vec::new();
    if !part.faces.is_empty() {
        let topology = topology(scene.shapes, part.body).map_err(|e| Error::new(part.name, e.to_string()))?;
        looks = vec![None; mesh.triangles.len()];
        for &(face, look) in &part.faces {
            let Some(face) = topology.faces.get(face as usize) else {
                return Err(Error::new(part.name, format!("there is no face {face} that could have a look")));
            };
            for &triangle in &face.triangles {
                looks[triangle as usize] = Some(look);
            }
        }
    }
    let kind = if part.body.solid { "model" } else { "surface" };
    let _ = write!(out, "    <object id=\"{id}\" type=\"{kind}\" name=\"{}\"", xml(part.name));
    // Whoever gives single triangles a material has to give the object one, too: without a look of its own that is the
    // one for what nobody painted, which comes behind the looks of the scene
    if let Some(look) = part.look.or((!part.faces.is_empty()).then_some(scene.looks.len())) {
        let _ = write!(out, " pid=\"1\" pindex=\"{look}\"");
    }
    out.push_str(">\n      <mesh>\n        <vertices>\n");
    for p in &mesh.points {
        let _ = writeln!(out, "          <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", short(p.x), short(p.y), short(p.z));
    }
    out.push_str("        </vertices>\n        <triangles>\n");
    for (i, [a, b, c]) in mesh.triangles.iter().enumerate() {
        let _ = write!(out, "          <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"");
        if let Some(Some(look)) = looks.get(i) {
            let _ = write!(out, " pid=\"1\" p1=\"{look}\"");
        }
        out.push_str("/>\n");
    }
    out.push_str("        </triangles>\n      </mesh>\n    </object>\n");
    Ok(())
}

/// The numbers of the axes of a place.
fn axes(x: &Vec3, y: &Vec3, z: &Vec3) -> String {
    let axes = [x.x, x.y, x.z, y.x, y.y, y.z, z.x, z.y, z.z];
    let largest = axes.iter().fold(0.0, |most: f64, number| most.max(number.abs()));
    // Nine digits behind the first one of the largest number, so that a small scale does not vanish
    let decimals = (9.0 - largest.log10().floor()).clamp(0.0, 300.0) as usize;
    axes.map(|number| trimmed(format!("{number:.decimals$}"))).join(" ")
}

/// At most six decimals. As in JavaScript, a number in the middle between two goes away from zero.
fn short(x: f64) -> String {
    // Only odd multiples of 1/128 lie in the middle
    let part = x * 128.0;
    let middle = part.fract() == 0.0 && (part / 2.0).fract() != 0.0;
    trimmed(format!("{:.6}", if middle { x * (1.0 + f64::EPSILON) } else { x }))
}

/// A number without the zeros at the end of its decimals.
fn trimmed(text: String) -> String {
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    if text == "-0" { "0".to_string() } else { text.to_string() }
}

fn hexadecimal(color: &Color) -> String {
    let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [r, g, b] = color.rgb.map(byte);
    let opacity = byte(color.opacity);
    if opacity == 255 { format!("#{r:02X}{g:02X}{b:02X}") } else { format!("#{r:02X}{g:02X}{b:02X}{opacity:02X}") }
}
