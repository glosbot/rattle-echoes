// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bearing housing that goes into a STEP file and comes back: the body is built again from the faces in the file.

use super::turned::aside;
use crate::draw::{circle, level, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Vec3, cut,
    file::{
        self,
        exact::{self, Loop, Shell, Side},
        faces,
        step::{Header, bodies, read, write},
    },
    join, measure, moved,
    solid::{End, cone},
    surface::Surface,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "housing",
    name: "Bearing housing read from its file",
    about: "A part is written to a STEP file, the way it would be sent to a workshop. The file holds only exact faces and \
            edges. The solid at the front is built again from those, and every face of the file is shown on its own.",
    look_at: "Flat faces are blue, cylinders yellow and the cone green: these are all the pieces of the file, lifted apart. \
              Change the bolt holes and the file gets new faces.",
    variants: &["from the exact faces and edges of a file"],
    settings: &[
        Setting::count("holes", "Bolt holes", 6, 3, 10),
        Setting::length("bore", "Radius of the bore", 18.0, 12.0, 24.0),
        Setting::length("tall", "Height of the neck", 34.0, 20.0, 50.0),
        Setting::length("apart", "Space between the faces", 24.0, 10.0, 34.0),
    ],
    build,
};

const FLANGE: f64 = 62.0;
const THICK: f64 = 14.0;
const HOLE: f64 = 6.0;
const COLLAR: f64 = 10.0;

fn part(shapes: &mut Shapes, holes: u32, bore: f64, tall: f64) -> Result<Body> {
    let mut outline = vec![circle(Vec3::ZERO, FLANGE)];
    for k in 0..holes {
        let angle = TAU * f64::from(k) / f64::from(holes);
        outline.push(round_hole(Vec3::new(angle.cos(), angle.sin(), 0.0) * 49.0, HOLE));
    }
    let flange = raise(shapes, &level(0.0), &outline, THICK)?;
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let neck = cone(shapes, end(THICK, 39.0), end(THICK + tall, 30.0))?;
    let collar = raise(shapes, &level(THICK + tall), &[circle(Vec3::ZERO, 34.0)], COLLAR)?;
    let whole = join(shapes, &[&flange, &neck, &collar])?;
    let drill = raise(shapes, &level(-1.0), &[circle(Vec3::ZERO, bore)], THICK + tall + COLLAR + 2.0)?;
    cut(shapes, &whole, &[&drill])
}

/// The file with one part: its bytes.
fn file(shapes: &Shapes, body: &Body) -> Result<Vec<u8>> {
    let part = file::Part { name: "Housing", body, look: None, faces: Vec::new() };
    let wrong = |error: file::Error| Error::broken(error.to_string());
    let (solids, _) = bodies(shapes, &part, &[]).map_err(wrong)?;
    let product = exact::Product { name: "Housing".to_string(), bodies: solids, parts: Vec::new() };
    let model = exact::Model { products: vec![product], roots: vec![0] };
    write(&model, &Header { name: "housing.step".to_string(), ..Header::default() }).map_err(wrong)
}

/// One face of the file alone, with its own edges and corners, as a surface body.
fn alone(whole: &exact::Body, number: usize) -> exact::Body {
    let mut one = exact::Body { gap: whole.gap, ..exact::Body::default() };
    let mut face = whole.faces[number].clone();
    let mut edges: Vec<u32> = Vec::new();
    let mut corners: Vec<u32> = Vec::new();
    for border in &mut face.loops {
        if let Loop::Edges(sides) = border {
            for side in sides {
                let found = edges.iter().position(|e| *e == side.edge);
                let at = found.unwrap_or_else(|| {
                    let mut edge = whole.edges[side.edge as usize].clone();
                    for end in [&mut edge.start, &mut edge.end] {
                        let at = corners.iter().position(|c| *c == *end).unwrap_or_else(|| {
                            corners.push(*end);
                            one.corners.push(whole.corners[*end as usize]);
                            corners.len() - 1
                        });
                        *end = at as u32;
                    }
                    edges.push(side.edge);
                    one.edges.push(edge);
                    edges.len() - 1
                });
                *side = Side { edge: at as u32, forward: side.forward };
            }
        }
    }
    one.faces.push(face);
    one.shells = vec![Shell { closed: false, faces: vec![0] }];
    one
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (holes, bore) = (values.count("holes")?, values.number("bore")?);
    let (tall, apart) = (values.number("tall")?, values.number("apart")?);

    stage.step("Part", format!("A flange with {holes} bolt holes, a cone as neck, a collar and a bore of {bore} mm."));
    let made = part(&mut stage.shapes, holes, bore, tall)?;
    stage.before("Part before it was written", made.clone())?;

    stage.step("File", "It is written as STEP text and read back; only the faces, edges and corners are left.");
    let bytes = file(&stage.shapes, &made)?;
    let step = read(&bytes).map_err(|error| Error::broken(error.to_string()))?;
    let found = step.model.products.iter().flat_map(|product| &product.bodies).next();
    let exact = found.ok_or_else(|| Error::broken("the file has no body"))?.clone();
    stage.note("Size of the file, in bytes", bytes.len() as f64, "");

    stage.step("Build from the faces", "The triangles are made anew from the exact surfaces of the file.");
    let back = faces::body(&mut stage.shapes, &exact)?;
    let sizes = measure(&stage.shapes, &back)?;
    let slant = PI * tall / 3.0 * (39.0 * 39.0 + 39.0 * 30.0 + 30.0 * 30.0);
    let flange = PI * THICK * (FLANGE * FLANGE - f64::from(holes) * HOLE * HOLE);
    let volume = flange + slant + PI * 34.0 * 34.0 * COLLAR - PI * bore * bore * (THICK + tall + COLLAR);
    stage.proof("Volume of the rebuilt part", sizes.volume, "mm³", volume);
    let count = f64::from(holes) + 8.0;
    stage.proof("Faces in the file", exact.faces.len() as f64, "", count);
    let front = shift(&mut stage.shapes, &back, Vec3::new(75.0, -20.0, 0.0))?;
    stage.show("Rebuilt part", Look::Steel, front)?;

    stage.step(
        "Faces of the file",
        "Each alone, lifted by its height in the part: flange below, neck and collar above.",
    );
    // Faces at the same height, such as the walls of the holes, go up together, one after the other as in the file. The
    // last digits of a height are rounding, so they must not put them in an order.
    let mut levels: Vec<(f64, Vec<(usize, Body)>)> = Vec::new();
    for number in 0..exact.faces.len() {
        let one = faces::body(&mut stage.shapes, &alone(&exact, number))?;
        let height = measure(&stage.shapes, &one)?.centre.z;
        match levels.iter_mut().find(|level| (level.0 - height).abs() < 0.5) {
            Some(level) => level.1.push((number, one)),
            None => levels.push((height, vec![(number, one)])),
        }
    }
    levels.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (level, (_, same)) in levels.into_iter().enumerate() {
        for (number, one) in same {
            let way = aside(0.6, Vec3::new(-55.0, 80.0, level as f64 * apart * 0.6));
            let one = moved(&mut stage.shapes, &one, &way)?;
            let look = match exact.faces[number].surface {
                Surface::Plane { .. } => Look::Blue,
                Surface::Cylinder { .. } => Look::Yellow,
                _ => Look::Green,
            };
            stage.show(format!("Face {} of the file", number + 1), look, one)?;
        }
    }
    Ok(())
}

fn shift(shapes: &mut Shapes, body: &Body, way: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}
