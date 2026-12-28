// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The knuckles: the cast parts that hold the wheels, with the joints on which they turn and the rings that keep their
//! bearings.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::plan::{BEARING, CALIPER, FRONT, JOINTS, RACK, REAR, REAR_JOINTS, STEER, WHEEL};
use crate::solids::{bar, cube, lathe, less, one, push, round, shared, shifted};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    solid::{Loft, Section, loft},
};

/// The hub of a knuckle: its radius around the bearing, and its ends across the car.
const HUB: (f64, (f64, f64)) = (62.0, (743.0, 798.0));
/// The bore beside the bearing, its shoulder.
const SHOULDER: f64 = 41.0;
/// The groove of the ring that keeps the bearing: its ends and its radius.
const GROOVE: ((f64, f64), f64) = ((BEARING.0.1 + 0.2, BEARING.0.1 + 3.0), 48.0);
/// The seat of a pin begins and ends so far from the middle of its joint, along the pin.
const SEAT: (f64, f64) = (24.0, 52.0);
/// The radius of the eye around the pin above, of the one below and of the one around the pin of a tie rod. The first two have
/// one axis; with one radius, too, they would share their surface, and its places would be counted from the other eye.
const EYES: (f64, f64, f64) = (20.0, 19.5, 17.0);

/// The eye for the pin of a tie rod begins and ends so far over the middle of its joint.
pub const TIE_EYE: (f64, f64) = (22.0, 48.0);

/// The root of a limb at the hub: where its middle lies around the hub, from where to where the sector goes that belongs to
/// it, in degrees, and the radius of its soft inner corner.
struct Root {
    middle: f64,
    from: f64,
    to: f64,
    soft: f64,
}

const fn root(middle: f64, from: f64, to: f64, soft: f64) -> Root {
    Root { middle: middle.to_radians(), from, to, soft }
}

/// Those of the neck, of the short arm below, of the arm of the tie rod and of both arms of the caliper.
const ROOTS: [Root; 5] = [
    root(90.0, 50.0, 139.0, 7.0),
    root(270.0, 225.0, 307.0, 4.5),
    root(180.0, 139.0, 225.0, 7.0),
    root(-23.5, -53.0, 0.0, 6.0),
    root(23.5, 0.0, 50.0, 6.0),
];

/// The middles of the two joints of a wheel, seen from the middle of its axle: the lower one, the upper one.
pub fn joints(axle: f64) -> [Vec3; 2] {
    let joints = if axle == FRONT { JOINTS } else { REAR_JOINTS };
    joints.map(|(x, y, z)| at(x, y, z - WHEEL))
}

/// The axis about which a front wheel on the right side is steered: a place on it, at the height of the axle, and its
/// direction, upward.
pub fn steering_axis() -> (Vec3, Vec3) {
    let [low, high] = joints(FRONT);
    let way = high - low;
    (at(FRONT, 0.0, WHEEL) + low - way * (low.z / way.z), way.unit().unwrap_or(Vec3::Z))
}

/// How far a front wheel on the right turns when the rack moves by so much to the right, in degrees: counter-clockwise when
/// seen from above, so that its front edge goes inward.
pub fn steered(shift: f64) -> f64 {
    let (origin, way) = steering_axis();
    let inside = at(FRONT - RACK.0, 384.0, RACK.1);
    let arm = at(FRONT + STEER.0, STEER.1, WHEEL + STEER.2) - origin;
    let long = (origin + arm - inside).length();
    let far = |turn: f64| {
        let (sin, cos) = turn.to_radians().sin_cos();
        let there = arm * cos + way.cross(arm) * sin + way * (way.dot(arm) * (1.0 - cos));
        (origin + there - inside - Vec3::Y * shift).length() - long
    };
    // The rod keeps its length. A smaller angle than the wanted one leaves it too short on this side
    let (mut low, mut high) = (-45.0, 45.0);
    let sign = far(low).signum();
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if far(middle).signum() == sign { low = middle } else { high = middle }
    }
    (low + high) / 2.0
}

/// A place on a limb: its middle, half of its width and half of its thickness.
type Station = (Vec3, f64, f64);

/// The frames of sections along a bent line: x is the width, y the thickness.
fn frames(stations: &[Station], wide: Vec3) -> Vec<Frame> {
    let last = stations.len() - 1;
    let frame = |(i, (origin, ..)): (usize, &Station)| {
        let way = stations[(i + 1).min(last)].0 - stations[i.saturating_sub(1)].0;
        let z = way.unit().unwrap_or(Vec3::Z);
        let x = (wide - z * wide.dot(z)).unit().unwrap_or(Vec3::X);
        Frame { origin: *origin, x, y: z.cross(x), z }
    };
    stations.iter().enumerate().map(frame).collect()
}

/// What is taken out of one face of a limb, so that ribs stay at both edges: from station to station so deep, and out of
/// the face at both ends.
fn hollow(shapes: &mut Shapes, stations: &[Station], wide: Vec3, side: f64, deep: f64) -> Result<Body> {
    let last = stations.len() - 1;
    let knife = frames(stations, wide).into_iter().zip(stations).enumerate().map(|(i, (frame, (_, wide, thick)))| {
        let deep = if i == 0 || i == last { -1.0 } else { deep };
        (frame.origin + frame.y * (side * (thick + 9.0 - deep)), wide - 7.0, 9.0)
    });
    limb(shapes, &knife.collect::<Vec<_>>(), wide, 4.0)
}

/// A limb: a soft skin through sections along a bent line. `wide` is the direction of its width.
fn limb(shapes: &mut Shapes, stations: &[Station], wide: Vec3, corner: f64) -> Result<Body> {
    let borders = stations.iter().map(|(_, wide, thick)| {
        let outline = Drawing::rectangle((-wide, -thick), (*wide, *thick), corner.min(0.9 * thick));
        Ok(vec![outline.border(false)?])
    });
    let borders = borders.collect::<Result<Vec<_>>>()?;
    let sections = frames(stations, wide).into_iter().zip(&borders).map(|(place, borders)| Section { place, borders });
    let sections = sections.collect::<Vec<_>>();
    loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true })
}

/// An eye around a pin: from one place to another, with a radius.
#[derive(Clone)]
struct Eye {
    from: Vec3,
    to: Vec3,
    radius: f64,
    bore: f64,
}

/// A limb and the eye at its end become one, with a soft inner corner. The limb comes from the side `from`, enters the
/// eye square to its pin and ends in its middle, with half of a width and half of a thickness.
fn arm(shapes: &mut Shapes, stations: &[Station], wide: Vec3, eye: &Eye, from: Vec3, size: Flat) -> Result<Body> {
    let way = (eye.to - eye.from).unit().unwrap_or(Vec3::Z);
    let long = (eye.to - eye.from).length();
    let middle = (eye.from + eye.to) / 2.0;
    let from = (from - way * from.dot(way)).unit().unwrap_or(from);
    let mut stations = stations.to_vec();
    stations.push((middle + from * (eye.radius + 1.0), size.0, size.1));
    stations.push((middle, size.0 - 0.5, size.1));
    let limb = limb(shapes, &stations, wide, 7.0)?;
    let ring = lathe(
        shapes,
        way,
        &Drawing::Corners(vec![(0.0, 0.0, 0.0), (eye.radius, 0.0, 1.5), (eye.radius, long, 1.5), (0.0, long, 0.0)]),
    )?;
    let ring = shifted(shapes, &ring, eye.from)?;
    let both = one(shapes, &[limb, ring])?;
    round(shapes, &both, 4.0, |p| {
        let (up, out) = ((p - eye.from).dot(way), (p - eye.from).cross(way).length());
        (out - eye.radius).abs() < 0.02 && up > 1.7 && up < long - 1.7
    })
}

/// The seat of the pin of a joint: from the joint towards the knuckle.
fn seat(joint: Vec3, way: Vec3, radius: f64) -> Eye {
    Eye { from: joint + way * SEAT.0, to: joint + way * SEAT.1, radius, bore: 8.1 }
}

/// The hub of a knuckle with the bore of its bearing, a shoulder and the groove of the ring. Both outer edges are bevels: a
/// soft edge that is put together from sectors has splinters where they meet.
fn hub(shapes: &mut Shapes) -> Result<Body> {
    let (radius, (from, to)) = HUB;
    let ((near, _), size) = BEARING;
    let outline = [
        (SHOULDER + 2.0, from),
        (radius - 2.0, from),
        (radius, from + 2.0),
        (radius, to - 6.0),
        (radius - 5.0, to),
        (size, to),
        (size, GROOVE.0.1),
        (GROOVE.1, GROOVE.0.1),
        (GROOVE.1, GROOVE.0.0),
        (size, GROOVE.0.0),
        (size, near - 0.3),
        (SHOULDER, near - 0.3),
        (SHOULDER, from + 2.0),
    ];
    // Places on the outer face are counted from its end, and a move along the axis leaves that origin where it was. Here it
    // is the middle of the wheel; `knuckle` moves the whole body until the middle of this face is there
    let end = to - 6.0;
    let outline = outline.map(|(radius, y)| (radius, y - end));
    let hub = lathe(shapes, Vec3::Y, &Drawing::sharp(&outline))?;
    shifted(shapes, &hub, at(0.0, end, 0.0))
}

/// The sector of a hub with a limb, which gets a soft inner corner at its root. Each limb is joined to a hub of its own
/// first, because a small body is rounded much faster than a large one.
fn sector(shapes: &mut Shapes, limb: Body, root: &Root) -> Result<Body> {
    let (radius, (from, to)) = HUB;
    let hub = hub(shapes)?;
    let own = one(shapes, &[hub, limb])?;
    let own = round(shapes, &own, root.soft, |p| {
        let on = (p.x.hypot(p.z) - radius).abs() < 0.02 && p.y > from + 3.0 && p.y < to - 8.0;
        on && p.x * root.middle.cos() + p.z * root.middle.sin() > 0.8 * radius
    })?;
    let side = |turn: f64| (500.0 * turn.to_radians().cos(), 500.0 * turn.to_radians().sin());
    let sector = Drawing::sharp(&[(0.0, 0.0), side(root.from), side(root.to)]);
    let sector = push(shapes, Axis::Y, &[sector], from - 100.0, to + 100.0)?;
    shared(shapes, &own, &sector)
}

/// Parts of a knuckle and the eyes in them, which are still to be drilled.
#[derive(Clone, Default)]
struct Piece {
    sectors: Vec<Body>,
    eyes: Vec<Eye>,
}

/// The arm to the tie rod and the two to the caliper, which are the same at both axles.
fn arms(shapes: &mut Shapes) -> Result<Piece> {
    let mut piece = Piece::default();
    let place = |over: f64| at(STEER.0, STEER.1, STEER.2 + over);
    let tie = Eye { from: place(TIE_EYE.0), to: place(TIE_EYE.1), radius: EYES.2, bore: 6.6 };
    let stations = [
        (at(-50.0, 765.0, 3.0), 20.0, 11.0),
        (at(-70.0, 764.0, 11.0), 18.0, 10.5),
        (at(-93.0, 752.0, 32.0), 12.5, 10.0),
    ];
    let limb = arm(shapes, &stations, Vec3::Z, &tie, Vec3::X, (9.0, 10.0))?;
    piece.sectors.push(sector(shapes, limb, &ROOTS[2])?);
    piece.eyes.push(tie);
    for (side, root) in [(-1.0, &ROOTS[3]), (1.0, &ROOTS[4])] {
        let (x, z) = (CALIPER.0, side * CALIPER.1);
        let eye = Eye { from: at(x, 718.0, z), to: at(x, 742.0, z), radius: 15.0, bore: 6.6 };
        let stations = [
            (at(46.5, 765.0, side * 19.0), 16.0, 11.0),
            (at(65.0, 758.0, side * 28.0), 15.0, 10.5),
            (at(92.0, 733.0, side * 37.0), 13.0, 8.0),
        ];
        let from = at(-0.94, 0.0, -0.34 * side);
        let limb = arm(shapes, &stations, at(-0.35 * side, 0.0, 1.0), &eye, from, (10.5, 7.0))?;
        piece.sectors.push(sector(shapes, limb, root)?);
        piece.eyes.push(eye);
    }
    Ok(piece)
}

/// The body of a knuckle on the right side, seen from the middle of its axle: the neck to the upper joint, the short arm to
/// the lower one, and the `arms`.
fn body(shapes: &mut Shapes, axle: f64, arms: &Piece) -> Result<Body> {
    let [low, high] = joints(axle);
    let way = (high - low).unit().unwrap_or(Vec3::Z);
    let upper = seat(high, -way, EYES.0);
    let end = (upper.from + upper.to) / 2.0;
    let place = |part: f64, y: f64, z: f64| at(end.x * part, y, z);
    let neck = [
        (place(0.0, 765.0, 50.0), 29.0, 11.5),
        (place(0.0, 764.0, 74.0), 27.0, 11.0),
        (place(0.3, 754.0, 104.0), 22.0, 10.5),
        (place(0.7, 740.0, 134.0), 18.0, 9.5),
        (place(0.9, 727.0, 155.0), 16.0, 8.5),
    ];
    let limb = arm(shapes, &neck, Vec3::X, &upper, Vec3::Y, (15.0, 8.0))?;
    let mut body = sector(shapes, limb, &ROOTS[0])?;
    let lower = seat(low, way, EYES.1);
    let end = (lower.from + lower.to) / 2.0;
    let place = |part: f64, y: f64, z: f64| at(end.x * part, y, z);
    let foot = [
        (place(0.0, 769.0, -50.0), 24.5, 10.0),
        (place(0.3, 769.0, -63.0), 23.0, 9.5),
        (place(0.7, 763.0, end.z + 9.5), 18.5, 8.5),
    ];
    let limb = arm(shapes, &foot, Vec3::X, &lower, Vec3::Y, (15.0, 8.0))?;
    let foot = sector(shapes, limb, &ROOTS[1])?;
    // All at once would take much longer
    for sector in [&foot].into_iter().chain(&arms.sectors) {
        body = one(shapes, &[body, sector.clone()])?;
    }
    // Both faces of the neck are hollow between two ribs, and every eye is drilled
    let mut knives = Vec::new();
    for side in [-1.0, 1.0] {
        knives.push(hollow(shapes, &neck[1..], Vec3::X, side, 4.0)?);
    }
    for eye in [&upper, &lower].into_iter().chain(&arms.eyes) {
        let way = (eye.to - eye.from).unit().unwrap_or(Vec3::Z);
        knives.push(bar(shapes, eye.from - way * 5.0, eye.to + way * 5.0, eye.bore)?);
    }
    less(shapes, &body, &knives)
}

/// The knuckles of all four wheels.
pub fn build(car: &mut Car) -> Result<()> {
    let arms = arms(&mut car.shapes)?;
    car.both(|car| {
        knuckle(car, FRONT, 1, &arms)?;
        knuckle(car, REAR, 2, &arms)
    })
}

/// The knuckle on the right side of an axle, and the ring that keeps its bearing.
fn knuckle(car: &mut Car, axle: f64, group: u32, arms: &Piece) -> Result<()> {
    let name = if axle == FRONT { "front knuckle" } else { "rear knuckle" };
    let part = |name, look| tag(name, look, Stage::Suspension, group);
    let middle = at(axle, 0.0, WHEEL);
    // Seen from the middle of its hub, on the left side of the car, too. From far away the check of the STEP file, which
    // multiplies its rounding with the distance, takes the hub for another part of its surface
    let own = at(0.0, (HUB.1.0 + HUB.1.1) / 2.0 - 2.0, 0.0);
    car.made(part(name, Look::Cast), name, middle + own, |shapes| {
        let body = body(shapes, axle, arms)?;
        shifted(shapes, &body, -own)
    })?;
    car.made(part("bearing ring", Look::Steel), "bearing ring", middle, |shapes| {
        let ((from, to), radius) = GROOVE;
        let ring = [(40.5, from + 0.1), (radius - 0.1, from + 0.1), (radius - 0.1, to - 0.1), (40.5, to - 0.1)];
        let ring = lathe(shapes, Vec3::Y, &Drawing::sharp(&ring))?;
        // It is open, so that it can be pressed together
        let gap = cube(shapes, (-7.0, from - 5.0, 20.0), (7.0, to + 5.0, 60.0))?;
        less(shapes, &ring, &[gap])
    })
}

/// A ball joint on the right side: its housing in the eye of an arm, and the pin along the axis into the knuckle.
pub fn joint(car: &mut Car, tag: impl Fn(&'static str, Look) -> Tag, middle: Vec3, way: Vec3) -> Result<()> {
    let place = |far: f64| middle + way * far;
    car.rod(tag("ball joint", Look::Steel), place(-14.0), place(14.0), (20.0, 20.0))?;
    car.rod(tag("joint boot", Look::Rubber), place(14.0), place(SEAT.0 - 0.5), (18.0, 11.0))?;
    car.rod(tag("joint pin", Look::Bright), place(SEAT.0), place(SEAT.1 + 12.0), (8.0, 8.0))?;
    car.nut(tag("nut M16", Look::Steel), place(SEAT.1 + 0.2), way, 16.0, 10.0)
}
