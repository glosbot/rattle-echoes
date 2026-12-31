// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two facets that come nearer to each other than they lie beside their surfaces: do the exact surfaces cross there?
//!
//! A place of the first patch is the nearest point of its surface to a place of the triangle. Its signed distance to the
//! second surface is searched for its least and its greatest value, by Newton's method with damping inside the triangle
//! and by halving on its three sides. The two cross where that distance goes through zero over the second triangle.

use super::triangle::Triangle;
use crate::measure::Ground;
use geom::{DISTANCE, Surface};
use num::Vec3;

/// Steps of one search.
const STEPS: usize = 16;
/// A place this far beside a side of a triangle counts as on it, in millimetres.
const HAIR: f64 = 1e-6;
/// So many ways from below to above are walked to find where two walls cross.
const WAYS: usize = 6;
/// Above this sine of the angle between two walls they are not tangent.
const STEEP: f64 = 0.01;

/// The sheet of a surface on which a facet lies. A spline surface can come back to the same place with another part of
/// itself, so the search on it starts where the corners of the facet are.
pub(super) struct Sheet<'a> {
    surface: &'a Surface,
    corners: [Vec3; 3],
    seeds: Vec<[f64; 2]>,
}

impl<'a> Sheet<'a> {
    pub fn new(ground: &Ground<'a>, triangle: &Triangle) -> Sheet<'a> {
        let seeds = match ground.surface {
            Surface::Spline(_) => triangle.corners.map(|p| ground.nearest(p)).map(|foot| [foot.u, foot.v]).to_vec(),
            _ => Vec::new(),
        };
        Sheet { surface: ground.surface, corners: triangle.corners, seeds }
    }

    /// How far the facet lies beside its surface, taken from the middles of its sides and its own, with room to spare.
    pub fn beside(&self) -> f64 {
        if matches!(self.surface, Surface::Plane { .. }) {
            return 0.0;
        }
        let [a, b, c] = self.corners;
        let middles = [(a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5, (a + b + c) * (1.0 / 3.0)];
        1.5 * middles.map(|p| self.nearest(p).2.abs()).into_iter().fold(0.0, f64::max)
    }

    /// The nearest point of the sheet, its normal there, and the signed distance to it.
    pub fn nearest(&self, p: Vec3) -> (Vec3, Vec3, f64) {
        let foot = match self.surface {
            Surface::Spline(spline) => {
                let far = |i: &usize| (self.corners[*i] - p).length();
                let mut order = [0, 1, 2];
                order.sort_by(|a, b| far(a).total_cmp(&far(b)));
                let walk = |i: usize| spline.nearest_from(p, self.seeds[i][0], self.seeds[i][1]);
                let mut best = walk(order[0]);
                // A corner on a seam can have been found on the far side of it, where the walk cannot get across
                for &i in &order[1..] {
                    if best.distance.abs() > 4.0 * DISTANCE {
                        let other = walk(i);
                        if other.distance.abs() < best.distance.abs() {
                            best = other;
                        }
                    }
                }
                best
            }
            _ => self.surface.nearest(p),
        };
        let (point, normal) = self.surface.point_and_normal(foot.u, foot.v);
        (point, normal.unwrap_or(Vec3::ZERO), foot.distance)
    }
}

/// What a facet has at one of its sides.
pub(super) enum Beyond<'a> {
    /// The face goes on.
    Own,
    /// Another face, by the sheet of its facet there.
    Other(Sheet<'a>),
    /// Nothing: a free border.
    Nothing,
}

/// Where the patch over a facet ends.
pub(super) struct Rims<'a> {
    triangle: Triangle,
    /// For each side with another face behind it that face, and on which side of it the patch lies.
    exact: [Option<(Sheet<'a>, f64)>; 3],
    free: [bool; 3],
    /// Corners on the border of the face. A facet that only has a corner there does not know the faces behind it.
    ends: Vec<Vec3>,
}

impl<'a> Rims<'a> {
    pub fn new(triangle: &Triangle, beyond: [Beyond<'a>; 3], ends: Vec<Vec3>) -> Rims<'a> {
        let free = [0, 1, 2].map(|i| matches!(beyond[i], Beyond::Nothing));
        let mut number = 0;
        let exact = beyond.map(|beyond| {
            let i = number;
            number += 1;
            let Beyond::Other(sheet) = beyond else { return None };
            let (a, b) = triangle.side(i);
            let inwards = triangle.normal.cross(b - a).unit()?;
            // Farther in than the side of a facet lies beside the exact edge, but not farther than the facet reaches
            let high = (triangle.corners[(i + 2) % 3] - a).dot(inwards);
            let far = sheet.nearest((a + b) * 0.5 + inwards * (high * 0.5).min(0.05)).2;
            (far.abs() > 1e-9).then(|| (sheet, far.signum()))
        });
        Rims { triangle: *triangle, exact, free, ends }
    }

    /// Whether the patch reaches a place, up to `near` beyond its end. `flat` is the place carried onto the facet.
    fn reaches(&self, p: Vec3, flat: Vec3, near: f64) -> bool {
        // Beside the tip of a thin facet both of its sides are near, although the face can end there
        let beyond_tip = |i: usize| {
            let corner = self.triangle.corners[i];
            let (after, before) = (self.triangle.side(i).1, self.triangle.side(i + 2).0);
            let is_exact = self.exact[i].is_some() || self.exact[(i + 2) % 3].is_some();
            let room = near + if is_exact { 2.0 * DISTANCE } else { HAIR };
            let away = (flat - corner).dot(after - corner).max((flat - corner).dot(before - corner));
            away < 0.0 && (flat - corner).length() > room && self.ends.contains(&corner)
        };
        // An exact edge says more than the side of the facet along it. But a face that goes on smoothly into the next one
        // has it on the same side before and behind the edge, so that the side of the facet still has a say
        !(0..3).any(beyond_tip)
            && (0..3).all(|i| match &self.exact[i] {
                Some((sheet, side)) => {
                    self.triangle.inside_of(i, flat) >= -(near + 2.0 * DISTANCE) && side * sheet.nearest(p).2 >= -near
                }
                None => self.triangle.inside_of(i, flat) >= -(near + HAIR),
            })
    }

    /// Whether the face surely goes on to all sides of a place of the patch.
    fn goes_on(&self, p: Vec3, near: f64) -> bool {
        self.ends.iter().all(|end| (*end - p).length() > 2.0 * DISTANCE)
            && (0..3).all(|i| match &self.exact[i] {
                Some((sheet, side)) => side * sheet.nearest(p).2 > near,
                None => !self.free[i] || self.triangle.inside_of(i, p) > 2.0 * DISTANCE,
            })
    }
}

pub(super) struct Pair<'a> {
    pub one: &'a Triangle,
    pub two: &'a Triangle,
    pub sheets: [Sheet<'a>; 2],
    pub rims: [Rims<'a>; 2],
    /// What is nearer than this touches, in millimetres.
    pub tolerance: f64,
    /// How far from each triangle a place of its patch can lie.
    pub slack: [f64; 2],
    /// Whether one lying on the other from the same side counts: in a solid the two then overlap.
    pub solid: bool,
}

/// A place of the first patch, at the shares `at` of the two sides of its triangle that begin in its first corner.
#[derive(Clone, Copy)]
struct Place {
    at: [f64; 2],
    point: Vec3,
    /// Its nearest point on the second surface.
    foot: Vec3,
    /// Whether that lies over the second triangle.
    over: bool,
    /// From the second surface, signed.
    off: f64,
    /// The normals of both surfaces there.
    normals: [Vec3; 2],
}

/// Into the triangle: both shares at least 0 and together at most 1.
fn inward([a, b]: [f64; 2]) -> [f64; 2] {
    let (a, b) = (a.max(0.0), b.max(0.0));
    if a + b <= 1.0 {
        return [a, b];
    }
    let first = ((a - b + 1.0) / 2.0).clamp(0.0, 1.0);
    [first, 1.0 - first]
}

impl Pair<'_> {
    fn place(&self, at: [f64; 2]) -> Place {
        let [a, b, c] = self.one.corners;
        let p = a + (b - a) * at[0] + (c - a) * at[1];
        let (point, own, _) = self.sheets[0].nearest(p);
        let (on, other, off) = self.sheets[1].nearest(point);
        // The patch of the second triangle is what the normals of its surface carry it onto. So patches of neighbours
        // meet at their common side, and no patch reaches beyond the end of a wall
        let two = self.two;
        let (high, steep) = (two.height(on), other.dot(two.normal));
        let back = if steep.abs() > 0.1 { on - other * (high / steep) } else { on - two.normal * high };
        let over = high.abs() <= self.slack[1] && self.rims[1].reaches(on, back, self.tolerance);
        Place { at, point, foot: on, over, off, normals: [own, other] }
    }

    fn shares(&self, p: Vec3) -> [f64; 2] {
        let [a, b, c] = self.one.corners;
        let (u, v, w) = (b - a, c - a, p - a);
        let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
        let det = uu * vv - uv * uv;
        inward([(vv * u.dot(w) - uv * v.dot(w)) / det, (uu * v.dot(w) - uv * u.dot(w)) / det])
    }

    /// How the distance changes with the two shares.
    fn slope(&self, place: &Place) -> [f64; 2] {
        let [a, b, c] = self.one.corners;
        let [own, other] = place.normals;
        [b - a, c - a].map(|side| other.dot(side - own * own.dot(side)))
    }

    /// The place with the least `sign * off` that is found from `start`.
    fn newton(&self, sign: f64, start: [f64; 2]) -> Place {
        let mut here = self.place(start);
        let mut damping = 1e-3;
        let h = 1e-4;
        for _ in 0..STEPS {
            let g = self.slope(&here).map(|g| sign * g);
            let curve = [0, 1].map(|k| {
                let mut at = here.at;
                at[k] += if at[0] + at[1] + h <= 1.0 { h } else { -h };
                let step = at[k] - here.at[k];
                let there = self.slope(&self.place(at)).map(|g| sign * g);
                [(there[0] - g[0]) / step, (there[1] - g[1]) / step]
            });
            let size = curve[0][0].abs() + curve[1][1].abs() + g[0].abs() + g[1].abs();
            if size <= 0.0 {
                break;
            }
            let mut better = None;
            while better.is_none() && damping < 1e9 {
                let (xx, yy) = (curve[0][0] + damping * size, curve[1][1] + damping * size);
                let xy = (curve[0][1] + curve[1][0]) / 2.0;
                let det = xx * yy - xy * xy;
                if xx > 0.0 && det > 0.0 {
                    let step = [-(yy * g[0] - xy * g[1]) / det, -(xx * g[1] - xy * g[0]) / det];
                    let there = self.place(inward([here.at[0] + step[0], here.at[1] + step[1]]));
                    if sign * there.off < sign * here.off {
                        better = Some(there);
                        break;
                    }
                }
                damping *= 16.0;
            }
            let Some(better) = better else { break };
            let gained = sign * (here.off - better.off);
            here = better;
            damping = (damping / 16.0).max(1e-9);
            if gained < 0.01 * self.tolerance {
                break;
            }
        }
        here
    }

    /// The same along a side of the triangle, by the golden section.
    fn side(&self, sign: f64, from: [f64; 2], to: [f64; 2]) -> Place {
        let at = |t: f64| self.place([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]);
        let golden = 0.618_033_988_749_894_8;
        let (mut low, mut high) = (0.0, 1.0);
        let (mut one, mut two) = (at(1.0 - golden), at(golden));
        for _ in 0..STEPS {
            if sign * one.off <= sign * two.off {
                high = low + golden * (high - low);
                two = one;
                one = at(high - golden * (high - low));
            } else {
                low = high - golden * (high - low);
                one = two;
                two = at(low + golden * (high - low));
            }
        }
        if sign * one.off <= sign * two.off { one } else { two }
    }

    /// The place with the least `sign * off` of the patch. `seen` holds places that are known already; the search ends as
    /// soon as it finds one below `enough`.
    fn least(&self, sign: f64, seen: &[Place], enough: f64) -> Place {
        let mut order: Vec<&Place> = seen.iter().collect();
        order.sort_by(|a, b| (sign * a.off).total_cmp(&(sign * b.off)));
        let mut best = *order[0];
        for start in order.iter().take(2) {
            if sign * best.off < enough {
                return best;
            }
            let place = self.newton(sign, start.at);
            if sign * place.off < sign * best.off {
                best = place;
            }
        }
        let corners = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        for i in 0..3 {
            if sign * best.off < enough {
                return best;
            }
            let place = self.side(sign, corners[i], corners[(i + 1) % 3]);
            if sign * place.off < sign * best.off {
                best = place;
            }
        }
        best
    }

    /// A place where the two cross, or in a solid one where they lie on each other from the same side.
    pub fn crossing(&self) -> Option<Vec3> {
        let middle = self.place([1.0 / 3.0, 1.0 / 3.0]);
        let radius = self.one.corners.iter().map(|&p| (p - self.one.middle()).length()).fold(0.0, f64::max);
        // The distance to a surface changes no faster than the place, so far away no zero can be near
        if middle.off.abs() > 1.2 * radius + 2.0 * self.slack[0] + self.tolerance {
            return None;
        }
        let gap = self.one.gap(self.two);
        let mut starts = vec![self.shares(gap.on_one)];
        // Where the two lie over each other, both patches are there
        let covered = self.one.covered(self.two);
        if let Some((p, _)) = covered {
            starts.insert(0, self.shares(p));
        }
        let mut seen: Vec<Place> = starts.iter().map(|&at| self.place(at)).collect();
        seen.push(middle);
        // The last three are the corners and the middle is before them, which `stays_away` counts on
        seen.extend([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]].map(|at| self.place(at)));
        let tolerance = self.tolerance;
        let (mut least, mut most) = (seen[0], seen[0]);
        for place in &seen {
            if place.off < least.off {
                least = *place;
            }
            if place.off > most.off {
                most = *place;
            }
        }
        // Where the distance changes evenly over the patch, it is least and greatest in the corners. How far it is from
        // changing evenly shows in the middles of the sides and of the triangle.
        if self.stays_away(&seen) {
            return None;
        }
        // All on one side: whether the distance comes down to nothing from there
        if least.off > tolerance {
            least = self.least(1.0, &seen, -tolerance);
            if least.off > tolerance {
                return None;
            }
        } else if most.off < -tolerance {
            most = self.least(-1.0, &seen, -tolerance);
            if most.off < -tolerance {
                return None;
            }
        }
        let outward = |p: &Place, k: usize, t: &Triangle| p.normals[k] * p.normals[k].dot(t.normal).signum();
        // At the end of a wall the other one can begin; a crossing goes on inside of both
        let inside = |p: &Place, near: f64| self.rims[0].goes_on(p.point, near) && self.rims[1].goes_on(p.foot, near);
        let within = |p: &Place| inside(p, tolerance);
        // Walls that are not tangent where they meet, inside of both, pass through each other. The flatter they meet, the
        // farther from the end of a wall that only touches the other one the two are still within the tolerance
        let steep = |p: &Place| {
            let sine = outward(p, 0, self.one).cross(outward(p, 1, self.two)).length();
            sine > STEEP && inside(p, 2.0 * tolerance / sine)
        };
        let (mut found, mut passes) = (None, false);
        // Takes a place of the meeting; true when nothing better can come
        let mut take = |place: Place| {
            if place.off.abs() > tolerance || !place.over {
                return false;
            }
            passes = steep(&place);
            if passes || found.is_none() {
                found = Some(place);
            }
            passes
        };
        let known = seen.iter().chain([&least, &most]).any(|&place| take(place));
        if !known && least.off < -tolerance && most.off > tolerance {
            // Where the two cross: on the ways from places below to places above
            let below = seen.iter().chain([&least]).filter(|p| p.off < -tolerance);
            let ways = below.flat_map(|low| {
                let above = seen.iter().chain([&most]).filter(|p| p.off > tolerance);
                above.map(move |high| (low.at, high.at))
            });
            let _ = ways.take(WAYS).any(|(low, high)| take(self.zero(low, high)));
        }
        let found = found?;
        let (own, other) = (outward(&found, 0, self.one), outward(&found, 1, self.two));
        let lies_on = self.solid
            && own.dot(other) > 0.99
            && covered.is_some_and(|(_, depth)| depth > self.slack[0] + self.slack[1]);
        let through = |p: &Place, sign: f64| sign * p.off > tolerance && p.over && within(p);
        let straddles = seen.iter().chain([&least]).any(|p| through(p, -1.0))
            && seen.iter().chain([&most]).any(|p| through(p, 1.0));
        (passes || lies_on || straddles).then_some(found.point)
    }

    /// Whether the distance over the patch surely stays on one side of zero.
    fn stays_away(&self, seen: &[Place]) -> bool {
        let corners = &seen[seen.len() - 3..];
        let middle = seen[seen.len() - 4].off;
        let mut uneven = (middle - (corners[0].off + corners[1].off + corners[2].off) / 3.0).abs();
        for (i, at) in [[0.5, 0.0], [0.5, 0.5], [0.0, 0.5]].into_iter().enumerate() {
            let even = (corners[i].off + corners[(i + 1) % 3].off) / 2.0;
            uneven = uneven.max((self.place(at).off - even).abs());
        }
        let spare = self.tolerance + 2.0 * uneven;
        corners.iter().all(|p| p.off > spare) || corners.iter().all(|p| p.off < -spare)
    }

    /// Where the distance is zero between a place below the surface and one above.
    fn zero(&self, mut below: [f64; 2], mut above: [f64; 2]) -> Place {
        let mut here = self.place(below);
        for _ in 0..60 {
            let at = [(below[0] + above[0]) / 2.0, (below[1] + above[1]) / 2.0];
            here = self.place(at);
            if here.off.abs() <= self.tolerance / 2.0 {
                break;
            }
            if here.off < 0.0 { below = at } else { above = at }
        }
        here
    }
}
