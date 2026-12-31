// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Exact places where stored borders meet.
//!
//! The parts of a divided face have the same surface, and so has a free border on both ends. So the surfaces of the
//! faces do not tell where such a border bends or ends; the stored curves do.

use super::SAME;
use super::facet::FAR;
use super::ground::Ground;
use geom::Curve;
use num::Vec3;

/// A line that meets a surface or another line with a smaller slope than this has no certain place there.
const STEEP: f64 = 0.01;

/// As `meeting`, first with the curves that go through the point alone. Those of another body can lie a hair beside.
pub(super) fn meeting_near(curves: &[&Curve], grounds: &[&Ground], place: Vec3, next: &[Vec3]) -> Option<Vec3> {
    let through = |curve: &&Curve| (curve.point(curve.nearest(place)) - place).length() <= SAME;
    let own: Vec<&Curve> = curves.iter().copied().filter(through).collect();
    let first = if own.len() < curves.len() { meeting(&own, grounds, place, next) } else { None };
    first.or_else(|| meeting(curves, grounds, place, next))
}

/// The place near a point of the mesh in which one of the curves meets one of the surfaces, or else another curve. The
/// curves run past the point. One that lies on a surface has no place there. A place that is nearer to one of the `next`
/// points of the border belongs to that one.
fn meeting(curves: &[&Curve], grounds: &[&Ground], place: Vec3, next: &[Vec3]) -> Option<Vec3> {
    let onto = |p: Vec3, way: Vec3, ground: &Ground| {
        let foot = ground.nearest(p);
        let slope = ground.normal(&foot)?.dot(way);
        (slope.abs() > STEEP).then(|| -foot.distance / slope)
    };
    // From `p` to the place on the first line that is nearest to the second one
    let across = |p: Vec3, way: Vec3, other: &Curve| {
        let [q, along, _] = other.derivatives(other.nearest(p));
        let along = along.unit()?;
        let (cos, off) = (way.dot(along), q - p);
        let rest = 1.0 - cos * cos;
        (rest > STEEP * STEEP).then(|| (off.dot(way) - cos * off.dot(along)) / rest)
    };
    let near = |p: &Vec3| {
        let way = (*p - place).length();
        way <= 2.0 * FAR && next.iter().all(|other| (*p - *other).length() >= way)
    };
    let on = |curve: &Curve, p: Vec3| (curve.point(curve.nearest(p)) - p).length() <= SAME;
    curves.iter().enumerate().find_map(|(i, curve)| {
        let at_surface = |ground: &&Ground| slid(curve, place, |p, way| onto(p, way, ground)).filter(near);
        let at_curve =
            |other: &&Curve| slid(curve, place, |p, way| across(p, way, other)).filter(near).filter(|&p| on(other, p));
        grounds.iter().find_map(at_surface).or_else(|| curves[i + 1..].iter().find_map(at_curve))
    })
}

/// The place on a curve near `place` at which `step`, the way that is left along the direction there, comes to nothing.
fn slid(curve: &Curve, place: Vec3, step: impl Fn(Vec3, Vec3) -> Option<f64>) -> Option<Vec3> {
    let mut p = curve.point(curve.nearest(place));
    for _ in 0..12 {
        let [_, way, _] = curve.derivatives(curve.nearest(p));
        let way = way.unit()?;
        let left = step(p, way)?;
        if left.abs() < 1e-12 * (1.0 + p.length()) {
            return Some(p);
        }
        p = curve.point(curve.nearest(p + way * left));
    }
    None
}
