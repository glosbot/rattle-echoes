// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Hubs, brakes, rims and tyres.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::kit::{Car, Stage, tag};
use crate::looks::Look;
use crate::plan::{BEARING, CALIPER, DISC, FRONT, NUTS, REAR, TRACK, TYRE, WHEEL};
use crate::solids::{bar, lathe, less, one, push, round};
use echoes_kernel::{Result, Shapes, Vec3};
use std::f64::consts::TAU;

/// The disc runs between these places.
const RUN: (f64, f64) = (772.0, 798.0);
/// The pads run on a ring of the disc from here to its edge.
const RING: f64 = DISC - 45.0;
/// The wheel lies at the disc here.
const FACE: f64 = 820.0;
/// The nuts sit here.
const PAD: f64 = FACE + 32.0;

fn studs() -> impl Iterator<Item = Flat> {
    (0..NUTS.0).map(|i| {
        let turn = (i as f64 + 0.5) / NUTS.0 as f64 * TAU;
        (NUTS.1 * turn.cos(), NUTS.1 * turn.sin())
    })
}

/// A place in a side view by its angle in degrees and its distance from the axis.
fn polar(angle: f64, radius: f64) -> Flat {
    let turn = angle.to_radians();
    (radius * turn.cos(), radius * turn.sin())
}

/// Hubs, discs, calipers and pads. The group is 1 at the front and 2 at the rear.
pub fn brakes(car: &mut Car) -> Result<()> {
    for (axle, group) in [(FRONT, 1), (REAR, 2)] {
        car.both(|car| corner(car, axle, group))?;
    }
    Ok(())
}

/// The corners of a brake hose from the caliper to the body, behind the axle.
pub const HOSE: [(f64, f64, f64); 4] =
    [(172.0, 741.5, 502.0), (172.0, 700.0, 512.0), (160.0, 580.0, 560.0), (150.0, 500.0, 570.0)];

fn corner(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let part = |name, look| tag(name, look, Stage::Brakes, group);
    let axis = at(axle, 0.0, WHEEL);
    let ((from, to), radius) = BEARING;
    car.tube(part("wheel bearing", Look::Bright), axis + Vec3::Y * from, axis + Vec3::Y * to, radius - 0.1, 30.1)?;
    let ends = |y: f64| at(0.0, y, 0.0);
    car.made(part("hub", Look::Steel), "hub", axis, |shapes| {
        let neck = [Drawing::circle((0.0, 0.0), 30.0), Drawing::circle((0.0, 0.0), 15.2)];
        let neck = push(shapes, Axis::Y, &neck, BEARING.0.0 - 2.0, 802.0)?;
        let mut flange = vec![Drawing::circle((0.0, 0.0), 78.0), Drawing::circle((0.0, 0.0), 15.2)];
        flange.extend(studs().map(|at| Drawing::circle(at, 7.0)));
        let flange = push(shapes, Axis::Y, &flange, 800.0, 814.0)?;
        one(shapes, &[neck, flange])
    })?;
    car.nut(part("axle nut", Look::Steel), axis + Vec3::Y * 814.0, Vec3::Y, 30.0, 10.0)?;
    // The dark middle of the disc lies on the vanes and carries the ring that the pads run on
    car.made(part("brake disc hat", Look::Black), "brake disc hat", axis, |shapes| {
        let hat = Drawing::sharp(&[
            (38.0, FACE),
            (38.0, 814.0),
            (80.0, 814.0),
            (80.0, RUN.1 - 7.0),
            (RING - 0.3, RUN.1 - 7.0),
            (RING - 0.3, RUN.1 - 0.5),
            (90.0, RUN.1 - 0.5),
            (90.0, FACE),
        ]);
        let hat = lathe(shapes, Vec3::Y, &hat)?;
        let holes = studs().map(|(x, z)| bar(shapes, at(x, 810.0, z), at(x, 825.0, z), 7.3));
        let holes = holes.collect::<Result<Vec<_>>>()?;
        less(shapes, &hat, &holes)
    })?;
    car.made(part("brake disc", Look::Iron), "brake disc", axis, |shapes| {
        let ring = |radius: f64| [Drawing::circle((0.0, 0.0), DISC), Drawing::circle((0.0, 0.0), radius)];
        let mut bodies = vec![
            push(shapes, Axis::Y, &ring(RING), RUN.1 - 8.0, RUN.1)?,
            push(shapes, Axis::Y, &ring(104.0), RUN.0, RUN.0 + 8.0)?,
        ];
        for i in 0..36 {
            let turn = f64::from(i) * 10.0;
            let vane = [
                polar(turn - 1.6, 106.0),
                polar(turn + 1.6, 106.0),
                polar(turn + 1.0, DISC - 2.0),
                polar(turn - 1.0, DISC - 2.0),
            ];
            bodies.push(push(shapes, Axis::Y, &[Drawing::sharp(&vane)], RUN.0 + 7.0, RUN.1 - 7.0)?);
        }
        one(shapes, &bodies)
    })?;
    for (x, z) in studs() {
        car.rod(
            part("wheel stud", Look::Zinc),
            at(axle + x, 799.0, WHEEL + z),
            at(axle + x, PAD + 16.0, WHEEL + z),
            (6.9, 6.9),
        )?;
    }
    let sector = |low: f64, high: f64, half: f64, soft: f64| {
        Drawing::soft(
            &[
                polar(-half, low),
                polar(-half, high),
                polar(-half / 3.0, high * 1.03),
                polar(half / 3.0, high * 1.03),
                polar(half, high),
                polar(half, low),
            ],
            soft,
        )
    };
    car.made(part("brake caliper", Look::Caliper), "brake caliper", axis, |shapes| {
        let block = push(shapes, Axis::Y, &[sector(118.0, 203.0, 25.0, 9.0)], 742.0, 836.0)?;
        let slot = bar(shapes, ends(RUN.0 - 2.0), ends(RUN.1 + 2.0), DISC + 3.0)?;
        let room = push(shapes, Axis::Y, &[sector(100.0, 187.0, 19.0, 0.0)], 756.0, 814.0)?;
        let window = push(shapes, Axis::Y, &[sector(170.0, 230.0, 11.0, 0.0)], 764.0, 806.0)?;
        let mut knives = vec![slot, room, window];
        for angle in [-9.5, 9.5] {
            let (x, z) = polar(angle, 152.0);
            knives.push(bar(shapes, at(x, 745.0, z), at(x, 757.0, z), 17.1)?);
            knives.push(bar(shapes, at(x, 813.0, z), at(x, 830.0, z), 17.1)?);
        }
        let (x, z) = CALIPER;
        for z in [-z, z] {
            knives.push(bar(shapes, at(x, 740.0, z), at(x, 756.5, z), 6.1)?);
        }
        less(shapes, &block, &knives)
    })?;
    let (x, z) = CALIPER;
    for z in [-z, z] {
        car.bolt(part("bolt M12", Look::Steel), at(axle + x, 718.0, WHEEL + z), -Vec3::Y, 12.0, 37.0)?;
    }
    for angle in [-9.5, 9.5] {
        let (x, z) = polar(angle, 152.0);
        let place = |y: f64| at(axle + x, y, WHEEL + z);
        car.rod(part("brake piston", Look::Bright), place(745.5), place(757.0), (17.0, 17.0))?;
        car.rod(part("brake piston", Look::Bright), place(813.0), place(829.5), (17.0, 17.0))?;
    }
    let shape = |half: f64, low: f64| {
        let points = [polar(-half, low), polar(-half, 184.0), polar(0.0, 186.5), polar(half, 184.0), polar(half, low)];
        Drawing::soft(&points, 5.0).shifted(axle, WHEEL)
    };
    for (plate, lining) in [((757.0, 762.0), (762.0, RUN.0 - 0.2)), ((808.0, 813.0), (RUN.1 + 0.2, 808.0))] {
        car.plate(part("pad plate", Look::Steel), Axis::Y, &[shape(18.0, 124.0)], plate.0, plate.1)?;
        car.plate(part("brake pad", Look::Black), Axis::Y, &[shape(17.0, RING + 4.0)], lining.0, lining.1)?;
    }
    car.hose(part("brake hose", Look::Rubber), &HOSE.map(|(x, y, z)| at(axle + x, y, z)), 5.0, 26.0)
}

/// Rims, tyres and nuts. The group is 1 at the front and 2 at the rear.
pub fn wheels(car: &mut Car) -> Result<()> {
    for (axle, group) in [(FRONT, 1), (REAR, 2)] {
        car.both(|car| {
            let part = |name, look| tag(name, look, Stage::Wheels, group);
            let axis = at(axle, 0.0, WHEEL);
            rim(car, axis, group)?;
            tyre(car, axis, group)?;
            for (x, z) in studs() {
                let face = at(axle + x, PAD, WHEEL + z);
                car.nut(part("wheel nut", Look::Black), face, Vec3::Y, 14.0, 20.0)?;
            }
            // The cap lies 3 mm behind the face, with a joint of 1.5 mm around it
            let (deep, high) = (HUB.1 - SKIN - 6.0, HUB.1 - 3.0);
            let cap = vec![
                (0.0, PAD, 0.0),
                (36.6, PAD, 0.0),
                (36.6, deep, 0.0),
                (35.5, deep, 0.0),
                (35.5, high - 0.6, 2.0),
                (0.0, high, 0.0),
            ];
            car.spin(part("hub cap", Look::Recess), axis, Vec3::Y, &Drawing::Corners(cap))?;
            let (from, to) = valve();
            car.rod(part("tyre valve", Look::Black), axis + from, axis + to, (4.8, 4.0))
        })?;
    }
    Ok(())
}

/// The face of the wheel is flat around the nuts, and from there a cone that comes forward to the rim: distance from the
/// axis and place across the car.
const HUB: Flat = (84.0, 890.0);
const OUTER: Flat = (246.5, 945.0);
/// The faces of the spokes are so thick.
const SKIN: f64 = 6.0;

/// Where the face is, at a distance from the axis.
fn face(radius: f64) -> f64 {
    HUB.1 + (OUTER.1 - HUB.1) * ((radius - HUB.0) / (OUTER.0 - HUB.0)).max(0.0)
}

/// The window behind a spoke, larger by `more` beside the spokes. It ends at a distance from the axis. The spokes are 56
/// wide at the hub and 68 at the rim.
fn window(spoke: f64, more: f64, end: f64) -> Drawing {
    let beside = |from: f64, hand: f64, along: f64, half: f64| {
        let (sin, cos) = from.to_radians().sin_cos();
        let aside = hand * (half - more);
        (along * cos - aside * sin, along * sin + aside * cos)
    };
    let (next, foot, wide) = (spoke + 60.0, 104.0 - more, 34.0 - more);
    let along = (end * end - wide * wide).sqrt();
    let turn = (wide / end).asin().to_degrees();
    let mut corners = vec![(beside(spoke, 1.0, foot, 28.0), 16.0), (beside(spoke, 1.0, along, 34.0), 26.0)];
    corners.extend((1..5).map(|i| (polar(spoke + turn + (60.0 - 2.0 * turn) * f64::from(i) / 5.0, end), 150.0)));
    corners.extend([(beside(next, -1.0, along, 34.0), 26.0), (beside(next, -1.0, foot, 28.0), 16.0)]);
    Drawing::Corners(corners.into_iter().map(|((x, z), radius)| (x, z, radius)).collect())
}

/// The dark body of the wheel with its barrel and its spokes, and the lighter faces that lie on it.
fn rim(car: &mut Car, axis: Vec3, group: u32) -> Result<()> {
    let pockets = |shapes: &mut Shapes, from: f64, radius: f64| {
        let bars = studs().map(|(x, z)| bar(shapes, at(x, from, z), at(x, 960.0, z), radius));
        bars.collect::<Result<Vec<_>>>()
    };
    car.made(tag("rim", Look::Recess, Stage::Wheels, group), "rim", axis, |shapes| {
        let barrel = Drawing::sharp(&[
            (268.0, 712.0),
            (268.0, 719.0),
            (255.0, 723.0),
            (255.0, 742.0),
            (236.0, 758.0),
            (236.0, 798.0),
            (253.0, 814.0),
            (253.0, 930.0),
            (255.0, 938.0),
            (255.0, 957.0),
            (268.0, 961.0),
            (268.0, 968.0),
            (262.0, 968.0),
            (248.0, 955.0),
            (247.0, 817.0),
            (229.0, 801.0),
            (229.0, 755.0),
            (246.0, 742.0),
            (248.0, 725.0),
            (262.0, 712.0),
        ]);
        let front = SKIN + 0.2;
        let spokes = Drawing::sharp(&[
            (37.0, FACE),
            (90.0, FACE),
            (96.0, 845.0),
            (150.0, 862.0),
            (215.0, 884.0),
            (250.0, 900.0),
            (250.0, face(250.0) - front),
            (HUB.0, HUB.1 - front),
            (37.0, HUB.1 - front),
        ]);
        let barrel = lathe(shapes, Vec3::Y, &barrel)?;
        let spokes = lathe(shapes, Vec3::Y, &spokes)?;
        let mut knives = pockets(shapes, PAD, 17.5)?;
        knives.extend(pockets(shapes, 800.0, 7.4)?);
        for i in 0..6 {
            knives.push(push(shapes, Axis::Y, &[window(f64::from(i) * 60.0, 2.5, 240.0)], 800.0, 990.0)?);
        }
        let spokes = less(shapes, &spokes, &knives)?;
        let body = one(shapes, &[barrel, spokes])?;
        let (from, to) = valve();
        let valve = bar(shapes, from, to, 5.2)?;
        less(shapes, &body, &[valve])
    })?;
    car.made(tag("wheel face", Look::Wheel, Stage::Wheels, group), "wheel face", axis, |shapes| {
        let star = Drawing::sharp(&[
            (37.0, HUB.1 - SKIN),
            (HUB.0, HUB.1 - SKIN),
            (OUTER.0, OUTER.1 - SKIN),
            OUTER,
            HUB,
            (37.0, HUB.1),
        ]);
        let star = lathe(shapes, Vec3::Y, &star)?;
        let mut knives = pockets(shapes, PAD, 17.5)?;
        for i in 0..6 {
            knives.push(push(shapes, Axis::Y, &[window(f64::from(i) * 60.0, 0.0, 232.0)], 800.0, 990.0)?);
        }
        let star = less(shapes, &star, &knives)?;
        // The edges of the windows are soft
        let star = round(shapes, &star, 2.5, |middle| {
            let radius = middle.x.hypot(middle.z);
            radius > HUB.0 + 1.0 && radius < OUTER.0 - 1.0 && middle.y > face(radius) - 1.0
        })?;
        // A ring lines the front edge of the barrel
        let ring = Drawing::sharp(&[
            (243.5, 939.0),
            (246.75, 939.0),
            (246.75, 955.2),
            (261.8, 968.25),
            (268.0, 968.25),
            (268.0, 969.5),
            (266.0, 971.5),
            (260.5, 971.5),
            (243.5, 956.5),
        ]);
        let ring = lathe(shapes, Vec3::Y, &ring)?;
        one(shapes, &[star, ring])
    })
}

/// The valve goes through the barrel in the middle of a window, from the tyre to the front.
fn valve() -> (Vec3, Vec3) {
    (at(0.0, 897.0, 260.0), at(0.0, 934.0, 213.0))
}

fn tyre(car: &mut Car, axis: Vec3, group: u32) -> Result<()> {
    let (radius, wide) = TYRE;
    let half = wide / 2.0;
    car.made(tag("tyre", Look::Tyre, Stage::Wheels, group), "tyre", axis, |shapes| {
        let y = |place: f64| TRACK + place;
        let side = |s: f64| {
            let points = [
                (255.3, 116.0),
                (272.0, 117.0),
                (290.0, 126.0),
                (340.0, half),
                (352.0, half),
                (356.0, half - 2.0),
                (396.0, 131.0),
                (radius - 12.0, 116.0),
            ];
            // Two fine rings stand on the side wall
            let mut wall: Vec<Flat> = points[..3].to_vec();
            for (from, up) in [(304.0, 0.24), (372.0, -0.125)] {
                let start = if up > 0.0 { points[2] } else { points[5] };
                let place = |r: f64| start.1 + (r - start.0) * up;
                let (a, b) = (from, from + 1.5);
                wall.extend([(a, place(a)), (a, place(a) + 0.7), (b, place(b) + 0.7), (b, place(b))]);
                wall.extend(if up > 0.0 { &points[3..6] } else { &points[6..] });
            }
            wall.into_iter().map(|(r, place)| (r, y(s * place))).collect::<Vec<_>>()
        };
        let mut profile = side(1.0);
        profile.extend(side(-1.0).into_iter().rev());
        profile.extend([(255.3, y(-100.0)), (290.0, y(-106.0)), (380.0, y(-112.0)), (408.0, y(-96.0))]);
        profile.extend([(408.0, y(96.0)), (380.0, y(112.0)), (290.0, y(106.0)), (255.3, y(100.0))]);
        let mut bodies = vec![lathe(shapes, Vec3::Y, &Drawing::sharp(&profile))?];
        // Five rows of blocks.
        let blocks = 52;
        for (row, (from, to)) in
            [(-127.0, -84.0), (-75.0, -30.0), (-22.0, 22.0), (30.0, 75.0), (84.0, 127.0)].into_iter().enumerate()
        {
            let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
            let outer = (0..blocks).flat_map(|i| {
                let turn = |part: f64| (f64::from(i) + part + shift) / f64::from(blocks) * 360.0;
                let low = radius - 11.0;
                [polar(turn(0.0), low), polar(turn(0.06), radius), polar(turn(0.68), radius), polar(turn(0.74), low)]
            });
            let outer = Drawing::sharp(&outer.collect::<Vec<_>>());
            let ring = [outer, Drawing::circle((0.0, 0.0), 412.0)];
            bodies.push(push(shapes, Axis::Y, &ring, y(from), y(to))?);
        }
        one(shapes, &bodies)
    })
}
