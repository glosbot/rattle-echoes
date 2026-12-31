// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pipe branch whose weld seam follows the edge between the two pipes in space.

use super::SPACE;
use crate::draw::{circle, raise, rod, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join,
    sketch::{Drawing, Model, include_edges, paths},
    solid::{PathCorners, Pipe, PipeSection, pipe},
    surface::Surface,
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "weld_seam",
    name: "Pipe branch with its weld seam",
    about: "A branch pipe meets a main pipe at an angle. The edge between them bends in all directions and lies in no plane. \
            The sketch takes it as it lies in space, without flattening it, and the weld bead is a pipe along that curve.",
    look_at: "The copper bead follows the edge all around the branch. The yellow line above the main pipe is the same curve alone. \
              Look at it from above and from the side: it is a closed curve that is flat from no direction. Change the \
              angle or the branch: the bead follows.",
    variants: &[SPACE],
    settings: &[
        Setting::angle("angle", "Angle between the pipes", 60.0, 50.0, 90.0),
        Setting::length("branch", "Radius of the branch", 27.0, 20.0, 32.0),
        Setting::length("bead", "Width of the weld bead", 8.0, 6.0, 10.0),
    ],
    build,
};

const MAIN: f64 = 42.0;
const WALL: f64 = 4.0;
const HALF: f64 = 130.0;
const LONG: f64 = 125.0;
const FLANGE: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, branch, bead) = (values.angle("angle")?, values.number("branch")?, values.number("bead")?);
    let up = Vec3::new(angle.cos(), 0.0, angle.sin());

    stage.step(
        "Pipes",
        format!("A main pipe of {} mm across and a branch of {} mm, open into each other.", 2.0 * MAIN, 2.0 * branch),
    );
    let shapes = &mut stage.shapes;
    let main = rod(shapes, Vec3::X * -HALF, Vec3::X * HALF, MAIN)?;
    let side = rod(shapes, Vec3::ZERO, up * LONG, branch)?;
    let full = join(shapes, &[&main, &side])?;
    let bores = [
        rod(shapes, Vec3::X * (-HALF - 5.0), Vec3::X * (HALF + 5.0), MAIN - WALL)?,
        rod(shapes, Vec3::ZERO, up * (LONG + 5.0), branch - WALL)?,
    ];
    let mut ends = vec![full.clone()];
    for (centre, out, radius) in
        [(Vec3::X * HALF, Vec3::X, MAIN), (Vec3::X * -HALF, -Vec3::X, MAIN), (up * LONG, up, branch)]
    {
        ends.push(flange(shapes, centre, out, radius)?);
    }
    let whole = join(shapes, &ends.iter().collect::<Vec<_>>())?;
    let whole = cut(shapes, &whole, &bores.iter().collect::<Vec<_>>())?;
    stage.show("Pipes", Look::Steel, whole.clone())?;

    stage.step(
        "Take the edge",
        "The edge between the outer sides of both pipes comes into the sketch as it lies in space.",
    );
    let parts = topology(&stage.shapes, &whole)?;
    let is_outer = |face: &u32| {
        let surface = &stage.shapes.surfaces[parts.faces[*face as usize].surface as usize];
        matches!(surface, Surface::Cylinder { radius, .. } if (radius - MAIN).abs() < 1e-9 || (radius - branch).abs() < 1e-9)
    };
    let seam = (0..).zip(&parts.edges).filter(|(_, edge)| edge.faces.len() == 2 && edge.faces.iter().all(is_outer));
    let seam: Vec<u32> =
        seam.filter(|(_, edge)| matches!(edge.curve.curve, Curve::Spline(_))).map(|(number, _)| number).collect();
    let model = Model { shapes: &stage.shapes, body: &whole, topology: &parts };
    let mut drawing = Drawing::default();
    let drawn = include_edges(&model, &seam, &Frame::WORLD)?.draw(&mut drawing);
    let numbers: Vec<u32> = drawn.curves.iter().map(|piece| piece.shape).collect();
    let path = paths(&drawing, &numbers)?
        .into_iter()
        .next()
        .ok_or_else(|| Error::broken("the pipes have no edge between them"))?;
    let path: Vec<Segment> = path.into_iter().map(|(_, piece)| piece).collect();
    let length = path.iter().map(Segment::length).sum();
    stage.proof("Length of the seam", length, "mm", seam_length(angle, branch));

    stage.step("Weld bead", format!("A round bead of {bead} mm along the edge; what lies in the pipes goes away."));
    let round =
        Pipe { path: &path, section: PipeSection::Round, size: bead, wall: None, corners: PathCorners::Cut, part: 1.0 };
    let weld = pipe(&mut stage.shapes, &round)?;
    let weld = cut(&stage.shapes, &weld, &[&full])?;
    stage.show("Weld bead", Look::Copper, weld)?;

    stage.step("The curve alone", "The same curve once more, moved up and aside.");
    let aside = echoes_kernel::Matrix { origin: Vec3::new(-88.0, 0.0, 45.0), ..echoes_kernel::Matrix::IDENTITY };
    let moved =
        path.iter().map(|piece| piece.moved(&aside).ok_or_else(|| Error::broken("a curve that cannot be moved")));
    let line = wires(&mut stage.shapes, &moved.collect::<Result<Vec<_>>>()?, 1.6)?;
    stage.show("Curve of the edge", Look::Yellow, line)
}

/// A flange that ends flush with a pipe, with six holes for screws.
fn flange(shapes: &mut Shapes, centre: Vec3, out: Vec3, radius: f64) -> Result<Body> {
    let place = Frame::new(centre - out * FLANGE, out, Vec3::Y).ok_or_else(|| Error::broken("the end of a pipe"))?;
    let mut borders = vec![circle(Vec3::ZERO, radius + 20.0)];
    borders.extend((0..6).map(|i| {
        let angle = TAU * (f64::from(i) + 0.5) / 6.0;
        round_hole(Vec3::new(angle.cos(), angle.sin(), 0.0) * (radius + 11.0), 4.5)
    }));
    raise(shapes, &place, &borders, FLANGE)
}

/// The length of the curve in which a slanted cylinder meets a level one, from the equations of both in many small steps.
fn seam_length(angle: f64, branch: f64) -> f64 {
    let steps = 20_000;
    let point = |i: i32| {
        let turn = TAU * f64::from(i) / f64::from(steps);
        let (across, beside) = (branch * turn.sin(), branch * turn.cos());
        let z = (MAIN * MAIN - across * across).sqrt();
        // Along the branch to the height z, beside its axis in the plane of both axes
        let along = (z + beside * angle.cos()) / angle.sin();
        Vec3::new(along * angle.cos() + beside * angle.sin(), across, z)
    };
    (0..steps).map(|i| (point(i + 1) - point(i)).length()).sum()
}
