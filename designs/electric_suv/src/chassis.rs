// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Arms, springs, dampers, anti-roll bars and the steering.

use crate::drawing::{Axis, Drawing, at};
use crate::kit::{Car, Stage, Tag, tag};
use crate::knuckle::{TIE_EYE, joint, joints};
use crate::looks::Look;
use crate::plan::{
    COLUMN, CROSS_TUBE, FRONT, PIVOT, RACK, RACK_HOUSING, RAIL, REAR, SPRING, STEER, STEERING_WHEEL, UPPER_PIVOT, WHEEL,
};
use crate::solids::{bar, cube, lathe, less, one, push, round, shifted, turned};
use echoes_kernel::{Body, Result, Shapes, Vec3};

/// The arms turn about pins that are so far before and behind the axle.
const LOWER: f64 = 170.0;
const HIGHER: f64 = 190.0;
/// The radius of the joints between the shafts of the steering column.
const JOINT: f64 = 15.0;
/// The radius of the cover around the column between the dash and the wheel.
pub const SHROUD: f64 = 36.0;

fn part(name: &'static str, look: Look, group: u32) -> Tag {
    tag(name, look, Stage::Suspension, group)
}

/// The four corners. The numbers of the groups: 1 front, 2 rear.
pub fn suspension(car: &mut Car) -> Result<()> {
    for (axle, group) in [(FRONT, 1), (REAR, 2)] {
        car.both(|car| {
            lower_arm(car, axle, group)?;
            upper_arm(car, axle, group)?;
            spring(car, axle, group)?;
            link(car, axle, group)
        })?;
        anti_roll_bar(car, axle, group)?;
    }
    Ok(())
}

/// A pin with its rubber bush, sleeve and nut, along the car, between two ears of a bracket.
fn pin(car: &mut Car, middle: Vec3, group: u32) -> Result<()> {
    let half = Vec3::X * 17.5;
    car.tube(part("bush sleeve", Look::Steel, group), middle - half, middle + half, 9.0, 6.4)?;
    car.tube(part("rubber bush", Look::Rubber, group), middle - half * 0.94, middle + half * 0.94, 18.0, 9.0)?;
    let head = middle - Vec3::X * 24.0;
    car.bolt(part("bolt M12", Look::Steel, group), head, -Vec3::X, 12.0, 60.0)?;
    car.nut(part("nut M12", Look::Steel, group), middle + Vec3::X * 24.0, Vec3::X, 12.0, 10.0)
}

/// The joints of an axle, and the direction from the lower one to the upper one.
fn ends(axle: f64) -> ([Vec3; 2], Vec3) {
    let [low, high] = joints(axle);
    ([low, high], (high - low).unit().unwrap_or(Vec3::Z))
}

fn lower_arm(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let middle = at(axle, 0.0, PIVOT.1);
    let ([low, _], way) = ends(axle);
    // The middle of the eye at its end, seen from the middle of its pins
    let eye = low + Vec3::Z * (WHEEL - PIVOT.1);
    car.made(part("lower arm", Look::Cast, group), &format!("lower arm {group}"), middle, |shapes| {
        let y = PIVOT.0;
        let outline = Drawing::Corners(vec![
            (-186.0, y, 0.0),
            (-153.5, y, 0.0),
            (-153.5, y + 34.0, 8.0),
            (153.5, y + 34.0, 8.0),
            (153.5, y, 0.0),
            (186.0, y, 0.0),
            (182.0, y + 40.0, 30.0),
            (eye.x + 34.0, eye.y + 24.0, 25.0),
            (eye.x - 34.0, eye.y + 24.0, 25.0),
            (-182.0, y + 40.0, 30.0),
        ]);
        let inner = Drawing::soft(&[(-122.0, 520.0), (122.0, 520.0), (118.0, 534.0), (-118.0, 534.0)], 5.0);
        let (left, right, end) = (eye.x - 25.0, eye.x + 25.0, eye.y - 36.0);
        let outer = Drawing::soft(&[(-96.0, 566.0), (96.0, 566.0), (right, end), (left, end)], 10.0);
        let mut bodies = vec![push(shapes, Axis::Z, &[outline, inner, outer], -10.0, 10.0)?];
        for x in [-LOWER, LOWER] {
            bodies.push(bar(shapes, at(x - 16.5, y, 0.0), at(x + 16.5, y, 0.0), 25.0)?);
        }
        bodies.push(bar(shapes, eye - way * 13.0, eye + way * 13.0, 28.0)?);
        bodies.push(cube(shapes, (-19.0, 536.0, 8.0), (19.0, 560.0, 40.0))?);
        let body = one(shapes, &bodies)?;
        let mut holes = vec![
            bar(shapes, eye - way * 24.0, eye + way * 24.0, 20.1)?,
            bar(shapes, at(-20.0, 548.0, 28.0), at(20.0, 548.0, 28.0), 6.4)?,
        ];
        for x in [-LOWER, LOWER] {
            holes.push(bar(shapes, at(x - 20.0, y, 0.0), at(x + 20.0, y, 0.0), 18.1)?);
        }
        less(shapes, &body, &holes)
    })?;
    for x in [axle - LOWER, axle + LOWER] {
        pin(car, at(x, PIVOT.0, PIVOT.1), group)?;
    }
    joint(car, |name, look| part(name, look, group), at(axle, 0.0, WHEEL) + low, way)
}

fn upper_arm(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let middle = at(axle, 0.0, UPPER_PIVOT.1);
    let ([_, high], way) = ends(axle);
    let eye = high + Vec3::Z * (WHEEL - UPPER_PIVOT.1);
    car.made(part("upper arm", Look::Cast, group), &format!("upper arm {group}"), middle, |shapes| {
        let y = UPPER_PIVOT.0;
        let outline = Drawing::Corners(vec![
            (-206.0, y, 0.0),
            (-173.5, y, 0.0),
            (-173.5, y + 26.0, 12.0),
            (eye.x - 28.0, eye.y - 44.0, 24.0),
            (eye.x + 28.0, eye.y - 44.0, 24.0),
            (173.5, y + 26.0, 12.0),
            (173.5, y, 0.0),
            (206.0, y, 0.0),
            (200.0, y + 40.0, 26.0),
            (eye.x + 32.0, eye.y + 24.0, 24.0),
            (eye.x - 32.0, eye.y + 24.0, 24.0),
            (-200.0, y + 40.0, 26.0),
        ]);
        let mut bodies = vec![push(shapes, Axis::Z, &[outline], -8.0, 8.0)?];
        for x in [-HIGHER, HIGHER] {
            bodies.push(bar(shapes, at(x - 16.5, y, 0.0), at(x + 16.5, y, 0.0), 24.0)?);
        }
        bodies.push(bar(shapes, eye - way * 11.0, eye + way * 11.0, 28.0)?);
        let body = one(shapes, &bodies)?;
        let mut holes = vec![bar(shapes, eye - way * 24.0, eye + way * 24.0, 20.1)?];
        for x in [-HIGHER, HIGHER] {
            holes.push(bar(shapes, at(x - 20.0, y, 0.0), at(x + 20.0, y, 0.0), 18.1)?);
        }
        less(shapes, &body, &holes)
    })?;
    for x in [axle - HIGHER, axle + HIGHER] {
        pin(car, at(x, UPPER_PIVOT.0, UPPER_PIVOT.1), group)?;
    }
    // The carrier of both ears is screwed to the outer face of the rail of the body and to the strut tower on it
    for (x, z) in [(-210.0, 532.0), (-70.0, 532.0), (70.0, 532.0), (210.0, 532.0), (-90.0, 652.0), (90.0, 652.0)] {
        car.bolt(part("bolt M10", Look::Steel, group), at(axle + x, 463.0, z), Vec3::Y, 10.0, 0.0)?;
    }
    car.made(part("upper arm carrier", Look::Frame, group), "upper arm carrier", middle, |shapes| {
        let plate = Drawing::rectangle((-236.0, -130.0), (236.0, 30.0), 18.0);
        let window = Drawing::rectangle((-140.0, -60.0), (140.0, 6.0), 18.0);
        let mut bodies = vec![push(shapes, Axis::Y, &[plate, window], RAIL.0.1, 463.0)?];
        for x in [-HIGHER, HIGHER] {
            for side in [-24.0, 18.0] {
                let ear = Drawing::Corners(vec![
                    (460.0, -30.0, 0.0),
                    (513.0, -22.0, 16.0),
                    (513.0, 22.0, 16.0),
                    (460.0, 30.0, 0.0),
                ]);
                let hole = Drawing::circle((UPPER_PIVOT.0, 0.0), 6.4);
                bodies.push(push(shapes, Axis::X, &[ear, hole], x + side, x + side + 6.0)?);
            }
        }
        one(shapes, &bodies)
    })?;
    joint(car, |name, look| part(name, look, group), at(axle, 0.0, WHEEL) + high, -way)
}

fn spring(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let (y, (low, high)) = SPRING;
    let place = |z: f64| at(axle, y, z);
    // The fork stands over the half shaft.
    car.made(part("damper fork", Look::Cast, group), "damper fork", place(0.0), |shapes| {
        let mut bodies = vec![bar(shapes, at(0.0, 0.0, 478.0), at(0.0, 0.0, 526.0), 38.0)?];
        for side in [-1.0_f64, 1.0] {
            let (a, b) = (side * 20.5, side * 34.5);
            let leg = [Drawing::rectangle((a.min(b), 330.0), (a.max(b), 500.0), 0.0)];
            bodies.push(push(shapes, Axis::Y, &leg, -14.0, 14.0)?);
        }
        let body = one(shapes, &bodies)?;
        let tube = bar(shapes, at(0.0, 0.0, 489.0), at(0.0, 0.0, 530.0), 26.1)?;
        let pin = bar(shapes, at(-40.0, 1.0, PIVOT.1 + 28.0), at(40.0, 1.0, PIVOT.1 + 28.0), 6.4)?;
        less(shapes, &body, &[tube, pin])
    })?;
    let pin = at(axle - 34.5, y + 1.0, PIVOT.1 + 28.0);
    car.bolt(part("bolt M12", Look::Steel, group), pin, -Vec3::X, 12.0, 82.0)?;
    car.nut(part("nut M12", Look::Steel, group), pin + Vec3::X * 69.0, Vec3::X, 12.0, 10.0)?;
    car.rod(part("damper tube", Look::Black, group), place(489.5), place(low + 40.0), (26.0, 26.0))?;
    car.rod(part("damper rod", Look::Bright, group), place(low + 40.0), place(high + 34.0), (9.0, 9.0))?;
    let bag = Drawing::soft(
        &[
            (26.2, low),
            (44.0, low),
            (46.0, low + 36.0),
            (60.0, low + 44.0),
            (62.0, low + 70.0),
            (62.0, high - 30.0),
            (56.0, high - 14.0),
            (30.0, high - 14.0),
            (30.0, low + 60.0),
            (26.2, low + 38.0),
        ],
        3.0,
    );
    car.spin(part("air spring", Look::Rubber, group), place(0.0), Vec3::Z, &bag)?;
    let top =
        Drawing::soft(&[(9.2, high - 14.0), (66.0, high - 14.0), (66.0, high - 6.0), (40.0, high), (9.2, high)], 2.0);
    car.spin(part("spring top", Look::Cast, group), place(0.0), Vec3::Z, &top)?;
    for z in [low + 6.0, high - 37.0] {
        let out = if z < 800.0 { 45.0 } else { 62.2 };
        car.tube(part("spring clamp", Look::Steel, group), place(z), place(z + 5.0), out + 2.0, out)?;
    }
    Ok(())
}

/// The two ends of a tie rod between the middles of its joints.
pub fn rod_ends(inside: Vec3, outside: Vec3) -> (Vec3, Vec3) {
    let way = (outside - inside).unit().unwrap_or(Vec3::Y);
    (inside + way * 14.2, outside - way * 17.05)
}

/// The rod that keeps the wheel straight: at the front the tie rod of the steering, at the rear a fixed one.
fn link(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let stage = if group == 1 { Stage::Steering } else { Stage::Suspension };
    let part = |name, look| tag(name, look, stage, group);
    let inside = at(axle - RACK.0, 384.0, RACK.1);
    let outside = at(axle + STEER.0, STEER.1, WHEEL + STEER.2);
    let (from, to) = rod_ends(inside, outside);
    car.rod(part("tie rod", Look::Steel), from, to, (8.0, 8.0))?;
    car.rod(part("rod joint", Look::Steel), inside - Vec3::Y * 12.0, inside + Vec3::Y * 12.0, (16.0, 16.0))?;
    // Its pin stands upright in the arm of the knuckle
    let eye = |over: f64| outside + Vec3::Z * over;
    car.rod(part("rod end", Look::Steel), eye(-10.0), eye(10.0), (17.0, 17.0))?;
    car.rod(part("rod end boot", Look::Rubber), eye(10.0), eye(TIE_EYE.0 - 0.5), (15.0, 9.0))?;
    car.rod(part("rod end pin", Look::Bright), eye(TIE_EYE.0), eye(TIE_EYE.1 + 15.0), (6.5, 6.5))?;
    car.nut(part("nut M12", Look::Steel), eye(TIE_EYE.1), Vec3::Z, 13.0, 10.0)?;
    if group == 2 {
        let foot = at(inside.x, 389.0, 350.0);
        car.rod(part("toe link post", Look::Frame), foot, at(foot.x, foot.y, RACK.1 - 16.3), (15.0, 12.0))?;
    }
    Ok(())
}

fn anti_roll_bar(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let (x, z) = (axle + 322.0, 440.0);
    let end = at(axle + 110.0, 596.0, z);
    let path = [at(end.x, -end.y, z), at(x, -474.0, z), at(x, 474.0, z), end];
    car.hose(part("anti-roll bar", Look::Frame, group), &path, 24.0, 50.0)?;
    car.both(|car| {
        let middle = at(x, 395.0, z);
        let (a, b) = (middle - Vec3::Y * 15.0, middle + Vec3::Y * 15.0);
        car.tube(part("bar bush", Look::Rubber, group), a, b, 19.0, 12.1)?;
        let clamp = Drawing::Corners(vec![
            (x - 34.0, 350.0, 0.0),
            (x + 34.0, 350.0, 0.0),
            (x + 27.0, z + 25.0, 20.0),
            (x - 27.0, z + 25.0, 20.0),
        ]);
        let clamp = [clamp, Drawing::circle((x, z), 19.1)];
        car.plate(part("bar clamp", Look::Cast, group), Axis::Y, &clamp, a.y + 1.0, b.y - 1.0)?;
        let foot = at(end.x, end.y, PIVOT.1 + 10.0);
        car.rod(part("bar link", Look::Steel, group), foot + Vec3::Z * 10.0, at(foot.x, foot.y, z - 22.0), (6.0, 6.0))?;
        car.rod(part("link joint", Look::Steel, group), foot, foot + Vec3::Z * 10.0, (13.0, 13.0))?;
        car.rod(
            part("link joint", Look::Steel, group),
            at(foot.x, foot.y, z - 22.0),
            at(foot.x, foot.y, z - 12.2),
            (13.0, 13.0),
        )
    })
}

/// Rack, motor, column and steering wheel.
pub fn steering(car: &mut Car) -> Result<()> {
    // The field for the controls in a spoke of the wheel, smaller by `less`
    let keys = |side: f64, less: f64| {
        let (low, high) = ((-9.0 + less, 93.0 + less), (13.0 - less, 141.0 - less));
        let (from, to) = if side < 0.0 { (-high.1, -low.1) } else { (low.1, high.1) };
        Drawing::rectangle((low.0, from), (high.0, to), 6.0 - less)
    };
    let part = |name, look| tag(name, look, Stage::Steering, 0);
    let (x, z) = (FRONT - RACK.0, RACK.1);
    car.tube(part("rack housing", Look::Cast), at(x, -RACK_HOUSING, z), at(x, RACK_HOUSING, z), 25.0, 13.2)?;
    car.rod(part("rack", Look::Bright), at(x, -372.0, z), at(x, 372.0, z), (13.0, 13.0))?;
    car.both(|car| {
        let near = RACK_HOUSING + 0.2;
        let mut boot = vec![(13.2, near), (23.0, near)];
        boot.extend((0..13).map(|i| (if i % 2 == 0 { 24.8 } else { 19.5 }, near + 3.8 + 7.8 * f64::from(i))));
        boot.extend([(15.0, 366.0), (13.2, 366.0)]);
        car.spin(part("rack boot", Look::Rubber), at(x, 0.0, z), Vec3::Y, &Drawing::sharp(&boot))?;
        let ring =
            [Drawing::rectangle((x - 33.0, z - 33.0), (x + 33.0, z + 33.0), 12.0), Drawing::circle((x, z), 25.1)];
        car.plate(part("rack clamp", Look::Cast), Axis::Y, &ring, 200.0, 224.0)?;
        car.rod(part("rack foot", Look::Cast), at(x - 118.0, 212.0, z), at(x - 33.0, 212.0, z), (12.0, 12.0))?;
        // It stands on the cross member of the subframe
        car.rod(
            part("rack post", Look::Cast),
            at(x - 106.0, 212.0, 346.0),
            at(x - 106.0, 212.0, z - 12.0),
            (12.0, 12.0),
        )
    })?;
    let motor = at(x - 43.1, 100.0, z);
    car.rod(part("steering motor", Look::Black), motor, motor + Vec3::Y * 100.0, (18.0, 18.0))?;
    let [low, bend, high] = COLUMN.map(|(x, y, z)| at(x, y, z));
    car.rod(
        part("pinion housing", Look::Cast),
        at(low.x, low.y, z + 25.05),
        at(low.x, low.y, low.z - JOINT),
        (24.0, 20.0),
    )?;
    let wheel = at(STEERING_WHEEL.0, STEERING_WHEEL.1, STEERING_WHEEL.2);
    let axis = (wheel - high).unit().unwrap_or(Vec3::X);
    let near = JOINT + 0.1;
    for (from, to, less, radius) in [(low, bend, near, 10.0), (bend, high, near, 11.0), (high, wheel, 34.05, 13.0)] {
        let way = (to - from).unit().unwrap_or(Vec3::X);
        car.rod(part("steering shaft", Look::Steel), from + way * near, to - way * less, (radius, radius))?;
    }
    let ball =
        Drawing::Corners(vec![(0.0, -JOINT, 0.0), (JOINT, -JOINT, JOINT), (JOINT, JOINT, JOINT), (0.0, JOINT, 0.0)]);
    for corner in [low, bend, high] {
        car.spin(part("universal joint", Look::Bright), corner, Vec3::Y, &ball)?;
    }
    // The last shaft runs in a bearing that hangs from the cross tube behind the dash
    let (from, to) = (high + axis * 30.0, high + axis * 88.0);
    car.tube(part("column bearing", Look::Cast), from, to, 24.0, 13.1)?;
    car.shape(part("column bracket", Look::Frame), |shapes| {
        let (tube, middle) = (at(CROSS_TUBE.0, wheel.y, CROSS_TUBE.1), (from + to) / 2.0);
        let across = (middle - tube).unit().unwrap_or(Vec3::X).cross(Vec3::Y) * 18.0;
        let corners = [tube - across, middle - across, middle + across, tube + across];
        let strip = Drawing::sharp(&corners.map(|p| (p.x, p.z)));
        let strip = push(shapes, Axis::Y, &[strip], wheel.y - 20.0, wheel.y + 20.0)?;
        let knives = [
            bar(shapes, tube - Vec3::Y * 30.0, tube + Vec3::Y * 30.0, CROSS_TUBE.2 + 0.05)?,
            bar(shapes, from - axis * 60.0, to + axis * 60.0, 24.05)?,
        ];
        less(shapes, &strip, &knives)
    })?;
    // A cover goes from the dash to the wheel, with a lever at each side
    let cover = Drawing::Corners(vec![
        (SHROUD - 4.0, -192.0, 0.0),
        (SHROUD, -192.0, 0.0),
        (SHROUD, -36.0, 9.0),
        (13.3, -36.0, 0.0),
        (13.3, -40.0, 0.0),
        (SHROUD - 4.0, -40.0, 5.0),
    ]);
    car.spin(part("column cover", Look::Black), wheel, axis, &cover)?;
    for side in [-1.0, 1.0] {
        let root = wheel - axis * 78.0 + Vec3::Y * (side * (SHROUD + 0.1));
        car.rod(part("column lever", Look::Black), root, root + Vec3::Y * (side * 112.0) - Vec3::Z * 6.0, (6.0, 4.5))?;
    }
    // The wheel lies square to the last shaft. In its own frame `x` goes down, `y` to the side and `z` towards the driver
    let turn = axis.x.atan2(axis.z);
    let own = |car: &mut Car, tag: Tag, make: &dyn Fn(&mut Shapes) -> Result<Body>| {
        car.made(tag, tag.name, wheel, |shapes| {
            let made = make(shapes)?;
            turned(shapes, &made, Vec3::ZERO, Vec3::Y, turn)
        })
    };
    // Its grip is an oval of 30 x 34 mm, and it is 375 mm wide
    let grip = |more: f64| Drawing::rectangle((157.5 - more, -17.0 - more), (187.5 + more, 17.0 + more), 15.0 + more);
    car.spin(part("steering wheel rim", Look::Black), wheel, axis, &grip(0.0))?;
    let cushion = |more: f64| Drawing::rectangle((-55.0 - more, -77.5 - more), (60.0 + more, 77.5 + more), 32.0 + more);
    own(car, part("steering wheel pad", Look::Trim), &|shapes| {
        let pad = push(shapes, Axis::Z, &[cushion(0.0)], -34.0, 14.0)?;
        round(shapes, &pad, 12.0, |p| p.z > 13.9)
    })?;
    own(car, part("steering wheel spokes", Look::Rail), &|shapes| {
        let ring = lathe(shapes, Vec3::Z, &grip(0.2))?;
        let half = [
            (-16.0, 168.0, 0.0),
            (20.0, 168.0, 0.0),
            (20.0, 82.0, 8.0),
            (64.0, 82.0, 34.0),
            (64.0, 16.0, 10.0),
            (168.0, 14.0, 0.0),
        ];
        let mut spokes = vec![(-59.0, 82.0, 34.0), (-16.0, 82.0, 8.0)];
        spokes.extend(half);
        let other: Vec<_> = spokes.iter().rev().map(|(x, y, soft)| (*x, -y, *soft)).collect();
        spokes.extend(other);
        let spokes = push(shapes, Axis::Z, &[Drawing::Corners(spokes), cushion(0.2)], -8.0, 5.0)?;
        // A field with controls is sunk into each level spoke
        let fields = [keys(-1.0, 0.0), keys(1.0, 0.0)];
        let fields = fields.map(|field| push(shapes, Axis::Z, &[field], 0.0, 9.0));
        let [left, right] = fields;
        less(shapes, &spokes, &[ring, left?, right?])
    })?;
    for side in [-1.0, 1.0] {
        let tag = part("steering wheel controls", Look::Black);
        car.shape(tag, |shapes| {
            let field = push(shapes, Axis::Z, &[keys(side, 0.3)], 0.0, 3.5)?;
            let field = turned(shapes, &field, Vec3::ZERO, Vec3::Y, turn)?;
            shifted(shapes, &field, wheel)
        })?;
    }
    Ok(())
}
