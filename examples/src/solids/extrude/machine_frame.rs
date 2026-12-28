// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One profile, pushed to length four times: rails that end at a mitre, and a brace that finds both its ends itself.

use super::{PLAIN, up};
use crate::draw::{arrow, at, border, line, polygon, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::Segment,
    cut, measure,
    sketch::Border,
    solid::{Extrusion, Until, extrusion},
    surface::Surface,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "machine_frame",
    name: "Corner of a machine frame",
    about: "Rails with slots for screws, as machines and work benches are built from. All four parts are the same \
            outline, pushed to another length. The two rails on the floor stop at the plane of their mitre, and the \
            brace is pushed from its middle to both sides until it meets the rail below and the post.",
    look_at: "The orange outline in front of the long rail is what was pushed. Change the corner or the slope of the \
              brace: the ends stay flat on their neighbours, because they are planes to stop at and not lengths.",
    variants: &[
        "to one side",
        "to two sides, or symmetric",
        "outline of lines",
        "outline with arcs or circles",
        "up to a flat face or plane, through everything",
    ],
    settings: &[
        Setting::angle("corner", "Angle of the corner", 90.0, 60.0, 130.0),
        Setting::angle("slope", "Slope of the brace", 45.0, 40.0, 60.0),
        Setting::length("slot", "Width of the slots", 8.0, 5.0, 12.0),
        Setting::length("height", "Height of the post", 230.0, 180.0, 300.0),
    ],
    build,
};

/// Half the width of the profile, and the radius of its corners.
const HALF: f64 = 20.0;
const ROUND: f64 = 4.0;
/// The lengths of the rails on the floor, from the corner to their free ends.
const LONG: f64 = 280.0;
const SHORT: f64 = 190.0;
/// Where the axis of the post stands on the long rail, and where that of the brace meets the side of the post.
const POST: f64 = 60.0;
const BRACE: f64 = 120.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (corner, slope) = (values.angle("corner")?, values.angle("slope")?);
    let (outline, size) = profile(values.number("slot")?)?;
    let areas = [outline];
    let rail = Extrusion { areas: &areas, ..PLAIN };

    stage.step("Outline", "One closed outline, 40 x 40 mm, with four slots, a round hole and four square ones. It floats in front of the long rail.");
    let end = facing(Vec3::X * LONG, -Vec3::X)?;
    let ahead = Frame { origin: end.origin + Vec3::X * 45.0, ..end };
    let seen: Vec<Segment> =
        areas[0].iter().flatten().map(|(_, piece)| placed(piece, &ahead)).collect::<Result<_>>()?;
    let seen = wires(&mut stage.shapes, &seen, 1.4)?;
    stage.mark("Outline", seen)?;
    let way = arrow(&mut stage.shapes, ahead.origin + Vec3::X * -5.0, end.origin + Vec3::X * 6.0, 2.0)?;
    stage.mark("Direction", way)?;

    stage.step(
        "Rails",
        "Both begin at their free ends and stop at the plane that halves the corner, so they fit without a gap.",
    );
    let (sin, cos) = corner.sin_cos();
    let short = Vec3::new(cos, -sin, 0.0);
    let (half_sin, half_cos) = (corner / 2.0).sin_cos();
    let mitre = plane(Vec3::ZERO, Vec3::new(half_sin, half_cos, 0.0))?;
    let ends = [None, Some(Until::Surface { surface: &mitre, beyond: 0.0 })];
    let first = extrusion(&mut stage.shapes, &Extrusion { place: end, ends, ..rail })?;
    let second = extrusion(&mut stage.shapes, &Extrusion { place: facing(short * SHORT, -short)?, ends, ..rail })?;
    // The outline is the same on both sides of its middle, so a slanted end takes nothing away from the volume.
    stage.proof("Volume of the long rail", volume(&stage.shapes, &first)?, "mm³", size * LONG);
    stage.proof("Volume of the short rail", volume(&stage.shapes, &second)?, "mm³", size * SHORT);
    stage.show("Long rail", Look::Aluminium, first)?;
    stage.show("Short rail", Look::Aluminium, second)?;

    let height = values.number("height")?;
    stage.step(
        "Post",
        format!(
            "The same outline from the top of the long rail, {height} mm up. Its end is square, so a length is enough."
        ),
    );
    let foot = Vec3::new(POST, 0.0, HALF);
    let post = extrusion(&mut stage.shapes, &Extrusion { place: facing(foot, Vec3::Z)?, ends: up(height), ..rail })?;
    stage.before("Post without holes", post.clone())?;

    stage.step(
        "Holes in the post",
        "Three circles pushed through everything: nobody has to know how thick the post is.",
    );
    let holes = [40.0, 85.0, 130.0].map(|down| vec![crate::draw::circle(at(0.0, height - down), 4.0)]);
    let side =
        Frame::new(Vec3::new(POST, -HALF - 1.0, HALF), Vec3::Y, -Vec3::X).ok_or_else(|| Error::broken("a side"))?;
    let through = [None, Some(Until::Through { bodies: &[&post] })];
    let drill = extrusion(&mut stage.shapes, &Extrusion { place: side, areas: &holes, ends: through, ..PLAIN })?;
    stage.tool("What the circles take away", drill.clone())?;
    let post = cut(&stage.shapes, &post, &[&drill])?;
    stage.show("Post", Look::Aluminium, post)?;

    stage.step(
        "Brace",
        "Its outline stands in the middle and is pushed to both sides, down to the rail and up to the post.",
    );
    let along = Vec3::new(-slope.cos(), 0.0, slope.sin());
    let top = Vec3::new(POST + HALF, 0.0, BRACE + HALF);
    let length = BRACE / slope.sin();
    let ground = plane(Vec3::Z * HALF, Vec3::Z)?;
    let wall = plane(Vec3::X * (POST + HALF), Vec3::X)?;
    let stop = |surface| Some(Until::Surface { surface, beyond: 0.0 });
    let ends = [stop(&ground), stop(&wall)];
    let middle = facing(top - along * (length / 2.0), along)?;
    let brace = extrusion(&mut stage.shapes, &Extrusion { place: middle, ends, ..rail })?;
    stage.proof("Volume of the brace", volume(&stage.shapes, &brace)?, "mm³", size * length);
    stage.show("Brace", Look::Blue, brace)
}

/// The outline of the rail with its five holes, and how large its area is.
fn profile(slot: f64) -> Result<(Vec<Border>, f64)> {
    // One side from corner to corner: a slot that is wider inside, so that the head of a screw holds in it.
    let s = slot / 2.0;
    let side = [
        (20.0, -s),
        (15.5, -s),
        (15.5, -10.0),
        (13.0, -10.0),
        (8.0, -5.0),
        (8.0, 5.0),
        (13.0, 10.0),
        (15.5, 10.0),
        (15.5, s),
        (20.0, s),
    ];
    let (mut pieces, mut corners) = (Vec::new(), Vec::new());
    let turned = |x: f64, y: f64, quarter: i32| match quarter {
        0 => at(x, y),
        1 => at(-y, x),
        2 => at(-x, -y),
        _ => at(y, -x),
    };
    for quarter in 0..4 {
        let mut points = vec![turned(HALF, ROUND - HALF, quarter)];
        points.extend(side.map(|(x, y)| turned(x, y, quarter)));
        points.push(turned(HALF, HALF - ROUND, quarter));
        for two in points.windows(2) {
            pieces.push(line(two[0], two[1])?);
        }
        let start = f64::from(quarter) * FRAC_PI_2;
        let centre = turned(HALF - ROUND, HALF - ROUND, quarter);
        pieces.push(crate::draw::arc(centre, ROUND, start, start + FRAC_PI_2));
        corners.extend(side.map(|(x, y)| turned(x, y, quarter)));
        corners.push(turned(HALF, HALF, quarter));
    }
    let twice: f64 = corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum();
    let mut borders = vec![border(pieces), round_hole(Vec3::ZERO, 3.4)];
    for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let (low, high) = (13.0, 17.0);
        let mut square = [at(low * x, low * y), at(low * x, high * y), at(high * x, high * y), at(high * x, low * y)];
        if x * y < 0.0 {
            square.reverse();
        }
        borders.push(polygon(&square)?);
    }
    let size = twice / 2.0 - (4.0 - PI) * ROUND * ROUND - PI * 3.4 * 3.4 - 4.0 * 16.0;
    Ok((borders, size))
}

/// The plane of an outline that is pushed this way. Its sides are level.
fn facing(origin: Vec3, way: Vec3) -> Result<Frame> {
    let level = if way.x.abs() + way.y.abs() < 1e-9 { Vec3::X } else { Vec3::Z.cross(way) };
    Frame::new(origin, way, level).ok_or_else(|| Error::argument("a way without length"))
}

fn plane(origin: Vec3, normal: Vec3) -> Result<Surface> {
    let frame = Frame::around(origin, normal).ok_or_else(|| Error::argument("a plane without a normal"))?;
    Ok(Surface::Plane { frame })
}

/// A piece of the outline where it lies in space.
fn placed(piece: &Segment, place: &Frame) -> Result<Segment> {
    let space = echoes_kernel::Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
    piece.moved(&space).ok_or_else(|| Error::broken("an outline that cannot be moved"))
}

fn volume(shapes: &Shapes, body: &Body) -> Result<f64> {
    Ok(measure(shapes, body)?.volume)
}
