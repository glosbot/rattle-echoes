// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A scissor lift whose arms the solver places. Without a height it can still move, and arrows show how.

use super::{bar, card, farthest, flat, space, upright};
use crate::draw::{arrow, block, circle, raise, rectangle, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec2, Vec3,
    sketch::solver::{Along, Constraint, Movement, Size, Sketch},
};

pub(super) const EXAMPLE: Example = Example {
    key: "scissor_lift",
    name: "Scissor lift",
    about: "Two scissor frames carry a platform. The rules say that all arms are equally long and cross at their \
            middles, but they do not say how high the lift is. The solver reports the one direction that is free \
            and what is said twice, and it moves the rough drawing as little as possible.",
    look_at: "Switch the height off: orange arrows show how each joint can still move, and the lift takes the height \
              of the rough drawing on the card. Say that the platform is level once more and the solver reports it.",
    variants: &[
        "points move as little as possible until all rules hold",
        "says what is free, said twice or contradictory",
    ],
    settings: &[
        Setting::count("stages", "Crosses above each other", 2, 1, 3),
        Setting::length("arm", "Length of an arm", 45.0, 40.0, 50.0),
        Setting::length("rise", "Height of one cross", 24.0, 16.0, 34.0),
        Setting::switch("height", "The drawing gives the height", true),
        Setting::switch("level", "The drawing says that the platform is level", false),
    ],
    build,
};

struct Lift {
    sketch: Sketch,
    /// The pivots on the fixed side and on the rolling side, from the bottom up, and the middle of each cross.
    left: Vec<usize>,
    right: Vec<usize>,
    middle: Vec<usize>,
}

/// The lift as drawn by eye: crooked, with arms of many lengths.
fn rough(stages: u32) -> Lift {
    let mut sketch = Sketch::default();
    let mut left = vec![sketch.fixed_point(0.0, 0.0)];
    let mut right = vec![sketch.point(33.0, 3.5)];
    let mut middle = Vec::new();
    for level in 1..=stages {
        let (l, y) = (f64::from(level), 21.0 * f64::from(level));
        left.push(sketch.point(2.5 * l - 4.0, y + 1.5));
        right.push(sketch.point(31.0 + 3.0 * l, y - 2.0));
        middle.push(sketch.point(17.0 - l, y - 8.0));
    }
    for i in 0..stages as usize {
        sketch.line(left[i], right[i + 1]);
        sketch.line(right[i], left[i + 1]);
    }
    for (l, r) in [(left[0], right[0]), (left[stages as usize], right[stages as usize])] {
        sketch.line(l, r);
    }
    Lift { sketch, left, right, middle }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (stages, arm, rise) = (values.count("stages")?, values.number("arm")?, values.number("rise")?);
    let (given, level) = (values.is_on("height")?, values.is_on("level")?);
    let n = stages as usize;

    stage.step(
        "Rough drawing",
        "The arms of the crosses as lines, drawn by eye. Only the lower fixed joint stands still.",
    );
    let drawn = rough(stages);
    let mut lift = rough(stages);
    let tall = 21.0 * f64::from(stages);
    card(stage, &drawn.sketch, [Vec2::new(-10.0, -10.0), Vec2::new(46.0, tall + 10.0)], [-80.0, 12.0], 28.0)?;

    let sketch = &mut lift.sketch;
    let (ground, top) = (2 * n, 2 * n + 1);
    stage.step(
        "Rules",
        format!("The bottom rail is level, every arm is {arm} mm, and two arms cross at their middles."),
    );
    sketch.constrain(Constraint::Horizontal(ground));
    sketch.dimension(Size::Length(0), arm);
    for curve in 1..2 * n {
        sketch.constrain(Constraint::Equal(0, curve));
    }
    for (i, &middle) in lift.middle.iter().enumerate() {
        sketch.constrain(Constraint::MidPoint(middle, 2 * i));
        sketch.constrain(Constraint::MidPoint(middle, 2 * i + 1));
    }
    if level {
        sketch.constrain(Constraint::Horizontal(top));
    }
    let height = f64::from(stages) * rise;
    if given {
        let (from, to) = (lift.left[0], lift.left[n]);
        sketch.dimension(Size::Distance { from, to, along: Along::Vertical }, height);
        stage.step("Height", format!("The platform stands {height} mm above the bottom joints."));
    }
    let state = sketch.solve().map_err(Error::from)?;
    let at = |point: usize| sketch.points[point].at;
    let (width, reached) = ((at(lift.right[0]) - at(lift.left[0])).x, (at(lift.left[n]) - at(lift.left[0])).y);
    let one = reached / f64::from(stages);
    stage.proof("Directions that can still move", state.free as f64, "", if given { 0.0 } else { 1.0 });
    stage.proof("Rules that are said twice", state.repeated.len() as f64, "", if level { 1.0 } else { 0.0 });
    stage.proof("Distance between the two lower joints", width, "mm", (arm * arm - one * one).sqrt());
    stage.note("Height of the lift", reached, "mm");
    stage.note("Farthest a point went from the drawing", farthest(&drawn.sketch, sketch), "mm");

    stage.step("Arms", "Two frames, front and back. The arms of a cross lie side by side so that they can turn.");
    let at = |point: usize| sketch.points[point].at;
    let mut arms = [Vec::new(), Vec::new()];
    for i in 0..n {
        let ends = [(lift.left[i], lift.right[i + 1]), (lift.right[i], lift.left[i + 1])];
        for (k, (from, to)) in ends.into_iter().enumerate() {
            for depth in [-10.0 + 3.0 * k as f64, 9.0 + 3.0 * k as f64] {
                let mut outline = bar(at(from), at(to), 3.0, 1.5)?;
                outline.push(round_hole(flat(at(lift.middle[i])), 1.5));
                arms[k].push(raise(&mut stage.shapes, &upright(depth), &outline, 2.0)?);
            }
        }
    }
    let [rising, falling] = arms;
    stage.show("Arms rising to the right", Look::Yellow, together(&rising)?)?;
    stage.show("Arms rising to the left", Look::Blue, together(&falling)?)?;

    stage.step("Axles", "A round axle goes through each pair of joints, from one frame to the other.");
    let joints: Vec<usize> = lift.left.iter().chain(&lift.right).chain(&lift.middle).copied().collect();
    let mut axles = Vec::new();
    for &joint in &joints {
        let rolls = joint == lift.right[0] || joint == lift.right[n];
        let reach = if rolls { 15.0 } else { 13.0 };
        axles.push(rod(&mut stage.shapes, space(at(joint), -reach), space(at(joint), reach), 1.3)?);
    }
    stage.show("Axles", Look::Steel, together(&axles)?)?;
    let mut wheels = Vec::new();
    for joint in [lift.right[0], lift.right[n]] {
        for depth in [-12.4, 14.9] {
            let outline = [circle(flat(at(joint)), 3.6), round_hole(flat(at(joint)), 1.5)];
            wheels.push(raise(&mut stage.shapes, &upright(depth), &outline, 2.4)?);
        }
    }
    stage.show("Rollers", Look::Black, together(&wheels)?)?;

    stage.step("Base and platform", "A base below, a platform above, each with two bearings for the fixed side.");
    let long = width + 10.0;
    let base = block(&mut stage.shapes, Vec3::new(-9.0, -16.0, -7.6), Vec3::new(long, 16.0, -3.7))?;
    let above = reached + 3.7;
    let platform = block(&mut stage.shapes, Vec3::new(-9.0, -16.0, above), Vec3::new(long, 16.0, above + 3.0))?;
    stage.show("Base", Look::Grey, base)?;
    stage.show("Platform", Look::Red, platform)?;
    let mut bearings = Vec::new();
    for (joint, from, to) in [(lift.left[0], -3.6, 2.6), (lift.left[n], -2.6, 3.6)] {
        let p = at(joint);
        for depth in [-13.2, 15.6] {
            let low = Vec2::new(p.x - 3.0, p.y + from);
            let high = Vec2::new(p.x + 3.0, p.y + to);
            let outline = [rectangle(flat(low), flat(high))?, round_hole(flat(p), 1.5)];
            bearings.push(raise(&mut stage.shapes, &upright(depth), &outline, 2.4)?);
        }
    }
    stage.show("Bearings", Look::Aluminium, together(&bearings)?)?;

    let movements = sketch.movements().map_err(Error::from)?;
    let mut arrows: Vec<Body> = Vec::new();
    for movement in &movements {
        if let Movement::Along(point, angle) = *movement {
            let way = Vec2::new(angle.cos(), angle.sin()) * 9.0;
            let from = space(at(point), -18.0);
            arrows.push(arrow(&mut stage.shapes, from, space(at(point) + way, -18.0), 1.2)?);
        }
    }
    stage.note("Joints that can still move", movements.len() as f64, "");
    if !arrows.is_empty() {
        stage.step("What stays free", "An arrow at each joint shows the way in which it can still go.");
        stage.mark("Ways that are still free", together(&arrows)?)?;
    }
    Ok(())
}
