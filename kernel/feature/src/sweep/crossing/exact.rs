// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The same question on the exact surfaces: how far the patch over one triangle is from the surface of the other.
//!
//! A place of the first patch is the nearest point of its surface to a place of the triangle. Its signed distance to the
//! second surface is searched for its least and its greatest value, by Newton's method with damping inside the triangle
//! and by halving on its three sides. The two meet where that distance is zero at a place that lies over the second
//! triangle.

use super::Meeting;
use super::facets::Triangle;
use geom::{Finder, Surface};
use num::Vec3;

/// Steps of one search.
const STEPS: usize = 16;
/// A place this far beside a side of a triangle counts as on it, in millimetres.
const HAIR: f64 = 1e-6;
/// So many ways from below to above are walked to find where two walls cross.
const WAYS: usize = 6;
/// Above this sine of the angle between two walls they are not tangent.
const STEEP: f64 = 0.01;

/// A surface ready to be asked for nearest points again and again.
pub(super) struct Ground<'a> {
    surface: &'a Surface,
    /// Of a spline surface, whose search wants to be prepared.
    finder: Option<Finder<'a>>,
}

impl<'a> Ground<'a> {
    pub fn new(surface: &'a Surface) -> Ground<'a> {
        let finder = match surface {
            Surface::Spline(spline) => Some(spline.finder()),
            _ => None,
        };
        Ground { surface, finder }
    }

    /// The sheet of the surface on which a facet lies. A spline surface can come back to the same place with another part
    /// of itself, so the search on it starts where the corners of the facet are.
    pub fn sheet(&'a self, triangle: &Triangle) -> Sheet<'a> {
        let seeds = match (self.surface, &self.finder) {
            (Surface::Spline(spline), Some(finder)) => {
                // Looked for once, and walked from there to the other corners
                let first = finder.nearest(triangle.corners[0]);
                let walk = |p| spline.nearest_from(p, first.u, first.v);
                let others = [triangle.corners[1], triangle.corners[2]].map(walk);
                [first, others[0], others[1]].map(|foot| [foot.u, foot.v]).to_vec()
            }
            _ => Vec::new(),
        };
        Sheet { ground: self, corners: triangle.corners, seeds }
    }

    /// How far a facet lies beside the surface, taken from the middles of its sides and its own, with room to spare.
    pub fn beside(&self, triangle: &Triangle) -> f64 {
        if matches!(self.surface, Surface::Plane { .. }) {
            return 0.0;
        }
        let [a, b, c] = triangle.corners;
        let middles = [(a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5, triangle.middle()];
        let sheet = self.sheet(triangle);
        1.5 * middles.map(|p| sheet.nearest(p).2.abs()).into_iter().fold(0.0, f64::max)
    }
}

pub(super) struct Sheet<'a> {
    ground: &'a Ground<'a>,
    corners: [Vec3; 3],
    seeds: Vec<[f64; 2]>,
}

impl Sheet<'_> {
    /// The nearest point of the sheet, its normal there, and the signed distance to it.
    fn nearest(&self, p: Vec3) -> (Vec3, Vec3, f64) {
        let surface = self.ground.surface;
        let foot = match surface {
            Surface::Spline(spline) => {
                let near = |i: &usize| (self.corners[*i] - p).length();
                let corner = (0..3).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0);
                let [u, v] = self.seeds[corner];
                spline.nearest_from(p, u, v)
            }
            _ => surface.nearest(p),
        };
        let (point, normal) = surface.point_and_normal(foot.u, foot.v);
        (point, normal.unwrap_or(Vec3::ZERO), foot.distance)
    }
}

pub(super) struct Pair<'a> {
    pub one: &'a Triangle,
    pub two: &'a Triangle,
    pub sheets: [Sheet<'a>; 2],
    pub tolerance: f64,
    /// How far from each triangle a place of its patch can lie.
    pub slack: [f64; 2],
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
        let over = high.abs() <= self.slack[1] && two.inside(back) >= -(self.tolerance + HAIR);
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

    pub fn meeting(&self) -> Option<Meeting> {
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
        // Walls that are not tangent where they meet, inside of both, pass through each other
        let steep = |p: &Place| {
            outward(p, 0, self.one).cross(outward(p, 1, self.two)).length() > STEEP
                && self.one.inside(p.point) > self.slack[0]
                && self.two.inside(p.foot) > self.slack[1]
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
        let lies_on = own.dot(other) > 0.99 && covered.is_some_and(|(_, depth)| depth > self.slack[0] + self.slack[1]);
        // At a side of the triangle the nearest point of a surface can lie beyond the wall, by as much as a facet lies
        // beside it. There only a greater depth counts.
        let through = |p: &Place, sign: f64| {
            let deep =
                sign * p.off > self.slack[0] || sign * p.off > tolerance && self.one.inside(p.point) > self.slack[0];
            deep && p.over
        };
        let straddles = seen.iter().chain([&least]).any(|p| through(p, -1.0))
            && seen.iter().chain([&most]).any(|p| through(p, 1.0));
        let crosses = passes || lies_on || straddles;
        Some(Meeting { at: found.point, crosses })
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
