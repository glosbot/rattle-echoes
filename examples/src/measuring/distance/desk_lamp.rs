// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A desk lamp with two joints: the angles between its arms, and how high its light hangs above the desk.

use super::{Known, asked};
use crate::draw::{arc, at, block, border, dots, level, line, raise, rod, rounded_rectangle, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join,
    measures::{Quantity, Thing},
    solid::{End, cone, sphere},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "desk_lamp",
    name: "Desk lamp and its angles",
    about: "A lamp with two arms stands on a desk. The operation gives the angle between the desk and the lower arm, from \
            two flat faces, and the angle between the arms, from one straight edge of each. It also tells how far the \
            middle of the bulb and the rim of the shade are above the desk. Orange bows and lines show all four.",
    look_at: "Bend the elbow and watch the bow and the lines follow. Two edges have no front and back, so the angle is never \
              more than 90 degrees: at 100 degrees the operation says 80.",
    variants: &["angle between faces and edges", "between bodies, faces, edges, points"],
    settings: &[
        Setting::angle("lower", "Lower arm above the desk", 65.0, 45.0, 85.0),
        Setting::angle("elbow", "Elbow opened by", 82.0, 60.0, 110.0),
        Setting::angle("head", "Shade turned to the side", 20.0, 0.0, 50.0),
    ],
    build,
};

const LOWER: f64 = 165.0;
const UPPER: f64 = 170.0;
/// The joint on the foot of the lamp.
const START: Vec3 = Vec3::new(0.0, 0.0, 26.0);
/// The shade: its length, the radius of its rim, and the place of the bulb, from the joint along its axis.
const SHADE: f64 = 74.0;
const RIM: f64 = 46.0;
const BULB: f64 = 50.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lower, elbow, head) = (values.angle("lower")?, values.angle("elbow")?, values.angle("head")?);
    let along = |angle: f64| Vec3::new(angle.cos(), 0.0, angle.sin());
    let first = along(PI - lower);
    let second = along(elbow - lower);
    let middle = START + first * LOWER;
    let end = middle + second * UPPER;
    let down = Vec3::new(head.sin(), 0.0, -head.cos());

    stage.step("Lamp", "A foot, two flat arms and a shade, with a joint between any two of them, on a desk.");
    let desk = block(&mut stage.shapes, Vec3::new(-150.0, -90.0, -14.0), Vec3::new(230.0, 90.0, 0.0))?;
    let arms =
        [arm(&mut stage.shapes, START, first, LOWER, 5.0)?, arm(&mut stage.shapes, middle, second, UPPER, -5.0)?];
    let shade = shade(&mut stage.shapes, end, down)?;

    stage.step("Ask for the angles", "Of two flat faces, and of two straight edges.");
    let desk_known = Known::new(&stage.shapes, &desk)?;
    let top = desk_known.topology.faces.iter().position(|face| face.centre.z.abs() < 1e-9);
    let top = desk_known.face(&stage.shapes, top.ok_or_else(|| Error::broken("a desk without a top"))?);
    let known = [Known::new(&stage.shapes, &arms[0])?, Known::new(&stage.shapes, &arms[1])?];
    // The upper flat side of the lower arm: its middle lies half a width beside the line between the joints
    let side = known[0].topology.faces.iter().position(|face| {
        let beside = face.centre - START - first * (LOWER / 2.0);
        (beside.x.hypot(beside.z) - WIDTH / 2.0).abs() < 1e-6
    });
    let side = known[0].face(&stage.shapes, side.ok_or_else(|| Error::broken("an arm without a side"))?);
    let (leaning, _) = asked(&side, &top, Quantity::Angle)?;
    let bulb = end + down * BULB;
    let (height, light) = asked(&Thing::Point(bulb), &top, Quantity::Distance)?;
    stage.proof("Lower arm to the desk, from two faces", leaning.to_degrees(), "deg", lower.to_degrees());
    let edges = [straight(&known[0], LOWER)?, straight(&known[1], UPPER)?].map(Thing::Edge);
    let (angle, _) = asked(&edges[0], &edges[1], Quantity::Angle)?;
    stage.proof("Arm to arm, from two edges", angle.to_degrees(), "deg", elbow.min(PI - elbow).to_degrees());

    stage.step("Ask for the distances", "From a point to a face, and from one body to another.");
    stage.proof("Middle of the bulb above the desk", height, "mm", bulb.z);
    let known = Known::new(&stage.shapes, &shade)?;
    let (height, rim) = asked(&known.whole(&stage.shapes), &desk_known.whole(&stage.shapes), Quantity::Distance)?;
    stage.proof("Rim of the shade above the desk", height, "mm", (end + down * SHADE).z - RIM * head.sin());

    stage.step("Show them", "Bows for the two angles, lines for the two distances.");
    let bows = [bow(START, PI - lower, PI, 60.0, -8.0)?, bow(middle, -lower, elbow - lower, 55.0, -13.0)?];
    let bows = wires(&mut stage.shapes, &bows, 3.0)?;
    stage.mark("Angles", bows)?;
    for (name, [from, to]) in [("Bulb to desk", light), ("Rim to desk", rim)] {
        let ends = dots(&mut stage.shapes, &[from, to], 7.0)?;
        let line = rod(&mut stage.shapes, from, to, 1.3)?;
        let line = join(&stage.shapes, &[&line, &ends])?;
        stage.mark(name, line)?;
    }

    stage.show("Desk", Look::Wood, desk.clone())?;
    let [one, two] = arms.clone();
    stage.show("Lower arm", Look::Aluminium, one)?;
    stage.show("Upper arm", Look::Aluminium, two)?;
    stage.show("Shade", Look::Green, shade.clone())?;
    let glass = sphere(&mut stage.shapes, bulb, 15.0)?;
    stage.show("Bulb", Look::Yellow, glass)?;
    let plate = rod(&mut stage.shapes, Vec3::Z * 0.1, Vec3::Z * 12.0, 48.0)?;
    let post = rod(&mut stage.shapes, Vec3::new(0.0, 12.0, 11.0), START + Vec3::new(0.0, 12.0, 6.0), 6.0)?;
    let foot = join(&stage.shapes, &[&plate, &post])?;
    stage.show("Foot", Look::Green, foot)?;
    let pins = [START, middle, end].map(|p| rod(&mut stage.shapes, p - Vec3::Y * 13.0, p + Vec3::Y * 14.0, 5.0));
    let pins = pins.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Joints", Look::Black, together(&pins)?)?;
    book(stage)
}

/// The width of an arm.
const WIDTH: f64 = 18.0;

/// A plane that stands upright along the lamp. Its x points this way.
fn upright(origin: Vec3, along: Vec3) -> Result<Frame> {
    Frame::new(origin, -Vec3::Y, along).ok_or_else(|| Error::broken("no plane"))
}

/// A flat bar with round ends around both of its joints, with its middle beside the lamp's own plane.
fn arm(shapes: &mut Shapes, from: Vec3, along: Vec3, long: f64, beside: f64) -> Result<Body> {
    let place = upright(from + Vec3::Y * (beside + 4.0), along)?;
    let half = WIDTH / 2.0;
    let outline = border([
        line(at(0.0, -half), at(long, -half))?,
        arc(at(long, 0.0), half, -FRAC_PI_2, FRAC_PI_2),
        line(at(long, half), at(0.0, half))?,
        arc(at(0.0, 0.0), half, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ]);
    let hole = |x: f64| crate::draw::round_hole(Vec3::X * x, 5.2);
    raise(shapes, &place, &[outline, hole(0.0), hole(long)], 8.0)
}

/// One of the straight edges of an arm that run from joint to joint.
fn straight(arm: &Known, long: f64) -> Result<Segment> {
    let edge = arm
        .topology
        .edges
        .iter()
        .find(|edge| matches!(edge.curve.curve, Curve::Line { .. }) && (edge.length - long).abs() < 1e-6);
    edge.map(|edge| edge.curve.clone()).ok_or_else(|| Error::broken("an arm without a straight edge"))
}

/// The arc of an angle around a joint, a little in front of the lamp.
fn bow(joint: Vec3, from: f64, to: f64, radius: f64, ahead: f64) -> Result<Segment> {
    let frame = upright(joint + Vec3::Y * ahead, Vec3::X)?;
    let flat = arc(Vec3::ZERO, radius, from, to);
    Ok(Segment { curve: Curve::Circle { frame, radius }, ..flat })
}

fn shade(shapes: &mut Shapes, joint: Vec3, down: Vec3) -> Result<Body> {
    let mut hood = |from: (f64, f64), to: (f64, f64)| {
        let end = |(along, radius): (f64, f64)| End { centre: joint + down * along, radius };
        cone(shapes, end(from), end(to))
    };
    let outer = hood((12.0, 18.0), (SHADE, RIM))?;
    let inner = hood((15.0, 15.0), (SHADE + 1.0, RIM - 2.0))?;
    let neck = hood((-8.0, 10.0), (14.0, 10.0))?;
    let slot = [joint - down * 9.0, joint + down * 11.0];
    let hollow = cut(shapes, &outer, &[&inner])?;
    let whole = join(shapes, &[&hollow, &neck])?;
    // Room for the arm and its pin
    let place = upright(slot[0] - Vec3::Y * -1.0, down)?;
    let gap = rounded_rectangle(Vec3::new(-20.0, -30.0, 0.0), Vec3::new(20.0, 30.0, 0.0), 2.0)?;
    let gap = raise(shapes, &place, &[gap], 8.6)?;
    cut(shapes, &whole, &[&gap])
}

/// A book under the light, only for the eye.
fn book(stage: &mut Stage) -> Result<()> {
    for (number, look) in [Look::Blue, Look::Red].into_iter().enumerate() {
        let low = 0.2 + 13.0 * number as f64;
        let corner = Vec3::new(-52.0 - 6.0 * number as f64, 30.0, 0.0);
        let outline = rounded_rectangle(corner - Vec3::new(75.0, 0.0, 0.0), corner + Vec3::Y * 50.0, 3.0)?;
        let cover = raise(&mut stage.shapes, &level(low), &[outline], 12.0)?;
        stage.show(format!("Book {}", number + 1), look, cover)?;
    }
    Ok(())
}
