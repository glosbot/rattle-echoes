// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The deck, the truck and the nut of the skateboard.

use super::scene::turned;
use crate::draw::{arc, at, block, border, level, line, polygon, raise, rod, round_hole};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, common, cut, join};
use std::f64::consts::{FRAC_PI_2, PI};

/// The deck: its width and thickness, half of its flat middle, and how far nose and tail go beyond that.
pub(super) const WIDE: f64 = 205.0;
pub(super) const DECK: f64 = 11.0;
const FLAT: f64 = 265.0;
/// From the axle up to the deck, and half the distance between the wheels.
pub(super) const UNDER: f64 = 52.0;
pub(super) const TRACK: f64 = 76.0;

/// The middle layer seen from the side, cut out along the outline seen from above.
pub(super) fn deck(shapes: &mut Shapes) -> Result<Body> {
    let (round, bend) = (90.0, 0.36f64);
    let (sin, cos) = bend.sin_cos();
    let mut sides = Vec::new();
    // From the tail to the nose along the lower edge, and back along the upper one
    let centre = |x: f64| at(x, round);
    let tip = |side: f64, r: f64| centre(side * FLAT) + at(side * sin, -cos) * r;
    // So long that the outline seen from above cuts nose and tail, not the end of this layer
    let way = |side: f64| at(side * cos, sin) * 115.0;
    let (low, high) = (round, round - DECK);
    let quarter = -FRAC_PI_2;
    sides.push(line(tip(-1.0, low) + way(-1.0), tip(-1.0, low))?);
    sides.push(arc(centre(-FLAT), low, quarter - bend, quarter));
    sides.push(line(at(-FLAT, 0.0), at(FLAT, 0.0))?);
    sides.push(arc(centre(FLAT), low, quarter, quarter + bend));
    sides.push(line(tip(1.0, low), tip(1.0, low) + way(1.0))?);
    sides.push(line(tip(1.0, low) + way(1.0), tip(1.0, high) + way(1.0))?);
    sides.push(line(tip(1.0, high) + way(1.0), tip(1.0, high))?);
    sides.push(arc(centre(FLAT), high, quarter + bend, quarter));
    sides.push(line(at(FLAT, DECK), at(-FLAT, DECK))?);
    sides.push(arc(centre(-FLAT), high, quarter, quarter - bend));
    sides.push(line(tip(-1.0, high), tip(-1.0, high) + way(-1.0))?);
    sides.push(line(tip(-1.0, high) + way(-1.0), tip(-1.0, low) + way(-1.0))?);
    let side = Frame { origin: Vec3::Y * (WIDE / 2.0 + 5.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let layer = raise(shapes, &side, &[border(sides)], WIDE + 10.0)?;
    let half = WIDE / 2.0;
    let long = 390.0 - half;
    let outline = border([
        line(at(-long, -half), at(long, -half))?,
        arc(at(long, 0.0), half, -FRAC_PI_2, FRAC_PI_2),
        line(at(long, half), at(-long, half))?,
        arc(at(-long, 0.0), half, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ]);
    let above = raise(shapes, &level(-20.0), &[outline], 120.0)?;
    common(shapes, &[&layer, &above])
}

/// The base plate under the deck with the hanger around the axle, whose middle is the origin.
pub(super) fn truck(shapes: &mut Shapes) -> Result<Body> {
    let plate = block(shapes, Vec3::new(-40.0, -28.0, UNDER - 6.0), Vec3::new(40.0, 28.0, UNDER))?;
    let neck = turned(shapes, &[(0.0, 5.0), (13.0, 5.0), (19.0, UNDER - 5.0), (0.0, UNDER - 5.0)])?;
    let bar = rod(shapes, Vec3::Y * -(TRACK - 20.0), Vec3::Y * (TRACK - 20.0), 11.0)?;
    let whole = join(shapes, &[&plate, &neck, &bar])?;
    let axle = rod(shapes, Vec3::Y * -TRACK, Vec3::Y * TRACK, 4.1)?;
    let mut drills = vec![axle];
    for (x, y) in [(-32.0, -20.0), (32.0, -20.0), (32.0, 20.0), (-32.0, 20.0)] {
        drills.push(rod(shapes, Vec3::new(x, y, UNDER - 10.0), Vec3::new(x, y, UNDER + 4.0), 2.6)?);
    }
    cut(shapes, &whole, &drills.iter().collect::<Vec<_>>())
}

/// A hexagon nut on the outer side of a wheel.
pub(super) fn nut(shapes: &mut Shapes) -> Result<Body> {
    let corners: Vec<Vec3> = (0..6).map(|k| f64::from(k) * PI / 3.0).map(|a| at(a.cos(), a.sin()) * 7.5).collect();
    let hole = round_hole(at(0.0, 0.0), 4.1);
    raise(shapes, &level(9.0), &[polygon(&corners)?, hole], 7.0)
}
