// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oval cam with three followers: rules let each follower touch the cam, wherever the cam stands.

use super::cam_followers_sketch::rough;
use super::{drawing, flat, nearest, oval, pt};
use crate::draw::{at, border, circle, polygon, raise, rectangle, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    sketch::solver::{Constraint, Entity, Shape, Size, Sketch},
    solid::{End, cone},
};

pub(super) const EXAMPLE: Example = Example {
    key: "cam_followers",
    name: "Oval cam with followers",
    about: "An oval cam on a shaft moves three followers: a flat tappet on top, a roller at the side and a pointed pin \
            that always stands square on the cam. A brass tape below is as long as the way around the cam. Every one \
            of these is a rule in the sketch.",
    look_at: "The card at the left shows the followers drawn loosely beside the cam. Turn the cam and watch all three \
              followers move with it; make the cam larger and the tape grows.",
    variants: &[
        "a line tangent to an ellipse or a spline",
        "a circle tangent to an ellipse or a spline between its ends",
        "perpendicular to an ellipse or a spline",
        "same length of any two curves",
        "coincident",
        "horizontal, vertical",
        "fixed in place",
        "points level or upright to each other",
    ],
    settings: &[
        Setting::angle("turn", "Angle of the cam", 55.0, 25.0, 155.0),
        Setting::length("long", "Long radius of the cam", 20.0, 17.0, 23.0),
        Setting::length("short", "Short radius of the cam", 13.0, 11.0, 15.0),
        Setting::length("roller", "Radius of the roller", 7.0, 5.0, 8.0),
    ],
    build,
};

/// How far the middle of the cam is from the shaft.
const ASIDE: f64 = 5.0;
const PIN: f64 = 45.0;

/// The way around an ellipse, added up over many small pieces.
fn way_around(a: f64, b: f64) -> f64 {
    const STEPS: u32 = 4000;
    let turn = std::f64::consts::TAU / f64::from(STEPS);
    (0..STEPS)
        .map(|k| (a * (turn * (f64::from(k) + 0.5)).sin()).hypot(b * (turn * (f64::from(k) + 0.5)).cos()))
        .sum::<f64>()
        * turn
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, long) = (values.angle("turn")?, values.number("long")?);
    let (short, radius) = (values.number("short")?, values.number("roller")?);

    stage.step("Rough drawing", "A cam and three followers drawn loosely: none of them touches it.");
    let drawn = rough();
    let shift = Vec3::new(-118.0, 0.0, 0.0);
    let standing = |origin: Vec3| Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin };
    let card = crate::draw::rounded_rectangle(at(-62.0, -54.0), at(52.0, 44.0), 5.0)?;
    let upright = |depth: f64| Frame { origin: Vec3::new(0.0, depth, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let behind = Frame { origin: shift + Vec3::Y * 2.6, ..upright(0.0) };
    let card = raise(&mut stage.shapes, &behind, &[card], 1.2)?;
    stage.show("Card with the rough drawing", Look::White, card)?;
    let shown = drawing(stage, &drawn.sketch, &standing(shift), 1.0)?;
    stage.mark("Rough drawing", shown)?;
    let before = drawing(stage, &drawn.sketch, &standing(Vec3::new(0.0, 14.0, 0.0)), 0.7)?;
    stage.before("Rough drawing behind the cam", before)?;

    stage.step("Rules", format!("The cam has radii of {long} and {short} mm; each follower touches it in its way."));
    let mut rules = rough();
    let sketch = &mut rules.sketch;
    let (cam, tappet, pin, tape) = (rules.cam, rules.tappet, rules.pin, rules.tape);
    let ends = |sketch: &Sketch, curve: usize| sketch.curves[curve].shape.points();
    sketch.dimension(Size::Length(1), ASIDE);
    sketch.dimension(Size::Slope(1), turn);
    sketch.dimension(Size::Slope(cam), turn);
    sketch.dimension(Size::FirstRadius(cam), long);
    sketch.dimension(Size::SecondRadius(cam), short);
    sketch.constrain(Constraint::Horizontal(tappet));
    sketch.constrain(Constraint::Tangent(tappet, cam));
    let left = ends(sketch, tappet)[0];
    sketch.constrain(Constraint::VerticalPoints(left, 0));
    sketch.dimension(Size::Length(tappet), 24.0);
    let hub = match sketch.curves[rules.roller].shape {
        Shape::Circle { centre, .. } => centre,
        _ => return Err(Error::broken("a roller that is not a circle")),
    };
    sketch.constrain(Constraint::HorizontalPoints(hub, 0));
    sketch.constrain(Constraint::Tangent(rules.roller, cam));
    sketch.dimension(Size::Radius(rules.roller), radius);
    let tip = ends(sketch, pin)[1];
    sketch.constrain(Constraint::Coincident(tip, Entity::Curve(cam)));
    sketch.constrain(Constraint::Perpendicular(pin, cam));
    sketch.dimension(Size::Slope(pin), PIN.to_radians());
    sketch.dimension(Size::Length(pin), 20.0);
    let start = ends(sketch, tape)[0];
    sketch.points[start].fixed = true;
    sketch.constrain(Constraint::Horizontal(tape));
    sketch.constrain(Constraint::SameLength(tape, cam));
    sketch.solve().map_err(Error::from)?;

    let point = |i: usize| sketch.points[i].at;
    let Shape::Ellipse { centre, direction, first, second, .. } = sketch.curves[cam].shape else {
        return Err(Error::broken("a cam that is not an ellipse"));
    };
    let outline = oval(pt(sketch, centre), direction, first, second);
    let middle = point(centre);
    let reach = (long * turn.sin()).hypot(short * turn.cos());
    stage.proof("Height of the flat tappet", point(left).y, "mm", middle.y + reach);
    let (gap, _) = nearest(&outline, flat(point(hub)));
    stage.proof("Way from the roller's middle to the cam", gap, "mm", radius);
    let (on, parameter) = nearest(&outline, flat(point(tip)));
    let along = outline.curve.tangent(parameter).unwrap_or(Vec3::X);
    let start_of_pin = point(ends(sketch, pin)[0]);
    let way = (point(tip) - start_of_pin) * (1.0 / (point(tip) - start_of_pin).length());
    stage.proof("Tip of the pin off the cam", on, "mm", 0.0);
    stage.proof("Pin against the tangent of the cam, cosine", along.x * way.x + along.y * way.y, "", 0.0);
    let tape_ends = ends(sketch, tape);
    let unrolled = (point(tape_ends[1]) - point(tape_ends[0])).length();
    stage.proof("Length of the tape", unrolled, "mm", way_around(long, short));

    stage.step("Cam and shaft", "The solved ellipse as a cam on a shaft, on a back plate.");
    let cam_outline = [border([outline]), round_hole(Vec3::ZERO, 3.5)];
    let body = raise(&mut stage.shapes, &upright(0.0), &cam_outline, 6.0)?;
    stage.show("Cam", Look::Brass, body)?;
    let shaft = rod(&mut stage.shapes, Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, -10.0, 0.0), 3.4)?;
    stage.show("Shaft", Look::Steel, shaft)?;
    let plate = crate::draw::rounded_rectangle(at(-38.0, -36.0), at(55.0, 62.0), 8.0)?;
    let plate = raise(&mut stage.shapes, &upright(8.0), &[plate, round_hole(Vec3::ZERO, 3.5)], 3.0)?;
    stage.show("Back plate", Look::Grey, plate)?;

    stage.step(
        "Followers",
        "The tappet with its stem and the roller with its rod run in guides; the square pin stands on the cam.",
    );
    let top = point(left).y + 0.02;
    let pad = polygon(&[at(0.0, top), at(24.0, top), at(24.0, top + 4.0), at(0.0, top + 4.0)])?;
    let pad = raise(&mut stage.shapes, &upright(0.0), &[pad], 6.0)?;
    let stem = rod(&mut stage.shapes, Vec3::new(12.0, -3.0, top + 4.05), Vec3::new(12.0, -3.0, 58.0), 2.4)?;
    stage.show("Flat tappet", Look::Aluminium, together(&[pad, stem])?)?;
    let c = flat(point(hub));
    let wheel = raise(&mut stage.shapes, &upright(-0.5), &[circle(c, radius - 0.02), round_hole(c, 1.8)], 5.0)?;
    stage.show("Roller", Look::Red, wheel)?;
    let axle = rod(&mut stage.shapes, Vec3::new(c.x, 1.0, c.y), Vec3::new(c.x, -7.0, c.y), 1.7)?;
    let push = rod(&mut stage.shapes, Vec3::new(c.x + 2.0, -7.0 - 1.8, c.y), Vec3::new(52.0, -8.8, c.y), 1.7)?;
    stage.show("Roller rod", Look::Steel, together(&[axle, push])?)?;
    let q = flat(start_of_pin);
    let tip_at = flat(point(tip));
    let back = (q - tip_at) * (1.0 / (q - tip_at).length());
    let space = |p: Vec3| Vec3::new(p.x, -3.0, p.y);
    let neck = tip_at + back * 5.0;
    let end = |p: Vec3, radius: f64| End { centre: space(p), radius };
    let point_of_pin = cone(&mut stage.shapes, end(tip_at + back * 0.02, 0.0), end(neck, 2.2))?;
    let shank = cone(&mut stage.shapes, end(neck, 2.2), end(q, 2.2))?;
    stage.show("Square pin", Look::Blue, echoes_kernel::join(&stage.shapes, &[&point_of_pin, &shank])?)?;
    let mut guides = Vec::new();
    for x in [5.0, 15.3] {
        let outline = rectangle(at(x, 48.0), at(x + 4.0, 55.0))?;
        guides.push(raise(&mut stage.shapes, &upright(4.9), &[outline], 11.0)?);
    }
    for z in [c.y - 6.5, c.y + 2.5] {
        let outline = rectangle(at(43.0, z), at(50.0, z + 4.0))?;
        guides.push(raise(&mut stage.shapes, &upright(4.9), &[outline], 16.0)?);
    }
    stage.show("Guides", Look::Black, together(&guides)?)?;

    stage.step("Tape", "A tape as long as the way around the cam, to check the rule by eye.");
    let [a, b] = [tape_ends[0], tape_ends[1]].map(point);
    let band = rectangle(at(a.x, a.y - 2.0), at(b.x, a.y + 2.0))?;
    let band = raise(&mut stage.shapes, &upright(0.0), &[band], 1.0)?;
    stage.show("Tape", Look::Brass, band)?;
    Ok(())
}
