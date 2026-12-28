// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bent pipe with a joint in it: the flanges, the gasket and the bolts are placed with planes and axes.

use crate::draw::{circle, line, raise, rectangle, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    hole::{Depth, Hole, hole},
    measure,
    solid::{PathCorners, Pipe, PipeSection, pipe},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "flange",
    name: "Bent pipe with a flange joint",
    about: "A pipe line is parted at a chosen distance along its way. A plane across the path there carries the first \
            flange. A second plane beside its face carries the gasket, and one more the second flange. Each bolt hole \
            is drilled along an axis that stands square to a flange face at a point.",
    look_at: "The clear plate is the plane across the path. Move the joint along the pipe, into the bend or beyond it: \
              the plate, the flanges and the axes turn with it. The gap pulls the joint apart along the path.",
    variants: &[
        "plane across a path at a distance",
        "plane beside a plane or face",
        "axis where two planes meet, axis square to a face at a point",
    ],
    settings: &[
        Setting::length("distance", "Joint, along the pipe from its start", 115.0, 40.0, 165.0),
        Setting::angle("bend", "Bend of the pipe", 60.0, 30.0, 90.0),
        Setting::length("gap", "Joint pulled apart by", 24.0, 8.0, 40.0),
        Setting::count("bolts", "Bolts", 4, 3, 8),
    ],
    build,
};

/// Outer radius and wall of the pipe; radius and thickness of a flange; the circle of the bolts.
const PIPE: f64 = 15.0;
const WALL: f64 = 2.5;
const FLANGE: f64 = 34.0;
const THICK: f64 = 9.0;
const BOLTS: f64 = 25.0;
const GASKET: f64 = 2.0;
/// The straight piece before the bend, the radius of the bend, and the straight piece after it.
const FIRST: f64 = 60.0;
const BEND: f64 = 75.0;
const LAST: f64 = 80.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (distance, bend) = (values.number("distance")?, values.angle("bend")?);
    let (gap, bolts) = (values.number("gap")?, values.count("bolts")?);
    let path = path(bend)?;
    let total: f64 = path.iter().map(length).sum();

    stage.step(
        "Plane across the path",
        format!(
            "The plane stands {distance} mm along the path of {total:.0} mm, square to the way the path runs there."
        ),
    );
    let (before, after, point, way) = parted(&path, distance);
    let across = Frame::new(point, way, Vec3::Y).ok_or_else(|| Error::broken("no plane across the path"))?;
    let plate = raise(
        &mut stage.shapes,
        &across,
        &[rectangle(Vec3::new(-52.0, -52.0, 0.0), Vec3::new(52.0, 52.0, 0.0))?],
        0.4,
    )?;
    stage.show("Plane across the path", Look::Clear, plate)?;
    let lines = wires(&mut stage.shapes, &path, 1.6)?;
    stage.mark("Path", lines)?;

    stage.step("Pipe up to the plane", "The pipe runs along the path up to the plane.");
    let first = tube(stage, &before)?;
    let volume = measure(&stage.shapes, &first)?.volume;
    let section = PI * (PIPE * PIPE - (PIPE - WALL) * (PIPE - WALL));
    stage.proof("Volume of the pipe up to the plane", volume, "mm³", section * distance);
    stage.show("Pipe, first piece", Look::Steel, first)?;

    stage.step("First flange", "A disc that ends in the plane, with a bore for the pipe.");
    let beside = |by: f64| Frame { origin: point + way * by, ..across };
    let one = disc(stage, &beside(-THICK), bolts)?;
    stage.show("First flange", Look::Blue, one)?;

    stage.step("Planes beside the face", format!("The gasket lies on a plane {} mm beside the face.", gap / 2.0));
    let ring = [circle(Vec3::ZERO, FLANGE - 5.0), round_hole(Vec3::ZERO, PIPE - WALL)];
    let gasket = raise(&mut stage.shapes, &beside(gap / 2.0 - GASKET / 2.0), &ring, GASKET)?;
    stage.show("Gasket", Look::Red, gasket)?;

    stage.step("Second flange and pipe", format!("The same disc on a plane {gap} mm beside the first face."));
    let two = disc(stage, &beside(gap), bolts)?;
    stage.show("Second flange", Look::Blue, two)?;
    if !after.is_empty() {
        let rest = tube(stage, &after)?;
        let shift = echoes_kernel::Matrix { origin: way * gap, ..Matrix::IDENTITY };
        let rest = echoes_kernel::moved(&mut stage.shapes, &rest, &shift)?;
        stage.show("Pipe, second piece", Look::Steel, rest)?;
    }

    stage.step("Axes and bolts", "Through every hole runs its axis, square to the flange face.");
    let (mut axes, mut shanks, mut heads) = (Vec::new(), Vec::new(), Vec::new());
    for spot in spots(bolts) {
        let start = across.point(spot);
        let on = |by: f64| start + way * by;
        axes.push(line(on(-THICK - 22.0), on(gap + THICK + 34.0))?);
        shanks.push(rod(&mut stage.shapes, on(-THICK), on(gap + THICK + 7.0), 3.6)?);
        heads.push(rod(&mut stage.shapes, on(-THICK - 5.0), on(-THICK), 6.5)?);
        let nut = hexagon(on(gap + THICK), &across, 6.8);
        heads.push(raise(&mut stage.shapes, &nut.0, &[crate::draw::polygon(&nut.1)?], 5.5)?);
    }
    stage.show("Bolts", Look::Brass, together(&shanks)?)?;
    stage.show("Heads and nuts", Look::Black, together(&heads)?)?;
    let axes = wires(&mut stage.shapes, &axes, 1.0)?;
    stage.mark("Axes of the holes", axes)
}

/// The holes of the bolts in the coordinates of a flange.
fn spots(bolts: u32) -> impl Iterator<Item = Vec3> {
    (0..bolts).map(move |k| {
        let angle = TAU * (f64::from(k) + 0.5) / f64::from(bolts);
        Vec3::new(angle.cos(), angle.sin(), 0.0) * BOLTS
    })
}

/// A flange that stands on a plane, drilled along the axes square to it.
fn disc(stage: &mut Stage, on: &Frame, bolts: u32) -> Result<Body> {
    let borders = [circle(Vec3::ZERO, FLANGE), round_hole(Vec3::ZERO, PIPE)];
    let plain = raise(&mut stage.shapes, on, &borders, THICK)?;
    let faces = topology(&stage.shapes, &plain)?;
    let axes: Vec<Axis> =
        spots(bolts).map(|spot| Axis { origin: on.point(spot) + on.z * THICK, direction: -on.z }).collect();
    hole(&mut stage.shapes, &plain, &faces, &axes, &Hole::new(7.5, Depth::Through))
}

/// A nut: the plane it stands on and its six corners there.
fn hexagon(at: Vec3, like: &Frame, radius: f64) -> (Frame, Vec<Vec3>) {
    let corners = (0..6).map(|k| f64::from(k) * TAU / 6.0).map(|a| Vec3::new(a.cos(), a.sin(), 0.0) * radius);
    (Frame { origin: at, ..*like }, corners.collect())
}

/// A straight piece along x, a bend upwards and a straight piece in the new direction.
fn path(bend: f64) -> Result<Vec<Segment>> {
    let centre = Vec3::new(FIRST, 0.0, BEND);
    // The circle lies in the upright plane, and its angle 0 points down.
    let frame = Frame { origin: centre, x: -Vec3::Z, y: Vec3::X, z: -Vec3::Y };
    let turn = Segment { curve: Curve::Circle { frame, radius: BEND }, start: 0.0, end: bend };
    let way = Vec3::new(bend.cos(), 0.0, bend.sin());
    let end = turn.end_point();
    Ok(vec![line(Vec3::ZERO, Vec3::X * FIRST)?, turn, line(end, end + way * LAST)?])
}

fn length(piece: &Segment) -> f64 {
    let speed = piece.curve.derivatives(piece.start)[1].length();
    (piece.end - piece.start).abs() * speed
}

/// The path cut at a distance: what comes before, what comes after, the point there and the direction.
fn parted(path: &[Segment], distance: f64) -> (Vec<Segment>, Vec<Segment>, Vec3, Vec3) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let (mut left, mut point, mut way) = (distance, Vec3::ZERO, Vec3::X);
    for piece in path {
        let long = length(piece);
        if left <= 0.0 {
            after.push(piece.clone());
        } else if left < long - 1e-6 {
            let t = piece.start + (piece.end - piece.start) * (left / long);
            before.push(Segment { end: t, ..piece.clone() });
            after.push(Segment { start: t, ..piece.clone() });
            (point, way) = (piece.curve.point(t), piece.curve.derivatives(t)[1]);
        } else {
            before.push(piece.clone());
            (point, way) = (piece.end_point(), piece.curve.derivatives(piece.end)[1]);
        }
        left -= long;
    }
    (before, after, point, way.unit().unwrap_or(Vec3::X))
}

fn tube(stage: &mut Stage, path: &[Segment]) -> Result<Body> {
    let step = Pipe {
        path,
        section: PipeSection::Round,
        size: 2.0 * PIPE,
        wall: Some(WALL),
        corners: PathCorners::Cut,
        part: 1.0,
    };
    pipe(&mut stage.shapes, &step)
}
