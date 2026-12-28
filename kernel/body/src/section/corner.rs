// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The point in which two pieces of a border meet.

use super::curve::shared;
use super::follow::{Rule, Track};
use super::{FACET, Grounds, Run, SAME, Sections, misses};
use geom::{Curve, Segment};
use num::{Result, Vec3, root_of_system};

/// How exactly two curves have to meet, in millimetres.
const MEET: f64 = 1e-9;
/// How far from the corner of the mesh two curves may cross, in parts of what that corner is off.
const SLACK: f64 = 10.0;

/// How far from the corner of the mesh two surfaces may meet when one of their curves has no name, in millimetres.
const FAR: f64 = 0.1;

pub(super) struct Corner {
    pub point: Vec3,
    /// It lies on the curve that `Shapes` has for the two surfaces.
    pub is_stored: bool,
}

impl Sections {
    /// Where one run ends and the next one begins: one point for both.
    ///
    /// - A border that follows one curve all around begins on that curve: the edges of the mesh lie beside it.
    /// - At the tip of a cone the border goes over from one line to another on the same surface.
    /// - A corner of the mesh in the plane that lies on both curves is a corner of the body. Where bodies were cut, the
    ///   mesh has corners beside the true edges, too.
    /// - Where the surfaces touch, the plane goes through the curve that is stored for the two.
    /// - Two exact curves meet where they cross.
    /// - Where one of the two curves has no name, the point lies on both surfaces, and only where these meet too flatly
    ///   it is the point of the mesh.
    pub(super) fn corner(&self, grounds: &Grounds, one: &Run, next: &Run, height: f64) -> Result<Corner> {
        let near = next.points[0];
        let at = |point: Vec3| Ok(Corner { point, is_stored: false });
        if std::ptr::eq(one, next) {
            let round = one.curve.as_ref().map(|curve| curve.point(curve.nearest(near)));
            return at(round.or_else(|| self.on_one(grounds, one, height)).unwrap_or(near));
        }
        let is_on = |run: &Run| run.curve.as_ref().is_none_or(|curve| misses(curve, near) <= SAME);
        if one.surface == next.surface || one.ends_in_corner && is_on(one) && is_on(next) {
            return at(near);
        }
        let pair = [one.surface.min(next.surface), one.surface.max(next.surface)];
        if let Some(stored) = self.touching.get(&pair) {
            let points = stored.iter().filter_map(|curve| through(curve, height, near));
            let nearest = points.min_by(|a, b| (*a - near).length().total_cmp(&(*b - near).length()));
            let point = nearest.ok_or_else(|| self.open(near, height))?;
            return Ok(Corner { point, is_stored: true });
        }
        match (&one.curve, &next.curve) {
            (Some(a), Some(b)) => at(crossing(a, b, near).ok_or_else(|| self.open(near, height))?),
            (named, other) => {
                let pair = [&grounds[&one.surface], &grounds[&next.surface]];
                let off = |p: &Vec3| (*p - near).length() <= FAR;
                if let Some(point) = shared(pair, height, near).filter(off) {
                    return at(point);
                }
                at(named.as_ref().or(other.as_ref()).map_or(near, |curve| curve.point(curve.nearest(near))))
            }
        }
    }

    /// The place at which a border without a name begins that goes around on one surface.
    fn on_one(&self, grounds: &Grounds, run: &Run, height: f64) -> Option<Vec3> {
        let up = Vec3::Z * height;
        let track = Track { ground: &grounds[&run.surface], rule: Rule::Plane { normal: Vec3::Z, height } };
        let across = (run.points.get(1).copied()? - run.points[0]).unit()?;
        track.place(run.points[0] + up, across).map(|place| place.point - up)
    }
}

/// Where a curve in space goes through the plane z = `height`, near a point of that plane.
fn through(curve: &Segment, height: f64, near: Vec3) -> Option<Vec3> {
    let start = curve.nearest(near + Vec3::Z * height);
    let above = |[t]: [f64; 1]| {
        let [point, slope, _] = curve.curve.derivatives(t);
        ([point.z - height], [[slope.z]])
    };
    let range = (curve.start.min(curve.end), curve.start.max(curve.end));
    let [t] = root_of_system(above, [start], [range], MEET)?;
    let point = curve.curve.point(t);
    Some(Vec3::new(point.x, point.y, 0.0))
}

/// Where two curves cross next to a point that lies near both. `None` when they only cross farther away than the facets
/// allow at their angle.
fn crossing(a: &Curve, b: &Curve, near: Vec3) -> Option<Vec3> {
    let apart = |[s, t]: [f64; 2]| {
        let ([p, along, _], [q, other, _]) = (a.derivatives(s), b.derivatives(t));
        ([p.x - q.x, p.y - q.y], [[along.x, -other.x], [along.y, -other.y]])
    };
    let everywhere = (f64::NEG_INFINITY, f64::INFINITY);
    let [s, t] = root_of_system(apart, [a.nearest(near), b.nearest(near)], [everywhere; 2], MEET)?;
    let point = a.point(s);
    let sine = a.tangent(s)?.cross(b.tangent(t)?).length();
    let off = misses(a, near) + misses(b, near) + FACET;
    ((point - near).length() * sine <= SLACK * off).then_some(point)
}
