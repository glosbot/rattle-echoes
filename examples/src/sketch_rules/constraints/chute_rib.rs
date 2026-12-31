// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A rib between an upright wall, a sloping roof plate, a round pipe and a sloping floor, drawn to their faces.

use super::{drawing, pt};
use crate::draw::{at, block, dots, level, line, polygon, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3,
    curve::Curve,
    sketch::{
        FaceTrace, face_trace,
        solver::{Constraint, Shape, Size, Sketch},
    },
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "chute_rib",
    name: "Rib of a chute frame",
    about: "A stiffening rib between a wall and a sloping roof plate that rests on a round rail, above a sloping \
            floor. Its profile is drawn on a plane through all four: the traces of their faces come into the sketch \
            as fixed curves, and rules hold the corners and edges to them.",
    look_at: "The thin lines on the front are the drawing and the traces of the faces. Change the slopes or move the \
              rail: the faces move and the solved rib follows them.",
    variants: &["to a face: point on a face, line on a plane, line parallel to a plane, square to a face"],
    settings: &[
        Setting::angle("roof", "Fall of the roof plate", 22.0, 10.0, 30.0),
        Setting::angle("floor", "Slope of the floor", 7.0, -8.0, 10.0),
        Setting::length("rail", "Distance of the rail from the wall", 70.0, 62.0, 80.0),
        Setting::length("length", "Length of the rib along the roof", 80.0, 60.0, 95.0),
    ],
    build,
};

/// Height of the roof at the wall, height and radius of the rail, floor height at the wall, depth of the short edge.
const HIGH: f64 = 125.0;
const AXIS: f64 = 34.0;
const ROUND: f64 = 12.0;
const FLOOR: f64 = 6.0;
const SHORT: f64 = 16.0;
/// Half the thickness of the rib.
const HALF: f64 = 4.0;

/// A plate drawn in the plane of x and z and pushed across the frame, from y = -6 to `far`.
fn plate(stage: &mut Stage, corners: &[(f64, f64)], far: f64) -> Result<Body> {
    let corners: Vec<Vec3> = corners.iter().map(|&(x, z)| at(x, z)).collect();
    let place = Frame { origin: Vec3::Y * far, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(&mut stage.shapes, &place, &[polygon(&corners)?], far + 6.0)
}

/// The surface of the face of a body that looks this way, or of its round wall.
fn face(stage: &Stage, body: &Body, way: Option<Vec3>) -> Result<Surface> {
    for face in topology(&stage.shapes, body)?.faces {
        let surface = stage.shapes.surfaces.get(face.surface as usize).cloned();
        let found = match (&surface, way) {
            (Some(Surface::Plane { frame }), Some(way)) => {
                (if face.reversed { -frame.z } else { frame.z }).dot(way) > 0.8
            }
            (Some(Surface::Cylinder { .. }), None) => true,
            _ => false,
        };
        if let (true, Some(surface)) = (found, surface) {
            return Ok(surface);
        }
    }
    Err(Error::broken("a face of the frame is missing"))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (roof, floor) = (values.angle("roof")?, values.angle("floor")?);
    let (rail, long) = (values.number("rail")?, values.number("length")?);
    let (fall, rise) = (roof.tan(), floor.tan());

    stage.step("Frame", "A wall, a roof plate that falls, a floor with a slope and a rail that lies across.");
    let wall = block(&mut stage.shapes, Vec3::new(-10.0, -6.0, -16.0), Vec3::new(0.0, 30.0, HIGH + 14.0))?;
    let top = plate(
        stage,
        &[(0.0, HIGH), (110.0, HIGH - 110.0 * fall), (110.0, HIGH + 10.0 - 110.0 * fall), (0.0, HIGH + 10.0)],
        30.0,
    )?;
    let bed = plate(stage, &[(0.0, -16.0), (110.0, -16.0), (110.0, FLOOR + 110.0 * rise), (0.0, FLOOR)], 30.0)?;
    let pipe = rod(&mut stage.shapes, Vec3::new(rail, -6.0, AXIS), Vec3::new(rail, 30.0, AXIS), ROUND)?;
    let support = block(&mut stage.shapes, Vec3::new(rail - 4.0, 20.0, -2.0), Vec3::new(rail + 4.0, 28.0, AXIS))?;
    stage.show("Wall", Look::Aluminium, wall.clone())?;
    stage.show("Roof plate", Look::Blue, top.clone())?;
    stage.show("Floor", Look::Grey, bed.clone())?;
    stage.show("Rail", Look::Steel, pipe.clone())?;
    stage.show("Rail support", Look::Steel, support)?;

    stage.step("Traces", "On the middle plane each face leaves a fixed curve: three straight lines and a circle.");
    let plane = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let faces = [
        face(stage, &wall, Some(Vec3::X))?,
        face(stage, &top, Some(-Vec3::Z))?,
        face(stage, &bed, Some(Vec3::Z))?,
        face(stage, &pipe, None)?,
    ];
    let mut sketch = Sketch::default();
    // A, B, E, C, D: from the foot at the wall around the rib; R is the middle of the rail.
    let rough = [(3.0, 45.0), (rail - 4.0, AXIS + 16.0), (long - 6.0, 82.0), (long, 92.0), (-3.0, HIGH + 4.0)];
    let p = rough.map(|(x, z)| sketch.point(x, z));
    let r = sketch.point(rail + 3.0, AXIS - 3.0);
    let [a, b, e, c, d] = p;
    let [ab, _, ec, cd, da] = [(a, b), (b, e), (e, c), (c, d), (d, a)].map(|(from, to)| sketch.line(from, to));
    let radial = sketch.line(b, r);
    let drawn = sketch.clone();
    let mut traces: Vec<FaceTrace> = Vec::new();
    for surface in &faces {
        traces.push(face_trace(&mut sketch, &plane, surface, 140.0)?);
    }
    let [upright, sloped, ground, round] = &traces[..] else { return Err(Error::broken("four traces")) };

    stage.step(
        "Rules to the faces",
        "Edges lie on wall and roof, one runs parallel to the floor and touches the rail, one is square to the roof.",
    );
    upright.line_on(&mut sketch, da)?;
    sloped.line_on(&mut sketch, cd)?;
    ground.line_parallel(&mut sketch, ab)?;
    round.point_on(&mut sketch, b)?;
    round.line_square(&mut sketch, radial)?;
    sketch.constrain(Constraint::Perpendicular(radial, ab));
    sloped.line_square(&mut sketch, ec)?;
    sketch.dimension(Size::Length(radial), ROUND);
    sketch.dimension(Size::Length(cd), long);
    sketch.dimension(Size::Length(ec), SHORT);
    let state = sketch.solve().map_err(Error::from)?;

    let space = |point: usize| plane.point(pt(&sketch, point));
    let far = |surface: &Surface, point: usize| surface.nearest(space(point)).distance.abs();
    stage.proof("Corner D from the wall", far(&faces[0], d), "mm", 0.0);
    stage.proof("Corner A from the wall", far(&faces[0], a), "mm", 0.0);
    stage.proof("Corner C from the roof plate", far(&faces[1], c), "mm", 0.0);
    stage.proof("Corner B from the rail", far(&faces[3], b), "mm", 0.0);
    stage.proof("Corner E below the roof, square to it", far(&faces[1], e), "mm", SHORT);
    let off = (AXIS - FLOOR - rail * rise) * floor.cos() + ROUND;
    stage.proof("Corner B above the floor", far(&faces[2], b), "mm", off);
    stage.proof("Corner A above the floor, as high as B", far(&faces[2], a), "mm", off);
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);

    stage.step("Rib", "The solved profile, pushed to both sides of its plane.");
    let corners: Vec<Vec3> = p.iter().map(|&point| pt(&sketch, point)).collect();
    let middle = Frame { origin: Vec3::Y * HALF, ..plane };
    let rib = raise(&mut stage.shapes, &middle, &[polygon(&corners)?], 2.0 * HALF)?;
    stage.show("Rib", Look::Yellow, rib)?;
    let front = |y: f64| Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::Y * y };
    // The profile without the traces, which go far beyond the frame.
    let mut own = sketch.clone();
    own.curves.truncate(drawn.curves.len());
    let shown = drawing(stage, &own, &front(-7.0), 0.9)?;
    stage.mark("Solved drawing", shown)?;
    let mut lines = Vec::new();
    for curve in traces.iter().flat_map(|trace| &trace.curves) {
        let ends = match sketch.curves[*curve].shape {
            Shape::Line { start, end } => [pt(&sketch, start), pt(&sketch, end)],
            _ => continue,
        };
        let [from, to] = cut_to(ends, [-12.0, 112.0], [-4.0, HIGH + 16.0])?;
        lines.push(line(at(from.x, from.y), at(to.x, to.y))?);
    }
    let place = front(-6.6);
    let lines: Vec<_> = lines.iter().filter_map(|l| l.moved(&place)).collect();
    let mut circle = level(0.0);
    (circle.origin, circle.y, circle.z) = (Vec3::new(rail, -6.6, AXIS), Vec3::Z, -Vec3::Y);
    let ring = echoes_kernel::curve::Segment {
        curve: Curve::Circle { frame: circle, radius: ROUND },
        start: 0.0,
        end: std::f64::consts::TAU,
    };
    let traces = wires(&mut stage.shapes, lines.iter().chain([&ring]), 0.45)?;
    stage.mark("Traces of the faces", traces)?;
    let corners: Vec<Vec3> = p.iter().map(|&point| plane.point(pt(&sketch, point)) - Vec3::Y * 7.0).collect();
    let points = dots(&mut stage.shapes, &corners, 2.6)?;
    stage.mark("Corners", points)?;
    let rough = drawing(stage, &drawn, &front(-16.0), 0.6)?;
    stage.before("Rough drawing", rough)
}

/// The part of a line, given by two of its places, that lies inside a window of the drawing.
fn cut_to([from, to]: [Vec3; 2], x: [f64; 2], y: [f64; 2]) -> Result<[Vec3; 2]> {
    let way = to - from;
    let (mut low, mut high) = (0.0f64, 1.0f64);
    for (start, step, [least, most]) in [(from.x, way.x, x), (from.y, way.y, y)] {
        if step.abs() > 1e-9 {
            let (one, two) = ((least - start) / step, (most - start) / step);
            (low, high) = (low.max(one.min(two)), high.min(one.max(two)));
        }
    }
    if high <= low {
        return Err(Error::broken("a trace outside of the picture"));
    }
    Ok([from + way * low, from + way * high])
}
