// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Solving.

mod four_bar;
mod roof_truss;
mod scissor_lift;

use crate::draw::{arc, line, polygon, round_hole, wires};
use crate::{Example, Look, Stage, draw};
use echoes_kernel::{
    Frame, Result, Vec2, Vec3,
    curve::Segment,
    sketch::{
        Border,
        solver::{Shape, Sketch},
    },
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const ABOUT: &str = "Takes a rough drawing and rules for it, and moves the points as little as possible \
                                until all rules hold. It also says what can still move, what is said twice and what \
                                contradicts.";

pub(super) const EXAMPLES: &[Example] = &[four_bar::EXAMPLE, scissor_lift::EXAMPLE, roof_truss::EXAMPLE];

/// An upright plane at this depth: a drawing on it is seen from the front, x to the right and y upwards.
fn upright(depth: f64) -> Frame {
    Frame { origin: Vec3::new(0.0, depth, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// The place in space of a point of a drawing on an upright plane.
fn space(at: Vec2, depth: f64) -> Vec3 {
    Vec3::new(at.x, depth, at.y)
}

fn flat(at: Vec2) -> Vec3 {
    Vec3::new(at.x, at.y, 0.0)
}

/// All straight lines of a sketch as they are now.
fn lines(sketch: &Sketch) -> Result<Vec<Segment>> {
    let straight = sketch.curves.iter().filter_map(|curve| match curve.shape {
        Shape::Line { start, end } => Some(line(flat(sketch.points[start].at), flat(sketch.points[end].at))),
        _ => None,
    });
    straight.collect()
}

/// The farthest that any point went from where it was drawn.
fn farthest(before: &Sketch, after: &Sketch) -> f64 {
    let ways = before.points.iter().zip(&after.points).map(|(a, b)| (b.at - a.at).length());
    ways.fold(0.0, f64::max)
}

/// The rough drawing as a card that stands behind and above the part, with its lines as red wires, and the same lines
/// hidden at the place where they were drawn. The corners of the card are in the coordinates of the drawing, and it is
/// moved by so much to the side and upwards.
fn card(stage: &mut Stage, rough: &Sketch, [low, high]: [Vec2; 2], [side, lift]: [f64; 2], depth: f64) -> Result<()> {
    let drawn = lines(rough)?;
    let border = draw::rounded_rectangle(flat(low), flat(high), 4.0)?;
    let paper = Frame { origin: Vec3::new(side, depth, lift), ..upright(0.0) };
    let paper = draw::raise(&mut stage.shapes, &paper, &[border], -1.5)?;
    stage.show("Card with the rough drawing", Look::White, paper)?;
    let place =
        echoes_kernel::Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(side, depth - 0.7, lift) };
    let lifted: Vec<Segment> = drawn.iter().filter_map(|piece| piece.moved(&place)).collect();
    let red = wires(&mut stage.shapes, &lifted, 1.0)?;
    stage.mark("Lines as they were drawn", red)?;
    let place = echoes_kernel::Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(0.0, 17.0, 0.0) };
    let here: Vec<Segment> = drawn.iter().filter_map(|piece| piece.moved(&place)).collect();
    let here = wires(&mut stage.shapes, &here, 0.8)?;
    stage.before("Rough drawing behind the solved part", here)
}

/// The outline of a flat bar with round ends about two places, with a round hole at each.
fn bar(from: Vec2, to: Vec2, half: f64, hole: f64) -> Result<Vec<Border>> {
    let way = to - from;
    let turn = way.y.atan2(way.x);
    let across = Vec2::new(-turn.sin(), turn.cos()) * half;
    let outline = draw::border([
        line(flat(from - across), flat(to - across))?,
        arc(flat(to), half, turn - FRAC_PI_2, turn + FRAC_PI_2),
        line(flat(to + across), flat(from + across))?,
        arc(flat(from), half, turn + FRAC_PI_2, turn + FRAC_PI_2 + PI),
    ]);
    Ok(vec![outline, round_hole(flat(from), hole), round_hole(flat(to), hole)])
}

/// A pin along the depth with a flat head at the front, from the back to the front face of the last bar it goes through.
fn pin(stage: &mut Stage, at: Vec2, back: f64, front: f64, radius: f64) -> Result<echoes_kernel::Body> {
    let shaft = draw::rod(&mut stage.shapes, space(at, back), space(at, front - 0.1), radius)?;
    let head = draw::rod(&mut stage.shapes, space(at, front - 0.1), space(at, front - 0.9), radius + 1.2)?;
    echoes_kernel::join(&stage.shapes, &[&shaft, &head])
}

/// The corners moved by the same distance to each side of a triangle: inwards when it is above 0.
fn inset([a, b, c]: [Vec2; 3], distance: f64) -> [Vec2; 3] {
    let turn = if (b - a).cross(c - a) > 0.0 { 1.0 } else { -1.0 };
    let inward = |from: Vec2, to: Vec2| {
        let way = (to - from) * (1.0 / (to - from).length());
        Vec2::new(-way.y, way.x) * turn
    };
    let corner = |before: Vec2, here: Vec2, after: Vec2| {
        let (m, n) = (inward(before, here), inward(here, after));
        here + (m + n) * (distance / (1.0 + m.dot(n)))
    };
    [corner(c, a, b), corner(a, b, c), corner(b, c, a)]
}

/// The outline of a triangle, clockwise for a hole and counter-clockwise for the outside.
fn triangle(mut corners: [Vec2; 3], hole: bool) -> Result<Border> {
    let turns = (corners[1] - corners[0]).cross(corners[2] - corners[0]) > 0.0;
    if turns == hole {
        corners.swap(1, 2);
    }
    polygon(&corners.map(flat))
}
