// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A crank, a plate and a rocker on a stand: the solver finds where they are, and the pen on the plate draws a loop.

use super::{bar, card, farthest, flat, pin, space, upright};
use crate::draw::{border, dots, line, raise, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values, draw};
use echoes_kernel::{
    Error, Result, Vec2, Vec3,
    sketch::{
        self,
        solver::{Along, Size, Sketch},
    },
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "four_bar",
    name: "Linkage with a pen",
    about: "A short crank turns all the way round and swings a rocker through a plate that carries a pen. Only the \
            lengths of the bars and the angle of the crank are given to the solver, and it finds every joint from a \
            rough drawing. The dots are the loop that the pen draws.",
    look_at: "The card behind shows the rough drawing in orange: compare it with the finished bars. Turn the crank and \
              the pen moves along the dots. Longer bars change the loop.",
    variants: &[
        "points move as little as possible until all rules hold",
        "says what is free, said twice or contradictory",
    ],
    settings: &[
        Setting::angle("turn", "Angle of the crank", 65.0, 20.0, 160.0),
        Setting::length("crank", "Length of the crank", 20.0, 16.0, 22.0),
        Setting::length("plate", "Length of the plate between its joints", 55.0, 50.0, 60.0),
        Setting::length("rocker", "Length of the rocker", 42.0, 36.0, 46.0),
    ],
    build,
};

/// The distance between the two bearings of the stand.
const GROUND: f64 = 60.0;
/// How far the pen sits from the middle of the plate.
const ASIDE: f64 = 20.0;

/// The places of the four joints and the pen, in this order: the two bearings, crank end, rocker end, pen.
struct Linkage {
    sketch: Sketch,
    joints: [usize; 5],
}

/// The rough drawing: the four bars as lines, none of them of its right length.
fn rough() -> Linkage {
    let mut sketch = Sketch::default();
    let joints = [
        sketch.fixed_point(0.0, 0.0),
        sketch.fixed_point(GROUND, 0.0),
        sketch.point(3.0, 27.0),
        sketch.point(73.0, 29.0),
        sketch.point(26.0, 55.0),
    ];
    let [a, d, b, c, e] = joints;
    for (from, to) in [(a, d), (a, b), (b, c), (c, d), (b, e), (c, e)] {
        sketch.line(from, to);
    }
    Linkage { sketch, joints }
}

/// The lengths that hold the plate and the rocker.
fn lengths(linkage: &mut Linkage, plate: f64, rocker: f64) {
    let [_, d, b, c, e] = linkage.joints;
    let side = (plate / 2.0).hypot(ASIDE);
    for (from, to, value) in [(b, c, plate), (c, d, rocker), (b, e, side), (c, e, side)] {
        linkage.sketch.dimension(Size::Distance { from, to, along: Along::Aligned }, value);
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, crank) = (values.angle("turn")?, values.number("crank")?);
    let (plate, rocker) = (values.number("plate")?, values.number("rocker")?);

    stage.step(
        "Rough drawing",
        "Four joints and a pen point, drawn by eye with wrong lengths. Only the bearings stand still.",
    );
    let drawn = rough();
    let mut solved = rough();
    card(stage, &drawn.sketch, [Vec2::new(-22.0, -10.0), Vec2::new(90.0, 68.0)], [0.0, 62.0], 34.0)?;

    stage.step(
        "Solve",
        format!(
            "The crank is {crank} mm, the plate {plate} mm, the rocker {rocker} mm, and the crank stands at its angle."
        ),
    );
    let [a, d, b, c, e] = solved.joints;
    solved.sketch.dimension(Size::Distance { from: a, to: b, along: Along::Aligned }, crank);
    solved.sketch.dimension(Size::AngleAt { corner: a, from: d, to: b }, turn);
    lengths(&mut solved, plate, rocker);
    let state = solved.sketch.solve()?;
    let at = |point: usize| solved.sketch.points[point].at;
    let across = (GROUND * GROUND + crank * crank - 2.0 * GROUND * crank * turn.cos()).sqrt();
    let swing = (crank * turn.sin()).atan2(GROUND - crank * turn.cos())
        + ((rocker * rocker + across * across - plate * plate) / (2.0 * rocker * across)).acos();
    let (to_left, to_end) = (at(a) - at(d), at(c) - at(d));
    let measured = to_left.cross(to_end).abs().atan2(to_left.dot(to_end));
    stage.proof("Diagonal from the crank end to the rocker bearing", (at(b) - at(d)).length(), "mm", across);
    stage.proof("Angle of the rocker at its bearing", measured.to_degrees(), "deg", swing.to_degrees());
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);
    stage.proof("Rules said twice", state.repeated.len() as f64, "", 0.0);
    stage.note("Farthest a point went from the drawing", farthest(&drawn.sketch, &solved.sketch), "mm");

    stage.step("Stand", "A board with two bearings, on a foot.");
    let holes = [a, d].map(|p| round_hole(flat(at(p)), 2.3));
    let mut outline = vec![rounded_rectangle(flat(Vec2::new(-13.0, -15.0)), flat(Vec2::new(73.0, 10.0)), 9.0)?];
    outline.extend(holes);
    let board = raise(&mut stage.shapes, &upright(0.0), &outline, 3.0)?;
    stage.show("Board", Look::Wood, board)?;
    let foot = draw::block(&mut stage.shapes, Vec3::new(-20.0, -16.0, -21.0), Vec3::new(80.0, 9.0, -15.5))?;
    stage.show("Foot", Look::Black, foot)?;

    stage.step("Bars", "Each bar in its own layer, so that none hits another in a full turn.");
    let parts = [("Crank", Look::Red, a, b, -4.0), ("Rocker", Look::Blue, d, c, -12.0)];
    for (name, look, from, to, depth) in parts {
        let outline = bar(at(from), at(to), 4.5, 2.3)?;
        let body = raise(&mut stage.shapes, &upright(depth), &outline, 3.0)?;
        stage.show(name, look, body)?;
    }
    let corners = [b, c, e].map(|p| flat(at(p)));
    let mut outline = vec![rounded_triangle(corners, 5.0)?];
    outline.extend(corners.map(|p| round_hole(p, 2.3)));
    let body = raise(&mut stage.shapes, &upright(-8.0), &outline, 3.0)?;
    stage.show("Plate", Look::Aluminium, body)?;

    stage.step("Pins", "Pins with flat heads hold the joints.");
    let pins = [("Crank bearing", a, 0.0, -7.0), ("Crank joint", b, -4.0, -11.0), ("Rocker joint", c, -8.0, -15.0)];
    for (name, point, back, front) in pins {
        let body = pin(stage, at(point), back, front, 2.0)?;
        stage.show(name, Look::Steel, body)?;
    }
    let body = pin(stage, at(d), 0.0, -15.0, 2.0)?;
    stage.show("Rocker bearing", Look::Steel, body)?;
    let pen = pin(stage, at(e), -8.0, -16.0, 2.0)?;
    stage.show("Pen", Look::Red, pen)?;

    stage.step(
        "Loop of the pen",
        "The same solver runs for a whole turn of the crank; each dot is where the pen is then.",
    );
    let path = loop_of_pen(crank, plate, rocker, &solved)?;
    let balls: Vec<Vec3> = path.iter().map(|&p| space(p, -17.0)).collect();
    let beads = dots(&mut stage.shapes, &balls, 1.3)?;
    stage.mark("Loop of the pen", beads)?;
    let closed = path.iter().zip(path.iter().cycle().skip(1)).map(|(from, to)| (*to - *from).length()).sum::<f64>();
    stage.note("Length of the loop of the pen", closed, "mm");
    Ok(())
}

/// A triangle whose corners are rounded about the three joints: the sides lie so far outside, with an arc around each.
fn rounded_triangle([a, b, c]: [Vec3; 3], radius: f64) -> Result<sketch::Border> {
    let turns = (b - a).cross(c - a).z;
    let corners = if turns > 0.0 { [a, b, c] } else { [a, c, b] };
    let out = |from: Vec3, to: Vec3| {
        let way = (to - from).unit().unwrap_or(Vec3::X);
        Vec3::new(way.y, -way.x, 0.0)
    };
    let mut pieces = Vec::new();
    for i in 0..3 {
        let [from, to, next] = [0, 1, 2].map(|k| corners[(i + k) % 3]);
        let (before, after) = (out(from, to), out(to, next));
        pieces.push(line(from + before * radius, to + before * radius)?);
        let begin = before.y.atan2(before.x);
        let sweep = (after.y.atan2(after.x) - begin).rem_euclid(TAU);
        pieces.push(draw::arc(to, radius, begin, begin + sweep));
    }
    Ok(border(pieces))
}

/// Where the pen is for 32 places of the crank: the crank end is fixed there, and the solver finds the rest, starting
/// from the place before.
fn loop_of_pen(crank: f64, plate: f64, rocker: f64, solved: &Linkage) -> Result<Vec<Vec2>> {
    const STEPS: u32 = 32;
    let turn = {
        let at = solved.sketch.points[solved.joints[2]].at;
        at.y.atan2(at.x)
    };
    let mut linkage = Linkage { sketch: solved.sketch.clone(), joints: solved.joints };
    linkage.sketch.dimensions.clear();
    lengths(&mut linkage, plate, rocker);
    let [_, _, b, _, e] = linkage.joints;
    linkage.sketch.points[b].fixed = true;
    let mut path = Vec::new();
    for step in 0..STEPS {
        let angle = turn + TAU * f64::from(step) / f64::from(STEPS);
        linkage.sketch.points[b].at = Vec2::new(angle.cos(), angle.sin()) * crank;
        linkage.sketch.solve().map_err(Error::from)?;
        path.push(linkage.sketch.points[e].at);
    }
    Ok(path)
}
