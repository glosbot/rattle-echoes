// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two seats in front, a bench for three in the rear, and the belts.
//!
//! A cushion is drawn in its side view, with soft corners, and pushed across; then its ends are rounded. Its own frame
//! lies flat: `x` runs along it, `y` across, and `z` from the shell below it towards the person.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::plan::{DOORS, FLOOR, REAR_FLOOR, SEAT, SEAT_BARS};
use crate::solids::{bar, cube, less, push, round, shifted, turned};
use echoes_kernel::{Body, Result, Shapes, Vec3};
use std::f64::consts::FRAC_PI_2;

/// The upper face of the beams on which the seats stand.
const STAND: f64 = FLOOR.1 + 38.0;
/// Seats lean back by this angle, the back of a front seat and that of the bench by these.
const LIE: f64 = 0.07;
const BACK: f64 = 0.25;
const BENCH: f64 = 0.2;
/// Half of the width of a front seat, of the calm part in its middle, and of a place on the bench.
const WIDE: f64 = 240.0;
const CALM: f64 = 164.0;
const PLACE: f64 = 199.5;
/// So far a headrest stands above its back, and how it leans: a little more upright than the backs.
const ABOVE: f64 = 42.0;
/// From here on a cushion of the bench rises to the back, by so much for each millimetre.
const RISE: Flat = (90.0, 0.142);
const HEAD: f64 = 0.18 - FRAC_PI_2;

/// Where a frame lies in the car: its origin in the side view, and the angle by which it is turned about the `y` axis.
#[derive(Clone, Copy)]
struct Lean {
    origin: Flat,
    turn: f64,
}

/// A corner of an outline: its place, and how round it is.
type Corner = (f64, f64, f64);

/// A soft cover in the frame of its seat.
struct Pad<'a> {
    /// Its side view, from the lower corner in front over its upper side to the lower corner behind.
    outline: &'a [Corner],
    /// From here to there across the seat.
    across: Flat,
    /// How round its two sides are.
    ends: Flat,
}

impl Lean {
    /// The place in the side view of the car for one along the frame and above it.
    fn spot(self, along: f64, above: f64) -> Flat {
        let (sin, cos) = self.turn.sin_cos();
        (self.origin.0 + along * cos + above * sin, self.origin.1 - along * sin + above * cos)
    }

    /// The same as a point of the car.
    fn point(self, along: f64, y: f64, above: f64) -> Vec3 {
        let (x, z) = self.spot(along, above);
        at(x, y, z)
    }

    /// A body that is made in the frame, put to its place. The same `key` stands for the same shape.
    fn put(
        self,
        car: &mut Car,
        tag: Tag,
        key: &str,
        y: f64,
        make: impl FnOnce(&mut Shapes) -> Result<Body>,
    ) -> Result<()> {
        car.made(tag, &format!("{} {key} {:.4}", tag.name, self.turn), self.point(0.0, y, 0.0), |shapes| {
            let made = make(shapes)?;
            turned(shapes, &made, Vec3::ZERO, Vec3::Y, self.turn)
        })
    }

    fn pad(self, car: &mut Car, tag: Tag, y: f64, Pad { outline, across, ends }: &Pad) -> Result<()> {
        self.put(car, tag, &format!("{:.0}", across.0), y, |shapes| {
            let drawing = Drawing::Corners(outline.to_vec());
            let mut body = push(shapes, Axis::Y, &[drawing], across.0, across.1)?;
            for (side, radius) in [(across.0, ends.0), (across.1, ends.1)] {
                body = round(shapes, &body, radius, |p| (p.y - side).abs() < 1e-6 && p.z > 0.5)?;
            }
            Ok(body)
        })
    }

    /// A hollow shell that is open towards the person: `outline` for so much less at all sides, how deep it is, and how
    /// round its edge. The space in it stays inside of that round edge without one of its own.
    fn tray(self, car: &mut Car, tag: Tag, y: f64, outline: impl Fn(f64) -> Drawing, (deep, edge): Flat) -> Result<()> {
        self.put(car, tag, "", y, |shapes| tray_of(shapes, outline, (deep, edge)))
    }

    /// The height at a place along the car of the line that runs so far above the frame.
    fn height(self, x: f64, above: f64) -> f64 {
        let (sin, cos) = self.turn.sin_cos();
        let along = (x - self.origin.0 - above * sin) / cos;
        self.spot(along, above).1
    }
}

/// The shell of `Lean::tray` in its own frame.
fn tray_of(shapes: &mut Shapes, outline: impl Fn(f64) -> Drawing, (deep, edge): Flat) -> Result<Body> {
    let whole = push(shapes, Axis::Z, &[outline(0.0)], -deep, 0.0)?;
    let whole = round(shapes, &whole, edge, |p| (p.z + deep).abs() < 1e-6)?;
    let space = push(shapes, Axis::Z, &[outline(0.4 * edge)], 0.32 * edge - deep, 10.0)?;
    less(shapes, &whole, &[space])
}

/// All seats.
pub fn build(car: &mut Car) -> Result<()> {
    car.both(|car| {
        front(car)?;
        belt(car)
    })?;
    bench(car)
}

/// The headrest over a back that ends at `top`, with its two posts.
fn headrest(car: &mut Car, group: u32, back: Lean, y: f64, top: f64) -> Result<()> {
    let part = |name, look| tag(name, look, Stage::Seats, group);
    let own = Lean { origin: back.spot(top + ABOVE, 0.0), turn: HEAD };
    let outline = [
        (0.0, -22.0, 26.0),
        (6.0, 60.0, 26.0),
        (90.0, 68.0, 150.0),
        (164.0, 46.0, 34.0),
        (156.0, -24.0, 30.0),
        (70.0, -28.0, 160.0),
    ];
    own.put(car, part("headrest", Look::Leather), "", y, |shapes| {
        let body = push(shapes, Axis::Y, &[Drawing::Corners(outline.to_vec())], -120.0, 120.0)?;
        round(shapes, &body, 25.0, |p| p.y.abs() > 119.9)
    })?;
    for side in [-46.0, 46.0] {
        let (low, high) = (back.point(top + 0.2, y + side, 22.0), own.point(2.6, y + side, 20.0));
        car.rod(part("headrest post", Look::Rail), low, high, (6.0, 6.0))?;
    }
    Ok(())
}

/// The walls below a leaning seat, from `low` up to its tray, which is `deep`.
fn skirt(car: &mut Car, tag: Tag, lie: Lean, (low, deep): Flat, outline: impl Fn(f64) -> Drawing) -> Result<()> {
    car.shape(tag, |shapes| {
        let walls = push(shapes, Axis::Z, &[outline(0.0), outline(4.0)], low, lie.origin.1 + 40.0)?;
        let above = cube(shapes, (-600.0, -900.0, -deep - 0.2), (600.0, 900.0, 300.0))?;
        let above = turned(shapes, &above, Vec3::ZERO, Vec3::Y, lie.turn)?;
        let above = shifted(shapes, &above, lie.point(0.0, 0.0, 0.0))?;
        less(shapes, &walls, &[above])
    })
}

fn front(car: &mut Car) -> Result<()> {
    let group = 1;
    let part = |name, look| tag(name, look, Stage::Seats, group);
    let y = SEAT.0;
    let lie = Lean { origin: (1_430.0, 650.0), turn: LIE };
    let rest = Lean { origin: (1_668.0, 712.0), turn: BACK - FRAC_PI_2 };
    let (deep, top) = (58.0, 556.0);
    let (from, to) = (SEAT_BARS[0] - 40.0, SEAT_BARS[1] + 60.0);
    for side in [-196.0, 196.0] {
        let y = y + side;
        let rail = |low: f64, high: f64, half: f64| [Drawing::rectangle((y - half, low), (y + half, high), 2.0)];
        car.plate(part("seat rail", Look::Steel), Axis::X, &rail(STAND, STAND + 14.0, 22.0), from, to)?;
        let slide = rail(STAND + 14.2, STAND + 26.0, 15.0);
        car.plate(part("seat slide", Look::Bright), Axis::X, &slide, from + 30.0, to - 30.0)?;
        // Two links lift the seat, inside of the walls below it
        for x in [SEAT_BARS[0] + 70.0, SEAT_BARS[1] - 90.0] {
            let high = |x: f64| lie.height(x, -deep - 0.2);
            let link = [
                (x - 16.0, STAND + 26.2),
                (x + 16.0, STAND + 26.2),
                (x + 46.0, high(x + 46.0)),
                (x + 14.0, high(x + 14.0)),
            ];
            let inner = y - 6.0 * side.signum();
            car.plate(part("seat link", Look::Frame), Axis::Y, &[Drawing::sharp(&link)], inner - 4.0, inner + 4.0)?;
        }
    }
    let tray = |less: f64| Drawing::rectangle((-236.0 + less, less - WIDE), (214.0 - less, WIDE - less), 46.0 - less);
    lie.tray(car, part("seat pan", Look::Black), y, tray, (deep, 28.0))?;
    skirt(car, part("seat base", Look::Black), lie, (STAND + 26.2, deep), |less| {
        Drawing::rectangle((1_232.0 + less, y - 208.0 + less), (1_606.0 - less, y + 208.0 - less), 30.0 - less)
    })?;
    let motor = lie.point(-20.0, y, -deep - 24.2);
    car.rod(part("seat motor", Look::Frame), motor - Vec3::Y * 60.0, motor + Vec3::Y * 60.0, (24.0, 24.0))?;
    let leather = |name| part(name, Look::Leather);
    let seat = [
        (-240.0, 0.0, 0.0),
        (-240.0, 74.0, 46.0),
        (-60.0, 90.0, 500.0),
        (90.0, 78.0, 500.0),
        (216.0, 82.0, 22.0),
        (216.0, 0.0, 0.0),
    ];
    lie.pad(car, leather("seat cushion"), y, &Pad { outline: &seat, across: (-CALM, CALM), ends: (13.0, 13.0) })?;
    let raised = [
        (-232.0, 0.0, 0.0),
        (-232.0, 72.0, 44.0),
        (-120.0, 98.0, 260.0),
        (60.0, 120.0, 300.0),
        (146.0, 104.0, 120.0),
        (212.0, 62.0, 30.0),
        (212.0, 0.0, 0.0),
    ];
    let back = [
        (14.0, 0.0, 0.0),
        (14.0, 62.0, 30.0),
        (140.0, 82.0, 300.0),
        (330.0, 60.0, 500.0),
        (top, 72.0, 34.0),
        (top, 0.0, 0.0),
    ];
    rest.pad(
        car,
        leather("seat back"),
        y,
        &Pad { outline: &back, across: (-CALM + 14.0, CALM - 14.0), ends: (13.0, 13.0) },
    )?;
    let full = [
        (18.0, 0.0, 0.0),
        (18.0, 92.0, 40.0),
        (120.0, 116.0, 220.0),
        (330.0, 100.0, 500.0),
        (538.0, 66.0, 48.0),
        (538.0, 0.0, 0.0),
    ];
    for side in [-1.0, 1.0] {
        let place = |inner: f64, outer: f64| {
            let (inner, outer) = (side * (inner + 0.5), side * outer);
            let (soft, softer) = (18.0, 34.0);
            if side > 0.0 { ((inner, outer), (soft, softer)) } else { ((outer, inner), (softer, soft)) }
        };
        let (across, ends) = place(CALM, WIDE - 1.0);
        lie.pad(car, leather("seat bolster"), y, &Pad { outline: &raised, across, ends })?;
        let (across, ends) = place(CALM - 14.0, WIDE - 18.0);
        rest.pad(car, leather("back bolster"), y, &Pad { outline: &full, across, ends })?;
    }
    let shell = |less: f64| {
        Drawing::Corners(vec![
            (-34.0 + less, less - WIDE, 40.0 - less),
            (250.0, less - WIDE, 600.0),
            (top - less, less - 206.0, 62.0 - less),
            (top - less, 206.0 - less, 62.0 - less),
            (250.0, WIDE - less, 600.0),
            (-34.0 + less, WIDE - less, 40.0 - less),
        ])
    };
    rest.tray(car, part("seat back shell", Look::Trim), y, shell, (36.0, 24.0))?;
    rest.put(car, part("map pocket", Look::Cloth), "", y, |shapes| {
        push(shapes, Axis::Z, &[Drawing::rectangle((60.0, -150.0), (290.0, 150.0), 26.0)], -41.0, -36.2)
    })?;
    headrest(car, group, rest, y, top)?;
    // A cover at each side joins the seat and its back, and its cap covers the joint on which the back turns
    let joint = rest.spot(10.0, -14.0);
    let cover = Drawing::Corners(vec![
        (1_214.0, 610.0, 24.0),
        (1_218.0, 668.0, 24.0),
        (1_540.0, 652.0, 160.0),
        (joint.0 - 48.0, joint.1 + 42.0, 30.0),
        (joint.0 + 30.0, joint.1 + 42.0, 30.0),
        (joint.0 + 22.0, 620.0, 50.0),
        (1_600.0, 578.0, 60.0),
        (1_260.0, 594.0, 60.0),
    ]);
    for side in [-1.0, 1.0] {
        let near = y + side * (WIDE + 0.3);
        let far = near + side * 9.0;
        car.shape(part("seat side cover", Look::Black), |shapes| {
            let made = push(shapes, Axis::Y, std::slice::from_ref(&cover), near.min(far), near.max(far))?;
            round(shapes, &made, 5.0, |p| (p.y - far).abs() < 1e-6)
        })?;
        let cap = |out: f64| at(joint.0, far + side * out, joint.1);
        car.rod(part("back joint", Look::Rail), cap(0.2), cap(4.0), (24.0, 24.0))?;
    }
    // The buckle stands beside the seat, near the middle of the car, on a strap from the side cover
    let near = y - WIDE - 9.5;
    car.soft(part("belt buckle", Look::Black), (1_584.0, near - 20.0, 640.0), (1_622.0, near, 758.0), 5.0)?;
    car.soft(part("buckle button", Look::Accent), (1_592.0, near - 15.0, 758.2), (1_614.0, near - 5.0, 762.0), 1.5)
}

fn bench(car: &mut Car) -> Result<()> {
    let group = 2;
    let part = |name, look| tag(name, look, Stage::Seats, group);
    let lie = Lean { origin: (2_350.0, 658.0), turn: LIE };
    let rest = Lean { origin: (2_664.0, 730.0), turn: BENCH - FRAC_PI_2 };
    let (deep, top) = (54.0, 540.0);
    let step = 2.0 * PLACE + 0.5;
    let half = 1.5 * step - 0.25;
    // It ends before the riser of the floor
    let tray = |less: f64| Drawing::rectangle((-240.0 + less, less - half), (194.0 - less, half - less), 40.0 - less);
    lie.tray(car, part("bench pan", Look::Black), 0.0, tray, (deep, 26.0))?;
    for y in [-480.0, -160.0, 160.0, 480.0] {
        for x in [SEAT_BARS[2] + 28.0, SEAT_BARS[3]] {
            let foot = [
                Drawing::rectangle((x - 20.0, y - 24.0), (x + 20.0, y + 24.0), 4.0),
                Drawing::rectangle((x - 16.0, y - 20.0), (x + 16.0, y + 20.0), 2.0),
            ];
            // The seat is lowest over the rear edge of the foot
            car.plate(part("bench foot", Look::Frame), Axis::Z, &foot, STAND, lie.height(x + 20.0, -deep - 0.2))?;
        }
    }
    skirt(car, part("bench base", Look::Black), lie, (STAND + 2.8, deep), |less| {
        Drawing::rectangle((2_128.0 + less, less - half + 28.0), (2_500.0 - less, half - 28.0 - less), 30.0 - less)
    })?;
    let seat = [
        (-246.0, 0.0, 0.0),
        (-246.0, 78.0, 46.0),
        (-70.0, 94.0, 500.0),
        (RISE.0, 84.0, 500.0),
        (RISE.0 + 162.0, 84.0 + 162.0 * RISE.1, 20.0),
        (218.0, 0.0, 0.0),
    ];
    // Below the back lies the step of the floor, so the cushion comes up to it and closes the joint
    let back = [
        (0.0, 0.0, 0.0),
        (0.0, 64.0, 20.0),
        (150.0, 80.0, 300.0),
        (330.0, 62.0, 500.0),
        (top, 72.0, 34.0),
        (top, 0.0, 0.0),
    ];
    // The backs turn on a tube that both covers at the sides carry
    let axle = (22.0, -10.5);
    let shell = |less: f64| Drawing::rectangle((less, less - PLACE), (top - less, PLACE - less), 36.0 - less);
    let across = (-PLACE, PLACE);
    for i in -1..=1 {
        let y = f64::from(i) * step;
        lie.pad(car, part("bench cushion", Look::Leather), y, &Pad { outline: &seat, across, ends: (20.0, 20.0) })?;
        rest.pad(car, part("bench back", Look::Leather), y, &Pad { outline: &back, across, ends: (20.0, 20.0) })?;
        rest.put(car, part("bench back shell", Look::Carpet), "", y, |shapes| {
            let tray = tray_of(shapes, shell, (28.0, 20.0))?;
            let place = |y: f64| at(axle.0, y, axle.1);
            let hole = bar(shapes, place(-2.0 * PLACE), place(2.0 * PLACE), 8.3)?;
            less(shapes, &tray, &[hole])
        })?;
        headrest(car, group, rest, y, top)?;
        // Each place has one buckle, and on its other side the eye on which the belt ends. Both lie on the cushion before
        // the back
        let height = |along: f64| 84.2 + (along - RISE.0) * RISE.1;
        lie.put(car, part("belt buckle", Look::Black), "bench", y + 96.0, |shapes| {
            let (one, two) = (174.0, 222.0);
            let side = [(one, height(one)), (two, height(two)), (two, height(two) + 21.0), (one, height(one) + 15.0)];
            let block = push(shapes, Axis::Y, &[Drawing::sharp(&side)], -14.0, 14.0)?;
            round(shapes, &block, 4.0, |p| p.z > height(p.x) + 1.0)
        })?;
        lie.put(car, part("belt anchor", Look::Steel), "", y - 96.0, |shapes| {
            let (eye, slot) = (Drawing::rectangle((-24.0, -17.0), (24.0, 17.0), 9.0), ((-17.0, -11.0), (-10.0, 11.0)));
            let plate = push(shapes, Axis::Z, &[eye, Drawing::rectangle(slot.0, slot.1, 3.0)], 0.0, 3.0)?;
            let plate = turned(shapes, &plate, Vec3::ZERO, Vec3::Y, -RISE.1.atan())?;
            shifted(shapes, &plate, at(198.0, 0.0, height(198.0)))
        })?;
    }
    let end = half + 0.2;
    car.tube(
        part("bench hinge tube", Look::Steel),
        rest.point(axle.0, -end, axle.1),
        rest.point(axle.0, end, axle.1),
        8.0,
        5.5,
    )?;
    let joint = rest.spot(axle.0, axle.1);
    let floor = REAR_FLOOR.1 + 0.3;
    let cover = Drawing::Corners(vec![
        (2_130.0, 616.0, 24.0),
        (2_134.0, 676.0, 24.0),
        (2_520.0, 658.0, 160.0),
        (joint.0 - 48.0, joint.1 + 42.0, 30.0),
        (joint.0 + 20.0, joint.1 + 42.0, 26.0),
        (joint.0 + 14.0, floor, 8.0),
        (2_610.0, floor, 16.0),
        (2_548.0, 596.0, 30.0),
        (2_200.0, 604.0, 60.0),
    ]);
    for side in [-1.0, 1.0] {
        let (near, far) = (side * (half + 0.3), side * (half + 7.0));
        car.shape(part("bench side cover", Look::Black), |shapes| {
            let made = push(shapes, Axis::Y, std::slice::from_ref(&cover), near.min(far), near.max(far))?;
            round(shapes, &made, 4.0, |p| (p.y - far).abs() < 1e-6)
        })?;
    }
    Ok(())
}

/// The belt of a front seat, rolled up at the pillar.
fn belt(car: &mut Car) -> Result<()> {
    let part = |name, look| tag(name, look, Stage::Seats, 3);
    let x = DOORS.1;
    car.soft(part("belt reel", Look::Black), (x - 34.0, 717.7, 590.0), (x + 34.0, 771.7, 650.0), 6.0)?;
    let band = |points: &[Flat]| {
        let mut outline: Vec<Flat> = points.to_vec();
        outline.extend(points.iter().rev().map(|(y, z)| (y + 1.4, *z)));
        Drawing::sharp(&outline)
    };
    car.plate(
        part("belt", Look::Belt),
        Axis::X,
        &[band(&[(767.4, 650.4), (767.4, 1_130.0), (699.0, 1_409.0)])],
        x - 24.0,
        x + 24.0,
    )?;
    car.plate(
        part("belt", Look::Belt),
        Axis::X,
        &[band(&[(761.4, 650.4), (761.4, 1_130.0), (693.0, 1_409.0)])],
        x - 24.0,
        x + 24.0,
    )?;
    car.soft(part("belt loop", Look::Black), (x - 32.0, 684.0, 1_409.3), (x + 32.0, 710.0, 1_435.3), 5.0)?;
    // It hangs on a bolt in the pillar, through its cover
    let cover = crate::pillars::middle_cover(1_415.0)?.min(crate::pillars::middle_cover(1_433.0)?) - 0.2;
    car.rod(part("belt bolt", Look::Steel), at(x, 710.2, 1_424.0), at(x, cover, 1_424.0), (9.0, 9.0))?;
    car.soft(part("belt tongue", Look::Frame), (x - 26.0, 756.1, 900.0), (x + 26.0, 761.1, 960.0), 1.5)?;
    Ok(())
}
