// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two endless sculptures: a square bar that meets itself turned, and a knot of round bar with mitred corners.

use crate::draw::{at, block, circle, line, rectangle, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    cut, measure, moved,
    solid::{Sweep, sweep},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "knot",
    name: "Two endless sculptures",
    about: "A square bar is carried once around a circle and turns on the way, so its end meets its start a quarter \
            further on: one side of the ring goes on into the next. Beside it a round bar runs along twelve straight \
            pieces that make a knot, back to a hair before its start.",
    look_at: "Follow one face of the ring around and count how often you go round before you are back. Two thin slits, \
              at the top and the bottom, open the ring. On the knot, look \
              at the mitred corners, and at how close the bar passes itself.",
    variants: &[
        "any outline along a smooth path",
        "outline that turns on its way",
        "closed path that comes back turned",
        "path with sharp corners, mitred",
        "path with corners, cut half way",
        "path that touches or crosses itself: say so",
    ],
    settings: &[
        Setting::count("quarters", "Quarter turns of the ring", 1, 1, 3),
        Setting::length("square", "Side of the square bar", 6.0, 4.0, 7.0),
        Setting::length("bar", "Diameter of the knot's bar", 4.0, 2.5, 5.5),
    ],
    build,
};

/// The radius of the ring.
const RING: f64 = 16.0;
/// The corners of the knot, in steps of STEP millimetres. Its bar passes itself two steps apart.
const KNOT: [[f64; 3]; 12] = [
    [3.0, -3.0, -1.0],
    [3.0, -3.0, 1.0],
    [-1.0, -3.0, 1.0],
    [-1.0, 3.0, 1.0],
    [-1.0, 3.0, -3.0],
    [1.0, 3.0, -3.0],
    [1.0, -1.0, -3.0],
    [1.0, -1.0, 3.0],
    [-3.0, -1.0, 3.0],
    [-3.0, 1.0, 3.0],
    [-3.0, 1.0, -1.0],
    [3.0, 1.0, -1.0],
];
const STEP: f64 = 3.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let quarters = values.count("quarters")?;
    let (side, bar) = (values.number("square")?, values.number("bar")?);

    stage.step(
        "Ring",
        format!("A square of {side} mm around a circle, turning by {} degrees on the way.", 90 * quarters),
    );
    let middle = Vec3::new(-22.0, 0.0, RING + 10.0);
    let frame = Frame::new(middle, -Vec3::Y, -Vec3::Z).ok_or_else(plane)?;
    let path = [Segment { curve: Curve::Circle { frame, radius: RING }, start: 0.0, end: TAU }];
    let outline = [rectangle(at(-side / 2.0, -side / 2.0), at(side / 2.0, side / 2.0))?];
    let place = Frame::new(path[0].start_point(), Vec3::X, Vec3::Y).ok_or_else(plane)?;
    let step = Sweep {
        place,
        borders: &outline,
        path: &path,
        keeps_direction: false,
        twist: PI / 2.0 * f64::from(quarters),
        scale: 1.0,
        solid: true,
    };
    let ring = sweep(&mut stage.shapes, &step)?;
    // The middle of the square stays on the circle, so turning it changes nothing of the volume.
    stage.note("Area of the square times the length of the circle", side * side * TAU * RING, "mm³");
    let marks = wires(&mut stage.shapes, &path, 0.8)?;
    stage.tool("Path of the ring", marks)?;
    // Slits where the circle begins and across from it: without them the STEP file of this ring is wrong, see
    // made/faults/sweep.md.
    let bottom = middle - Vec3::Z * RING;
    let slit = block(
        &mut stage.shapes,
        bottom - Vec3::new(0.3, side, side),
        bottom + Vec3::new(0.3, side, side + 2.0 * RING),
    )?;
    let ring = cut(&stage.shapes, &ring, &[&slit])?;
    stage.show("Ring", Look::Copper, ring)?;

    stage.step(
        "Knot",
        format!("A circle of {bar} mm along twelve straight pieces that make a knot. Each corner is cut half way."),
    );
    let knot = knot()?;
    let turn = facing(Vec3::new(22.0, 0.0, RING + 10.0))?;
    let mut length = 0.0;
    for piece in &knot {
        length += (piece.end_point() - piece.start_point()).length();
    }
    let body = tube(stage, &knot, bar)?;
    stage.proof("Volume of the knot", measure(&stage.shapes, &body)?.volume, "mm³", PI * bar * bar / 4.0 * length);
    // The knot is swept upright on its grid and turned afterwards: see made/faults/sweep.md.
    let body = moved(&mut stage.shapes, &body, &turn)?;
    stage.show("Knot", Look::Blue, body)?;

    // Where the bar passes itself the middles are two steps apart: a thicker bar would run into itself.
    let thick = 2.0 * STEP + 1.0;
    let said = match tube(stage, &knot, thick) {
        Ok(_) => return Err(Error::broken("a bar that runs into itself was not refused")),
        Err(error) => error.text,
    };
    stage.step("Too thick", format!("With a bar of {thick} mm the kernel makes nothing and says: {said}."));
    stage.note("Thickest bar before it touches itself", 2.0 * STEP, "mm");

    stage.step("Plinths", "A block under each, with a pin that carries it.");
    let mut lowest = turn.point(knot[0].start_point());
    for piece in &knot {
        let point = turn.point(piece.start_point());
        if point.z < lowest.z {
            lowest = point;
        }
    }
    for (name, top, x) in [("ring", middle.z - RING - side / 2.0 + 0.5, -22.0), ("knot", lowest.z, lowest.x)] {
        let y = if name == "knot" { lowest.y } else { 0.0 };
        let base = block(&mut stage.shapes, Vec3::new(x - 9.0, -9.0, -4.0), Vec3::new(x + 9.0, 9.0, 0.0))?;
        stage.show(format!("Plinth of the {name}"), Look::Black, base)?;
        let pin = rod(&mut stage.shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, top), 1.2)?;
        stage.show(format!("Pin of the {name}"), Look::Steel, pin)?;
    }
    Ok(())
}

/// A round bar of this diameter along a closed path.
fn tube(stage: &mut Stage, path: &[Segment], diameter: f64) -> Result<echoes_kernel::Body> {
    let start = path[0].start_point();
    let way = (path[0].end_point() - start).unit().ok_or_else(plane)?;
    let side = if way.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
    let place = Frame::new(start, way, side).ok_or_else(plane)?;
    let outline = [circle(Vec3::ZERO, diameter / 2.0)];
    let step = Sweep { place, borders: &outline, path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true };
    sweep(&mut stage.shapes, &step)
}

/// The knot on its grid around the origin. It begins half way along a piece and stops a hair before it is back.
fn knot() -> Result<Vec<Segment>> {
    let corners: Vec<Vec3> = KNOT.iter().map(|[x, y, z]| Vec3::new(*x, *y, *z) * STEP).collect();
    // Half way along the piece from the last corner but one to the last.
    let half = (corners[10] + corners[11]) / 2.0;
    let mut walk = vec![half, corners[11]];
    walk.extend_from_slice(&corners[..11]);
    walk.push(half + (corners[10] - corners[11]) * 0.02);
    walk.windows(2).map(|pair| line(pair[0], pair[1])).collect()
}

/// The turn that shows the three lobes of the knot to whoever looks, and takes it to its place.
fn facing(middle: Vec3) -> Result<Matrix> {
    let towards = Vec3::new(0.7, -1.6, 1.0).unit().ok_or_else(plane)?;
    let right = Vec3::Z.cross(towards).unit().ok_or_else(plane)?;
    let up = towards.cross(right);
    let diagonal = Vec3::new(1.0, 1.0, 1.0) / 3.0_f64.sqrt();
    let first = Vec3::new(1.0, -1.0, 0.0) / 2.0_f64.sqrt();
    let second = diagonal.cross(first);
    let turned = |v: Vec3| right * v.dot(first) + up * v.dot(second) + towards * v.dot(diagonal);
    Ok(Matrix { x: turned(Vec3::X), y: turned(Vec3::Y), z: turned(Vec3::Z), origin: middle })
}

fn plane() -> Error {
    Error::broken("a plane without a direction")
}
