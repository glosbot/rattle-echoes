// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A feed chute made from a closed tapered duct by ripping it open: a whole face, an edge and a slit.

use crate::draw::{at, block, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3, cut, measure, moved,
    sheet_metal::{rip_between, rip_edge, rip_face},
    solid::{Extrude, extrude, sphere},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "feed_chute",
    name: "Feed chute ripped from a duct",
    about: "A tapered duct with thin walls is ripped open: the whole top face is taken off to make a trough, a seam along \
            one lower edge lets the sheet be unrolled, and a slit across the floor lets fine dust fall through.",
    look_at: "Switch on the closed duct to see what there was before. Change the width of the gap to see the seam and the \
              slit grow, and the taper to see the rips follow the sloping walls.",
    variants: &["rip along an edge, a face or between two points"],
    settings: &[
        Setting::length("gap", "Width of the rips", 4.0, 2.0, 6.0),
        Setting::length("thickness", "Thickness of the walls", 2.0, 1.0, 3.0),
        Setting::angle("taper", "Taper of the walls", 5.0, 0.0, 6.0),
        Setting::angle("slope", "Slope of the chute", 18.0, 10.0, 30.0),
    ],
    build,
};

/// Length of the chute and half its width and height at the high end.
const LENGTH: f64 = 180.0;
const HALF: [f64; 2] = [50.0, 27.0];
/// Where the slit lies, from the high end.
const SLIT: f64 = 130.0;

/// A tapered bar with a rectangular section along x, from x = `from` to x = `to`.
fn bar(stage: &mut Stage, half: [f64; 2], taper: f64, from: f64, to: f64) -> Result<Body> {
    let place = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let outline = rectangle(at(-half[0], -half[1]), at(half[0], half[1]))?;
    let step = Extrude { place, borders: &[outline], start: from, end: to, taper: [taper, -taper], solid: true };
    extrude(&mut stage.shapes, &step)
}

/// The face whose centre lies furthest in this direction.
fn face(stage: &Stage, body: &Body, way: Vec3) -> Result<u32> {
    let faces = topology(&stage.shapes, body)?.faces;
    let best = (0..faces.len()).max_by(|a, b| faces[*a].centre.dot(way).total_cmp(&faces[*b].centre.dot(way)));
    Ok(best.unwrap_or(0) as u32)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (gap, t) = (values.number("gap")?, values.number("thickness")?);
    let (taper, slope) = (values.angle("taper")?, values.angle("slope")?);
    let inner = [HALF[0] - t / taper.cos(), HALF[1] - t / taper.cos()];

    stage.step("Duct", "A closed duct of thin walls that narrows towards its lower end.");
    let outer = bar(stage, HALF, taper, 0.0, LENGTH)?;
    // The hole goes beyond both ends, on the same slope
    let hole = bar(stage, inner, taper, -2.0, LENGTH + 2.0)?;
    let duct = cut(&stage.shapes, &outer, &[&hole])?;

    stage.step("Rip a face", "The whole top wall goes; the side walls stay with their corners, and a trough is left.");
    let top = face(stage, &duct, Vec3::Z)?;
    let trough = rip_face(&mut stage.shapes, &duct, top, t)?;

    stage.step("Rip an edge", "A seam along one lower edge: the floor stays whole, the wall ends before the corner.");
    let edges = topology(&stage.shapes, &trough)?.edges;
    let low = |i: &usize| (edges[*i].curve.start_point() + edges[*i].curve.end_point()).dot(Vec3::new(0.0, 1.0, 1.0));
    let seam = (0..edges.len()).min_by(|a, b| low(a).total_cmp(&low(b))).unwrap_or(0);
    let floor = face(stage, &trough, -Vec3::Z)?;
    let ripped = rip_edge(&mut stage.shapes, &trough, seam as u32, floor, t, gap)?;

    stage.step("Rip between two points", "A slit across the floor near the lower end, so that dust drops out.");
    let z = -(HALF[1] - SLIT * taper.tan());
    let reach = HALF[0] - SLIT * taper.tan() - t - 8.0;
    let ends = [Vec3::new(SLIT, -reach, z), Vec3::new(SLIT, reach, z)];
    let floor = face(stage, &ripped, -Vec3::Z)?;
    let chute = rip_between(&mut stage.shapes, &ripped, floor, ends, t, gap)?;
    let gone = measure(&stage.shapes, &ripped)?.volume - measure(&stage.shapes, &chute)?.volume;
    stage.proof("Material of the slit", gone, "mm³", gap * t * 2.0 * reach);

    // Turned towards the front and tilted, so that the lower end points down and one looks into the trough
    let (sin, cos) = slope.sin_cos();
    let turned = Matrix {
        x: Vec3::new(0.0, -cos, -sin),
        y: Vec3::X,
        z: Vec3::new(0.0, -sin, cos),
        origin: Vec3::new(0.0, LENGTH * cos / 2.0, LENGTH * sin + 45.0),
    };
    let before = moved(&mut stage.shapes, &duct, &turned)?;
    stage.before("Closed duct", before)?;
    let chute = moved(&mut stage.shapes, &chute, &turned)?;
    stage.show("Chute", Look::Steel, chute)?;

    stage.step("Stand and grain", "Two posts carry the chute, and grain slides down on its floor.");
    for (name, x) in [("High post", 25.0), ("Low post", LENGTH - 25.0)] {
        // Below the floor of the chute, with room for its slope over the width of the post
        let under = turned.point(Vec3::new(x, 0.0, -(HALF[1] - x * taper.tan())));
        let top = under.z - 6.0 * (slope + taper).tan() - 1.0;
        let (low, high) = (Vec3::new(-22.0, under.y - 6.0, 0.0), Vec3::new(22.0, under.y + 6.0, top));
        let post = block(&mut stage.shapes, low, high)?;
        stage.show(name, Look::Black, post)?;
    }
    for (number, (x, y)) in [
        (14.0, -22.0),
        (20.0, 8.0),
        (38.0, -6.0),
        (46.0, 22.0),
        (62.0, 6.0),
        (70.0, -18.0),
        (92.0, -2.0),
        (108.0, 14.0),
    ]
    .into_iter()
    .enumerate()
    {
        let radius = 6.0;
        let z = -(HALF[1] - x * taper.tan()) + t / taper.cos() + radius / taper.cos() + 0.1;
        let grain = sphere(&mut stage.shapes, turned.point(Vec3::new(x, y, z)), radius)?;
        stage.show(format!("Grain {}", number + 1), Look::Yellow, grain)?;
    }
    Ok(())
}
