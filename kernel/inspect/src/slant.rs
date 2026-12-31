// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How faces lean, whether they can be reached, and what hangs over.

use crate::boxes::nearest_on;
use crate::{Spot, Subject};
use geom::{Curve, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// A tool or a look begins this far in front of the skin, in millimetres: the facets are up to 0.002 mm beside it, and a
/// wall along the direction must not hide itself.
const LIFT: f64 = 0.01;
/// A place counts as turned to a direction down to this angle, in radians: a wall along it is still touched.
const ALONG: f64 = 1e-7;
/// A round tool may cut into the body by this much, in millimetres, before it counts as blocked.
const SCRATCH: f64 = 1e-4;
/// The facets lie this close to their surface, in millimetres.
const FACETS: f64 = 0.003;
/// So many looks at the facets come before everything near the way of a tool is gathered.
const LOOKS: usize = 40;
/// So many places of a tool's way are looked at, at the most.
const STEPS: usize = 100_000;

/// A face near which a tool passes, with the stretches of its way where that has to be looked at closely.
struct Doubt {
    face: u32,
    /// Those of its triangles that come close to the way.
    triangles: Vec<u32>,
    /// In order and apart from each other, as distances along the way.
    stretches: Vec<[f64; 2]>,
}

impl Spot {
    /// The angle between the face and a direction, in radians, as a draft is counted: 0 stands along it, above 0 the face
    /// looks along it, π/2 lies across it. A direction without a length gives an `Argument`.
    pub fn slant(&self, pull: Vec3) -> Result<f64> {
        let pull = pull.unit().ok_or_else(|| Error::argument("a slant needs a direction"))?;
        // The angle from the cross product keeps its digits also near π/2.
        Ok(std::f64::consts::FRAC_PI_2 - crate::wall::angle(self.normal, pull))
    }

    /// How far the skin hangs over when the body is built up along `up`, in radians: 0 for a wall and all that looks up,
    /// π/2 for a flat ceiling.
    pub fn overhang(&self, up: Vec3) -> Result<f64> {
        Ok((-self.slant(up)?).max(0.0))
    }
}

impl Subject<'_> {
    /// Whether a place can be seen from far away in the direction `toward`, and so be reached by a thin straight tool that
    /// comes from there or leave a mould that opens there. A wall along the direction can. Gaps narrower than 0.02 mm hide
    /// what lies in them.
    pub fn is_seen(&self, spot: &Spot, toward: Vec3) -> Result<bool> {
        if spot.slant(toward)? < -ALONG {
            return Ok(false);
        }
        Ok(self.first(spot.point + spot.normal * LIFT, toward)?.is_none())
    }

    /// The same for a round bar with a ball at its end, as a ball mill, that comes from `toward` and touches the place with
    /// its ball: whether bar and ball have room. It may cut into the body by up to 0.0001 mm, and by up to 0.0002 times
    /// its radius where it passes a sharp edge of a curved face. An `Argument` for a radius that is not above 0 and
    /// finite, a `Limit` where the bar slides along a curved wall for so long that it cannot be followed.
    pub fn is_reached(&self, spot: &Spot, toward: Vec3, radius: f64) -> Result<bool> {
        if !(radius > 0.0) || !radius.is_finite() {
            return Err(Error::argument("the radius of a tool must be above 0"));
        }
        let toward = toward.unit().ok_or_else(|| Error::argument("a tool needs a direction"))?;
        if spot.slant(toward)? < -ALONG {
            return Ok(false);
        }
        let centre = spot.point + spot.normal * radius;
        // Once the ball has left the box of the body, nothing is in its way any more.
        let bounds = self.bounds();
        let half = bounds.size() * 0.5;
        let reach = half.x * toward.x.abs() + half.y * toward.y.abs() + half.z * toward.z.abs();
        let end = ((bounds.min + half - centre).dot(toward) + reach + radius + 2.0 * FACETS).max(0.0);
        // A few looks at the facets settle most places that are not reached, before all that is near the way is gathered.
        let mut t = 0.0;
        for _ in 0..LOOKS {
            if t >= end {
                break;
            }
            let distance = self.tree.nearest(centre + toward * t).distance;
            if distance < radius - SCRATCH - FACETS {
                return Ok(false);
            }
            t += (distance - radius).max(0.25 * radius);
        }
        let Some(doubts) = self.doubtful(centre, toward, end, radius)? else { return Ok(false) };
        let mut steps = 0;
        for doubt in doubts {
            for &[from, to] in &doubt.stretches {
                let mut t = from;
                while t < to {
                    let distance = self.apart_from_face(&doubt, centre + toward * t, radius)?;
                    if distance < radius - SCRATCH {
                        return Ok(false);
                    }
                    t += (distance - radius).max(0.02 * radius);
                    steps += 1;
                    if steps > STEPS {
                        return Err(Error::limit("a tool that slides along a curved wall so far is not followed"));
                    }
                }
            }
        }
        Ok(true)
    }

    /// How far a place is from a face near which a tool passes; from further than the radius only a number below it.
    fn apart_from_face(&self, doubt: &Doubt, p: Vec3, radius: f64) -> Result<f64> {
        let mesh = &self.body.mesh;
        let mut best = (f64::INFINITY, p);
        for &t in &doubt.triangles {
            let point = nearest_on(&mesh.triangles[t as usize].map(|i| mesh.points[i as usize]), p);
            let apart = (point - p).length();
            if apart < best.0 {
                best = (apart, point);
            }
        }
        if best.0 > radius + FACETS {
            return Ok(best.0 - FACETS);
        }
        Ok(self.nearest_on_face(doubt.face, p, best.1)?.map_or(best.0, |near| near.distance))
    }

    /// The faces near which only their exact surfaces can tell whether the ball has room, each with the stretches of the
    /// centre's way where that is so. `None` when the facets alone show that something is in the way. A flat face with
    /// straight edges is its facets, so it is decided here.
    fn doubtful(&self, centre: Vec3, toward: Vec3, end: f64, radius: f64) -> Result<Option<Vec<Doubt>>> {
        let is_flat = |face: u32| -> bool {
            let straight =
                |&(edge, _): &(u32, bool)| matches!(self.topology.edges[edge as usize].curve.curve, Curve::Line { .. });
            let own = &self.topology.faces[face as usize];
            matches!(self.grounds[face as usize].surface, Surface::Plane { .. })
                && own.loops.iter().flat_map(|own| &own.edges).all(straight)
        };
        let mesh = &self.body.mesh;
        let far = centre + toward * end;
        let mut found: BTreeMap<u32, (Vec<u32>, Vec<[f64; 2]>)> = BTreeMap::new();
        for t in self.boxes.near_stretch([centre, far], radius + FACETS) {
            // What the whole surface under a face keeps away from cannot be in the way, however long the tool slides
            // beside it, as along the wall of a hole that it came down.
            let face = self.owner[t as usize];
            if keeps_off(self.grounds[face as usize].surface, centre, toward, end) >= radius - SCRATCH {
                continue;
            }
            let corners = mesh.triangles[t as usize].map(|i| mesh.points[i as usize]);
            let apart = from_stretch([centre, far], &corners);
            if is_flat(face) {
                if apart < radius - SCRATCH {
                    return Ok(None);
                }
            } else if apart < radius - SCRATCH - FACETS {
                return Ok(None);
            } else if apart <= radius + FACETS {
                let along = corners.map(|p| (p - centre).dot(toward));
                let low = (along[0].min(along[1]).min(along[2]) - radius).max(0.0);
                let high = (along[0].max(along[1]).max(along[2]) + radius).min(end);
                if low < high {
                    let own = found.entry(face).or_default();
                    own.0.push(t);
                    own.1.push([low, high]);
                }
            }
        }
        let doubts = found.into_iter().map(|(face, (triangles, mut stretches))| {
            stretches.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut merged: Vec<[f64; 2]> = Vec::new();
            for [low, high] in stretches {
                match merged.last_mut() {
                    Some(last) if low <= last[1] => last[1] = last[1].max(high),
                    _ => merged.push([low, high]),
                }
            }
            Doubt { face, triangles, stretches: merged }
        });
        Ok(Some(doubts.collect()))
    }

    /// How far a place lies above what is under it when `up` is up: the next skin of the body below it, or the plane on
    /// which the body stands. This is how high a support has to be. 0 for a place that looks up.
    pub fn drop(&self, spot: &Spot, up: Vec3) -> Result<f64> {
        let up = up.unit().ok_or_else(|| Error::argument("a drop needs a direction"))?;
        // A wall along the direction neither looks up nor down, whatever its last digits say.
        if spot.normal.dot(up) >= -ALONG {
            return Ok(0.0);
        }
        if let Some((distance, _)) = self.first_behind(spot.point, -up, LIFT)? {
            return Ok(distance);
        }
        let floor = self.body.mesh.points.iter().map(|p| p.dot(up)).fold(f64::INFINITY, f64::min);
        Ok((spot.point.dot(up) - floor).max(0.0))
    }
}

/// How far a stretch of a line is from a triangle: 0 where it goes through it, else the nearest of its ends to the
/// triangle and of itself to the three sides.
fn from_stretch([p, q]: [Vec3; 2], corners: &[Vec3; 3]) -> f64 {
    let [a, b, c] = *corners;
    let normal = (b - a).cross(c - a);
    let (one, two) = (normal.dot(p - a), normal.dot(q - a));
    if one * two < 0.0 {
        let through = p + (q - p) * (one / (one - two));
        if (nearest_on(corners, through) - through).length() <= 1e-9 * (1.0 + through.length()) {
            return 0.0;
        }
    }
    let ends = [p, q].map(|end| (nearest_on(corners, end) - end).length());
    let sides = [[a, b], [b, c], [c, a]].map(|side| between([p, q], side));
    ends.into_iter().chain(sides).fold(f64::INFINITY, f64::min)
}

/// How far two stretches of lines are apart, after Ericson (2005).
fn between([p, q]: [Vec3; 2], [a, b]: [Vec3; 2]) -> f64 {
    let (one, two, from) = (q - p, b - a, p - a);
    let (size, other, both) = (one.dot(one), two.dot(two), one.dot(two));
    let (first, second) = (one.dot(from), two.dot(from));
    let across = size * other - both * both;
    let mut s = if across > 0.0 { ((both * second - first * other) / across).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = if other > 0.0 { (both * s + second) / other } else { 0.0 };
    if !(0.0..=1.0).contains(&t) {
        t = t.clamp(0.0, 1.0);
        s = if size > 0.0 { ((both * t - first) / size).clamp(0.0, 1.0) } else { 0.0 };
    }
    (from + one * s - two * t).length()
}

/// A number below which the way of a point from `from` along `toward` for `end` millimetres comes to no place of a
/// surface; 0 where no simple one is known.
fn keeps_off(surface: &Surface, from: Vec3, toward: Vec3, end: f64) -> f64 {
    match surface {
        Surface::Plane { frame } => {
            let start = (from - frame.origin).dot(frame.z);
            let last = start + end * toward.dot(frame.z);
            if start * last <= 0.0 { 0.0 } else { start.abs().min(last.abs()) }
        }
        // Along its axis a way stays as far from a cylinder as it begins.
        Surface::Cylinder { frame, radius } if toward.cross(frame.z).length() <= 1e-12 => {
            let local = frame.local(from);
            (local.x.hypot(local.y) - radius).abs()
        }
        _ => 0.0,
    }
}
