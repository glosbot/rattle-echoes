// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether the turns of a coil leave each other room.

use body::solid::TOLERANCE;
use geom::DISTANCE;
use num::{Error, Result, Vec2, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// Refuses a coil whose turns touch or cross each other. `place` gives the plane of the outline for each angle, `ends`
/// the angles at which the coil begins and ends.
///
/// The outline is looked at in planes through the axis, eight for each turn: there every turn has its own picture, and
/// two that follow each other may not touch. The pictures are chains of lines, so what is measured is right to about
/// twice the distance of the facets, and turns that are apart by less than 0.004 mm may be refused.
pub(crate) fn check(border: &Border, place: &dyn Fn(f64) -> [Vec3; 3], left: bool, ends: [f64; 2]) -> Result<()> {
    let gap = gap(border, place, left, ends)?;
    if gap <= TOLERANCE {
        return Err(Error::refused("the turns of the coil touch or cross each other: they need more pitch"));
    }
    Ok(())
}

/// The smallest distance between two turns that follow each other, in planes through the axis. Infinite for less than
/// one turn, 0 when they cross.
pub(crate) fn gap(border: &Border, place: &dyn Fn(f64) -> [Vec3; 3], left: bool, ends: [f64; 2]) -> Result<f64> {
    let mut outline: Vec<Vec3> = Vec::new();
    for (_, segment) in border {
        let own = segment.facets(DISTANCE, &[])?;
        outline.extend(own[..own.len() - 1].iter().map(|t| segment.curve.point(*t)));
    }
    let picture =
        |target: f64| -> Result<Vec<Vec2>> { outline.iter().map(|p| meets(*p, place, left, target)).collect() };
    let whole = ends[1] - ends[0] - TAU;
    if whole < 0.0 {
        return Ok(f64::INFINITY);
    }
    let steps = (whole / (PI / 4.0)).ceil() as usize;
    let mut least = f64::INFINITY;
    for i in 0..=steps {
        let angle = ends[0] + if steps == 0 { 0.0 } else { whole * i as f64 / steps as f64 };
        least = least.min(apart(&picture(angle)?, &picture(angle + TAU)?));
    }
    Ok(least)
}

/// Where a point of the outline goes through the half plane at an angle around the axis: distance from the axis and
/// height.
fn meets(p: Vec3, place: &dyn Fn(f64) -> [Vec3; 3], left: bool, target: f64) -> Result<Vec2> {
    let mut angle = target;
    for _ in 0..60 {
        let [origin, x, y] = place(angle);
        let q = origin + x * p.x + y * p.y;
        let around = if left { (-q.y).atan2(q.x) } else { q.y.atan2(q.x) };
        let off = (around - target + PI).rem_euclid(TAU) - PI;
        if off.abs() < 1e-12 {
            return Ok(Vec2::new(q.x.hypot(q.y), q.z));
        }
        angle -= off;
    }
    Err(Error::refused("the outline is too large for the radius of the coil"))
}

/// The smallest distance between two closed chains of lines, 0 when they cross.
fn apart(one: &[Vec2], two: &[Vec2]) -> f64 {
    let sides = |chain: &[Vec2]| -> Vec<[Vec2; 2]> {
        (0..chain.len()).map(|i| [chain[i], chain[(i + 1) % chain.len()]]).collect()
    };
    let (one, two) = (sides(one), sides(two));
    let mut least = f64::INFINITY;
    for a in &one {
        for b in &two {
            least = least.min(if cross(a, b) {
                0.0
            } else {
                to_side(a[0], b).min(to_side(a[1], b)).min(to_side(b[0], a)).min(to_side(b[1], a))
            });
        }
    }
    least
}

fn cross([a, b]: &[Vec2; 2], [c, d]: &[Vec2; 2]) -> bool {
    let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).cross(p - a);
    side(*a, *b, *c) * side(*a, *b, *d) < 0.0 && side(*c, *d, *a) * side(*c, *d, *b) < 0.0
}

fn to_side(p: Vec2, [a, b]: &[Vec2; 2]) -> f64 {
    let way = *b - *a;
    let square = way.dot(way);
    let share = if square > 0.0 { ((p - *a).dot(way) / square).clamp(0.0, 1.0) } else { 0.0 };
    (p - *a - way * share).length()
}
