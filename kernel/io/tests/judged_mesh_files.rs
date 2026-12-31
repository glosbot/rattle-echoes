// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Files of triangles beside OpenCascade and OpenSCAD, from `cases/judges/ops/mesh-files.py`: our readers read what they
//! and two libraries write, and they read what we write.
//!
//! `MAKE_MESHES=1` writes the files that are ours, `own_*`, anew. Without it their bytes have to be the same.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes};
use feature::{Extrude, extrude};
use geom::{Frame, Surface};
use io::{Error, Fineness, Model, Unit, amf, glb, obj, off, ply, stl, svg, threemf};
use std::path::PathBuf;

fn path(name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "tests/data/meshes", name].iter().collect()
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(path(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The files that our own writers make, each from the body in the OFF file of the same name.
const OWN: [&str; 32] = [
    "own_plate.stl",
    "own_plate_text.stl",
    "own_rod_text.stl",
    "own_pin.stl",
    "own_far.stl",
    "own_plate_inch.stl",
    "own_far.off",
    "own_rod.off",
    "own_plate.ply",
    "own_stairs_highest.ply",
    "own_cavity_text.ply",
    "own_pin.ply",
    "own_far.ply",
    "own_two.obj",
    "own_wedge.obj",
    "own_cavity.obj",
    "own_pin.obj",
    "own_far.obj",
    "own_plate.amf",
    "own_stairs_packed.amf",
    "own_frame.amf",
    "own_rod.amf",
    "own_star.amf",
    "own_pin.amf",
    "own_far.amf",
    "own_stairs.3mf",
    "own_cavity.3mf",
    "own_rod.3mf",
    "own_pin.3mf",
    "own_far.3mf",
    "own_frame.glb",
    "own_star.gltf",
];
const MORE: [&str; 9] = [
    "own_wedge_fine.stl",
    "own_star_fine.stl",
    "own_cavity_fine.stl",
    "own_cavity.amf",
    "own_wedge.glb",
    "own_cavity.glb",
    "own_rod.glb",
    "own_pin.glb",
    "own_far.glb",
];

fn written(name: &str) -> Result<Vec<u8>, Error> {
    let (stem, ending) = name.rsplit_once('.').unwrap();
    // No side of a triangle longer than 3 mm: the body stays the same
    let fine = Fineness { longest: Some(3.0), ..Fineness::MEDIUM };
    let fineness = if stem.ends_with("_fine") { Some(fine) } else { None };
    let (shape, how) = stem.strip_prefix("own_").unwrap().split_once('_').unwrap_or((&stem[4..], ""));
    let mm = Unit::Millimeter;
    // One inch in the file for each millimetre of the body
    let unit = if how == "inch" { Unit::Inch } else { mm };
    let mut model = off::read(&file(&format!("{shape}.off")), unit)?;
    // Inside of an archive OpenSCAD looks for the name of the archive
    model.name = stem.into();
    match ending {
        "stl" => stl::write_model(&model, &stl::Options { text: !how.is_empty() && how != "inch", unit, fineness }),
        "off" => off::write(&model, mm),
        "ply" => {
            let form = match how {
                "text" => ply::Form::Text,
                "highest" => ply::Form::BinaryHighest,
                _ => ply::Form::Binary,
            };
            ply::write(&model, mm, form)
        }
        "obj" => Ok(obj::write(&model, mm, "none.mtl")?.object),
        "amf" => amf::write(&model, mm, how == "packed"),
        "3mf" => threemf::write_model(&model, mm),
        "glb" => glb::write_model(&model, glb::Form::Binary),
        "gltf" => glb::write_model(&model, glb::Form::Text),
        other => panic!("no writer for {other}"),
    }
}

#[test]
fn our_files_stay_the_same() {
    for name in OWN.into_iter().chain(MORE) {
        let bytes = written(name).unwrap();
        if std::env::var_os("MAKE_MESHES").is_some() {
            std::fs::write(path(name), &bytes).unwrap();
        }
        assert!(bytes == file(name), "{name}: the writer makes another file now");
    }
}

fn read(name: &str, unit: Unit) -> Result<Model, Error> {
    let data = file(name);
    let beside = |other: &str| std::fs::read(path(other)).ok();
    match name.rsplit_once('.').unwrap().1 {
        "stl" => stl::read_in(&data, unit),
        "off" => off::read(&data, unit),
        "ply" => ply::read(&data, unit),
        "obj" => obj::read(&data, unit, &beside),
        "amf" => amf::read(&data),
        "3mf" => threemf::read(&data),
        "glb" | "gltf" => glb::read(&data, &beside),
        other => panic!("no reader for {other}"),
    }
}

/// The SVG files that our writer makes, each from the one of the same name by hand.
const OUTLINES: [&str; 5] = ["own_washer", "own_heart", "own_ellipse", "own_gear", "own_mirrored"];

#[test]
fn our_files_of_outlines_stay_the_same() {
    for name in OUTLINES {
        let svg = svg::read(&outline(&format!("{}.svg", &name[4..])), &svg::Way::default()).unwrap();
        let bytes = svg::write(&svg).unwrap();
        let path = path("").join(format!("../outlines/{name}.svg"));
        if std::env::var_os("MAKE_MESHES").is_some() {
            std::fs::write(&path, &bytes).unwrap();
        }
        assert!(bytes == std::fs::read(&path).unwrap(), "{name}: the writer makes another file now");
    }
}

fn outline(name: &str) -> Vec<u8> {
    file(&format!("../outlines/{name}"))
}

/// Each shape of a file becomes a plate.
#[test]
fn outlines() {
    judged::compare("mesh-files_svg", |case| {
        let svg = svg::read(&outline(case.word("file")), &svg::Way::default())?;
        let mut shapes = Shapes::default();
        let mut areas = Vec::new();
        for shape in &svg.shapes {
            areas.extend(shape.areas()?);
        }
        let mut plates = Vec::new();
        for area in &areas {
            let (start, end) = (0.0, case.number("h"));
            let step = Extrude { place: area.place, borders: &area.borders, start, end, taper: [0.0; 2], solid: true };
            plates.push(extrude(&mut shapes, &step)?);
        }
        let body = body::join(&shapes, &plates.iter().collect::<Vec<_>>())?;
        ours::body(&shapes, &body)
    });
}

/// The body with the plane of each of its triangles, so that its flat faces can be counted.
fn with_planes(shapes: &mut Shapes, mut body: Body) -> Body {
    let mesh = &mut body.mesh;
    for (triangle, surface) in mesh.triangles.iter().zip(&mut mesh.surfaces) {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
        // Corners of 32 bits lie a little beside their plane
        let near = 1e-6 * (1.0 + a.length());
        let normal = (b - a).cross(c - a) / (b - a).cross(c - a).length();
        let fits = |known: &Surface| {
            let Surface::Plane { frame } = known else { return false };
            frame.z.dot(normal) > 0.0 && [a, b, c].iter().all(|p| (*p - frame.origin).dot(frame.z).abs() < near)
        };
        *surface = shapes.surfaces.iter().position(fits).unwrap_or_else(|| {
            shapes.surfaces.push(Surface::Plane { frame: Frame::around(a, normal).unwrap() });
            shapes.surfaces.len() - 1
        }) as u32;
    }
    body
}

#[test]
fn mesh_files() {
    judged::compare("mesh-files", |case| {
        let name = case.word("file");
        let unit = if case.word("unit") == "in" { Unit::Inch } else { Unit::Millimeter };
        let mut shapes = Shapes::default();
        let body = with_planes(&mut shapes, read(name, unit)?.joined()?.body());
        Ok::<_, num::Error>(ours::body(&shapes, &body)?)
    });
}
