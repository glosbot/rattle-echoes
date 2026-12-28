// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Handles, mirrors, roof rails and wipers.

use crate::drawing::{Axis, Drawing, at};
use crate::form::{cabin, cap, cowl, ease, half_width, hollow, line, screen, sides};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::panels::{cut_of, side};
use crate::plan::{BEHIND, EYE, SHEET};
use crate::skin::{meet, panel, ray, shell};
use crate::solids::{cube, less, push, round, turned};
use crate::windows::foot;
use echoes_kernel::{Result, Shapes, Vec3, common};

fn part(name: &'static str, look: Look, group: u32) -> Tag {
    tag(name, look, Stage::Trim, group)
}

/// Everything small outside.
pub fn build(car: &mut Car) -> Result<()> {
    car.both(|car| {
        handles(car)?;
        roof_rail(car)
    })?;
    // The driver sits on the left, so the glass of the mirrors is turned differently on both sides
    mirror(car, at(EYE.0, EYE.1, EYE.2))?;
    car.left(|car| mirror(car, at(EYE.0, -EYE.1, EYE.2)))?;
    wipers(car)
}

/// The front ends of the two handles of a side.
pub const HANDLES: [f64; 2] = [1_404.0, 2_436.0];

/// The gap around a handle, which is 190 long and 30 high.
const HANDLE_GAP: f64 = 2.75;
/// The pocket goes on so far below the handle. One sees the handle by this dark slot, and the fingers go in there.
const HANDLE_SLOT: f64 = 8.0;

/// The opening in a door for its handle.
pub fn pocket(x: f64, less: f64) -> Drawing {
    let low = line(x) - 74.0 - HANDLE_SLOT;
    let (long, high) = (190.0 + 2.0 * HANDLE_GAP, 30.0 + 2.0 * HANDLE_GAP + HANDLE_SLOT);
    Drawing::rectangle((x + less, low + less), (x + long - less, low + high - less), 15.0 - less)
}

/// A handle lies flush in a pocket of its door, on two levers. Its lower edge is thin, with room for the fingers behind.
fn handles(car: &mut Car) -> Result<()> {
    for (x, group) in HANDLES.into_iter().zip([11, 12]) {
        let low = line(x) - 74.0;
        let rays = side((x - 8.0, x + 204.0), (low - 8.0 - HANDLE_SLOT, low + 44.0));
        let zone = (800.0, 1_100.0);
        // The pocket lies behind the skin of the door, so that nothing of it is in the gap
        let edge = [pocket(x, -2.5), pocket(x, 0.0)];
        let made = cut_of(&mut car.shapes, sides, (-SHEET - 0.25, -34.0), &rays, Axis::Y, &edge, zone)?;
        car.add(part("handle pocket", Look::Black, group), &made)?;
        let made = cut_of(&mut car.shapes, sides, (-30.0, -34.0), &rays, Axis::Y, &[pocket(x, 0.2)], zone)?;
        car.add(part("pocket floor", Look::Black, group), &made)?;
        let (from, up) = (x + HANDLE_GAP, low + HANDLE_GAP);
        let outline = Drawing::rectangle((from, up), (from + 190.0, up + 30.0), 12.25);
        let made = cut_of(&mut car.shapes, sides, (0.0, -12.0), &rays, Axis::Y, &[outline], zone)?;
        let fingers = Drawing::rectangle((x + 12.0, low - 4.0), (x + 184.0, low + 14.0), 8.0);
        let fingers = cut_of(&mut car.shapes, sides, (-5.0, -20.0), &rays, Axis::Y, &[fingers], zone)?;
        let made = less(&car.shapes, &made, &[fingers])?;
        car.add(part("door handle", Look::Paint, group), &made)?;
        for x in [x + 26.0, x + 170.0] {
            let place = |level: f64| meet(sides, &ray(at(x, 800.0, low + 24.0), Vec3::Y), level);
            let (from, to) = (place(-29.4)?, place(-12.4)?);
            car.rod(part("handle lever", Look::Steel, group), from, to, (6.0, 6.0))?;
        }
    }
    Ok(())
}

/// The right mirror on a short arm that stands on the shoulder of the door, outside of the window. Its glass shows the
/// eye the road behind the car.
fn mirror(car: &mut Car, eye: Vec3) -> Result<()> {
    let group = 5;
    let foot = meet(sides, &ray(at(764.0, half_width(764.0) - 58.0, 1_000.0), Vec3::Z), 0.0)?;
    let (near, low) = (foot.y + 4.0, foot.z + 52.0);
    let (far, high) = (near + 190.0, low + 120.0);
    // The rear face looks a little to the driver
    let rear = |y: f64, more: f64| foot.x + 38.0 + more + (y - near) * 0.21;
    // Its glass faces the middle between the way to the eye and the way to the road behind. It leans back a little, and its
    // outer end lies just inside of the housing
    let middle = at(rear(near + 95.0, -20.0), near + 95.0, 0.5 * (low + high));
    let way = |to: Vec3| (to - middle).unit().unwrap_or(Vec3::X);
    let faces = (way(eye) + way(at(BEHIND.0, BEHIND.1, BEHIND.2))).unit().unwrap_or(Vec3::X);
    let slope = -faces.y / faces.x;
    let turned_to = |y: f64| rear(far - 10.0, -1.5) + (y - far + 10.0) * slope;
    let pivot = at(turned_to(middle.y), middle.y, middle.z);
    let strip = |y: (f64, f64), more: (f64, f64)| {
        Drawing::sharp(&[
            (turned_to(y.0) + more.0, y.0),
            (turned_to(y.1) + more.0, y.1),
            (turned_to(y.1) + more.1, y.1),
            (turned_to(y.0) + more.1, y.0),
        ])
    };
    let made = {
        let shapes = &mut car.shapes;
        let plan = Drawing::Corners(vec![
            (foot.x - 32.0, near, 26.0),
            (foot.x - 6.0, far, 25.0),
            (rear(far, 0.0), far, 0.0),
            (rear(near, 0.0), near, 0.0),
        ]);
        // The underside is level over the arm and rises from there to the outer end
        let face = Drawing::Corners(vec![
            (near + 4.0, low, 22.0),
            (near + 92.0, low, 60.0),
            (far - 16.0, low + 24.0, 22.0),
            (far, high - 5.0, 20.0),
            (near + 12.0, high, 25.0),
        ]);
        let block = push(shapes, Axis::Z, &[plan], low - 5.0, high + 5.0)?;
        let front = push(shapes, Axis::X, &[face], foot.x - 60.0, foot.x + 140.0)?;
        let block = common(shapes, &[&block, &front])?;
        round(shapes, &block, 12.0, |p| p.x < rear(p.y, -6.0))?
    };
    let shapes = &mut car.shapes;
    let glass = |shapes: &mut Shapes, less: f64, along: (f64, f64)| {
        let face = Drawing::Corners(vec![
            (near + 12.0 + less, low + 9.0 + less, 16.0 - less),
            (near + 92.0, low + 9.0 + less, 60.0),
            (far - 23.0 - less, low + 30.0 + less, 16.0 - less),
            (far - 10.0 - less, high - 13.0 - less, 16.0 - less),
            (near + 19.0 + less, high - 9.0 - less, 18.0 - less),
        ]);
        let face = push(shapes, Axis::X, &[face], foot.x, foot.x + 140.0)?;
        let strip = push(shapes, Axis::Z, &[strip((near - 5.0, far + 5.0), along)], low - 5.0, high + 5.0)?;
        let glass = common(shapes, &[&face, &strip])?;
        let axis = faces.cross(Vec3::Z).unit().unwrap_or(Vec3::Y);
        turned(shapes, &glass, pivot, axis, faces.z.asin())
    };
    let room = glass(shapes, 0.0, (-0.2, 60.0))?;
    let plate = glass(shapes, 0.5, (0.0, 3.8))?;
    let made = less(shapes, &made, &[room])?;
    // The upper shell is painted, the lower one is dark
    let seam = low + 42.0;
    let upper = cube(shapes, (foot.x - 60.0, near - 9.0, seam), (foot.x + 140.0, far + 9.0, high + 9.0))?;
    let lower = less(shapes, &made, &[upper])?;
    let below = cube(shapes, (foot.x - 60.0, near - 9.0, low - 9.0), (foot.x + 140.0, far + 9.0, seam + 0.3))?;
    let upper = less(shapes, &made, &[below])?;
    // The foot of the arm is a pad on the shoulder, and the arm goes up from there to the level piece of the underside
    let height = foot.z + 22.0;
    let outline = Drawing::rectangle((foot.x - 34.0, height - 23.0), (foot.x + 42.0, height + 21.0), 14.0);
    let rays = side((foot.x - 40.0, foot.x + 48.0), (height - 30.0, height + 26.0));
    let pad = cut_of(shapes, sides, (4.0, 0.3), &rays, Axis::Y, &[outline], (800.0, 1_000.0))?;
    let root = meet(sides, &ray(at(foot.x, 800.0, height), Vec3::Y), 0.0)?;
    let end = (near + 56.0, low - 0.3);
    let turn = (end.1 - height).atan2(end.0 - root.y);
    let section = Drawing::rectangle((foot.x - 25.0, height - 15.0), (foot.x + 33.0, height + 15.0), 11.0);
    let arm = push(shapes, Axis::Y, &[section], root.y - 60.0, root.y + 200.0)?;
    let arm = turned(shapes, &arm, root, Vec3::X, turn)?;
    let rays = side((foot.x - 60.0, foot.x + 70.0), (height - 110.0, height + 70.0));
    let door = panel(shapes, sides, (4.25, -110.0), &[], &rays)?;
    let above = cube(shapes, (foot.x - 90.0, 700.0, end.1), (foot.x + 90.0, 1_300.0, end.1 + 200.0))?;
    let arm = less(shapes, &arm, &[door, above])?;
    car.add(part("mirror housing", Look::Paint, group), &upper)?;
    car.add(part("mirror lower shell", Look::Black, group), &lower)?;
    car.add(part("mirror glass", Look::Bright, group), &plate)?;
    car.add(part("mirror foot", Look::Black, group), &pad)?;
    car.add(part("mirror arm", Look::Black, group), &arm)
}

/// A rail on the roof: its length, width and height, and over which length each end runs out.
const ROOF_RAIL: (f64, f64, f64, f64) = (2_400.0, 35.0, 28.0, 160.0);

/// A rail lies on the roof along its edge. Its ends run out softly on the roof, and it stands on narrow feet.
fn roof_rail(car: &mut Car) -> Result<()> {
    let y = 652.0;
    let (length, wide, tall, runs_out) = ROOF_RAIL;
    let from = 1_155.0;
    let to = from + length;
    // Both faces follow the crown of the roof: half a millimetre above it, and the height of the rail above it. Its upper
    // edges are soft
    let rays = |u: f64, v: f64| ray(at(from + length * u, y + wide * (v - 0.5), 1_500.0), Vec3::Z);
    let high = |u: f64, v: f64| {
        let end = length * u.min(1.0 - u);
        let full = 2.0 + (tall - 2.0) * ease(end, 0.0, runs_out);
        full * (1.0 - 0.16 * (2.0 * v - 1.0).abs().powi(6))
    };
    let whole = shell(&mut car.shapes, cap, (&high, &|_, _| 0.5), (&[], &[]), &rays)?;
    let deck = |x: f64| meet(cap, &ray(at(x, y, 1_500.0), Vec3::Z), 0.5);
    let mut openings = Vec::new();
    let feet = [from + 215.0, 1_960.0, 2_760.0, to - 215.0];
    for (x0, x1) in feet.windows(2).map(|pair| (pair[0] + 27.0, pair[1] - 27.0)) {
        let z = |x: f64, up: f64| deck(x).map(|p| p.z + up);
        let opening = Drawing::Corners(vec![
            (x0, z(x0, 4.0)?, 3.0),
            (x1, z(x1, 4.0)?, 3.0),
            (x1 - 14.0, z(x1 - 14.0, 14.0)?, 5.0),
            (x0 + 14.0, z(x0 + 14.0, 14.0)?, 5.0),
        ]);
        openings.push(push(&mut car.shapes, Axis::Y, &[opening], y - 30.0, y + 30.0)?);
    }
    let made = less(&car.shapes, &whole, &openings)?;
    car.add(part("roof rail", Look::Rail, 6), &made)
}

/// The wipers lie in the hollow before the windscreen.
fn wipers(car: &mut Car) -> Result<()> {
    for (group, y) in [(9, -600.0), (10, 30.0)] {
        // Everything lies in the hollow, below the edge of the bonnet
        let lie = |y: f64, ahead: f64, level: f64| {
            let x = screen(y, foot(y)) - ahead;
            meet(cowl, &ray(at(x, y, 1_100.0), Vec3::Z), level - 16.0 - hollow(y))
        };
        let root = lie(y, 24.0, 0.6)?;
        car.rod(part("wiper shaft", Look::Black, group), root, root + at(0.0, 0.0, 16.0), (12.4, 10.0))?;
        // The arm begins at the shaft and ends on the back of the blade, which lies on the glass
        let over = |by: f64, level: f64| {
            let y = y + by;
            meet(cabin, &ray(at(1_200.0, y, foot(y) + 8.0), -Vec3::X), level)
        };
        let arm = [root + at(0.0, 11.4, 10.0), lie(y + 130.0, 24.0, 10.0)?, over(240.0, 7.1)?, over(310.0, 7.1)?];
        car.hose(part("wiper arm", Look::Black, group), &arm, 5.0, 30.0)?;
        let blade: Vec<Vec3> = (0..9).map(|i| over(20.0 + 65.0 * f64::from(i), 2.35)).collect::<Result<_>>()?;
        car.hose(part("wiper blade", Look::Rubber, group), &blade, 4.0, 60.0)?;
    }
    Ok(())
}
