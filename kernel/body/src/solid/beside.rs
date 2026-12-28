// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round surfaces of two bodies that touch along a line, or nearly so.
//!
//! A rod that stands in a rounded corner touches it in one line. Beside this line the two surfaces are closer together
//! than their facets are to them, over a tenth of a millimetre and more. Facets with corners in different places then
//! cross each other there, and strips of both faces seem to lie inside the other body. So both surfaces get a line where
//! they touch or cross, and around it corners in the same places: between these the facets are in the same order as the
//! surfaces. Where they are so already, nothing changes.

use super::bounds::Bounds;
use super::grid::Grid;
use super::walls::{Line, Wall, margin};
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::TAU;

/// Where a cone gets lines around the one that is deepest in a plane, in parts of the way to where they cross at the
/// wide end.
const STEPS: [f64; 10] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0, 6.0];

/// So far a cylinder may lean, as a sine. With more, the curve in which it dips into a plane is no longer narrow.
const LEAN: f64 = 0.02;

/// Two surfaces of different bodies that touch along a line, or nearly so.
pub struct Beside {
    pub bodies: [usize; 2],
    pub surfaces: [u32; 2],
    /// The angles of the lines in which they touch or cross, for each surface; none for a plane.
    pub lines: [Vec<f64>; 2],
    /// Where they are so close together.
    pub region: Bounds,
    pair: Option<Pair>,
    crosses: bool,
    /// The corners of each of the two around the line of touch: how far aside, and how high above the first axis.
    corners: [Vec<(f64, f64)>; 2],
}

/// Two cylinders with parallel axes, or a cylinder and a plane parallel to its axis, seen along the axis. A place on
/// either is told by how far it is aside from the plane through both axes.
struct Pair {
    sides: [Side; 2],
    aside: Vec3,
    /// The places where the surfaces touch or cross.
    at: Vec<f64>,
    /// How far to the side facets could cross each other.
    around: f64,
    /// Of the facets of both together.
    reach: f64,
    /// The width of the widest facet.
    wide: f64,
    tolerance: f64,
}

struct Side {
    /// Where its axis is, counted along the way from one to the other; or the plane.
    at: f64,
    /// From its axis to where they touch.
    towards: Vec3,
    /// Infinite for a plane.
    radius: f64,
}

impl Side {
    /// Where the surface is along the way from one to the other.
    fn height(&self, along: Vec3, aside: f64) -> f64 {
        if self.radius.is_infinite() {
            return self.at;
        }
        self.at + self.towards.dot(along) * (self.radius * self.radius - aside * aside).max(0.0).sqrt()
    }
}

impl Beside {
    /// `None` if the two do not come close to each other along a line.
    pub fn new(a: &Wall, b: &Wall, tolerance: f64) -> Option<Beside> {
        let margin = margin(a, b, tolerance);
        let (own, other) = (a.bounds.grown(margin), b.bounds.grown(margin));
        match (a.surface, b.surface) {
            (Surface::Cylinder { frame, radius }, _) => Beside::along_a_cylinder(a, b, frame, *radius, tolerance)
                .or_else(|| Beside::aslant(a, b, frame, *radius, tolerance)),
            (Surface::Cone { frame, radius, half_angle }, Surface::Plane { frame: plane }) => {
                let tip = frame.point(Vec3::new(0.0, 0.0, -radius / half_angle.tan()));
                let normal = Vec3::new(plane.z.dot(frame.x), plane.z.dot(frame.y), plane.z.dot(frame.z));
                let normal = if normal.z * half_angle > 0.0 { -normal } else { normal };
                let size = (own.high - own.low).length();
                let turned = (normal.z + half_angle.sin()).abs() * size > margin;
                let deep = (tip - plane.origin).dot(plane.z);
                // A cone that is almost a cylinder has no tip.
                if turned || deep.is_nan() || deep.abs() > margin {
                    return None;
                }
                let deep = if normal.z * plane.z.dot(frame.z) > 0.0 { deep } else { -deep };
                if deep <= 4.0 * tolerance {
                    // The facets are on the inner side of the cone, the plane is outside of it.
                    return None;
                }
                let line = normal.y.atan2(normal.x);
                let (sine, cosine) = line.sin_cos();
                let side = frame.vector(Vec3::new(-sine, cosine, 0.0));
                let touch = Line { start: tip, axis: side.cross(plane.z).unit()?, aside: side };
                let heights = [&own, &other].map(|bounds| extent(bounds, touch.axis, tip));
                let heights = [heights[0][0].max(heights[1][0]), heights[0][1].min(heights[1][1])];
                let corners = [a, b].map(|wall| wall.corners(&touch, heights, margin));
                if !both_reach(&corners, &[0.0], tolerance) {
                    return None;
                }
                let mut lines = vec![line];
                // They cross in a curve that comes the closer to the line of touch the wider the cone is.
                let widest = extent(&own, frame.z, tip).map(|height| (height * half_angle.tan()).abs());
                let share = deep / half_angle.cos() / widest[0].max(widest[1]);
                let half = (1.0 - share).clamp(-1.0, 1.0).acos();
                let steps = STEPS.iter().map(|step| step * half).filter(|&way| way < 1.0);
                lines.extend(steps.flat_map(|way| [line - way, line + way]));
                let lines = lines.into_iter().map(|line| line.rem_euclid(TAU)).collect();
                Some(Beside {
                    bodies: [a.body, b.body],
                    surfaces: [a.number, b.number],
                    lines: [lines, Vec::new()],
                    region: common(&own, &other),
                    pair: None,
                    crosses: true,
                    corners,
                })
            }
            _ => None,
        }
    }

    /// A cylinder that leans into a plane a little: they cross in a long narrow curve that can lie within a facet.
    fn aslant(a: &Wall, b: &Wall, frame: &Frame, radius: f64, tolerance: f64) -> Option<Beside> {
        let Surface::Plane { frame: plane } = b.surface else { return None };
        let margin = margin(a, b, tolerance);
        let (own, other) = (a.bounds.grown(margin), b.bounds.grown(margin));
        let lean = plane.z.dot(frame.z);
        let size = (own.high - own.low).length();
        if lean.abs() * size <= tolerance || lean.abs() > LEAN {
            return None;
        }
        let way = plane.z * (plane.origin - frame.origin).dot(plane.z).signum();
        let towards = (way - frame.z * way.dot(frame.z)).unit()?;
        // How deep the cylinder is in the plane at both ends of what the two have in common along the axis.
        let heights = [&own, &other].map(|bounds| extent(bounds, frame.z, frame.origin));
        let heights = [heights[0][0].max(heights[1][0]), heights[0][1].min(heights[1][1])];
        // Where only the end of one is at the end of the other, a third face may have to fit both.
        if heights[1] - heights[0] <= 4.0 * margin {
            return None;
        }
        let deep = |height: f64| (frame.origin + frame.z * height + towards * radius - plane.origin).dot(way);
        let ends = heights.map(deep);
        if ends[0].max(ends[1]) <= 4.0 * tolerance || ends[0].min(ends[1]) > margin {
            return None;
        }
        let touch = Line { start: frame.origin + towards * radius, axis: frame.z, aside: frame.z.cross(towards) };
        let corners = [a, b].map(|wall| wall.corners(&touch, heights, margin + size * lean.abs()));
        if !both_reach(&corners, &[0.0], tolerance) {
            return None;
        }
        let line = towards.dot(frame.y).atan2(towards.dot(frame.x));
        let lines = [line].into_iter().chain(ways(radius, tolerance).flat_map(|way| [line - way, line + way]));
        Some(Beside {
            bodies: [a.body, b.body],
            surfaces: [a.number, b.number],
            lines: [lines.map(|line| line.rem_euclid(TAU)).collect(), Vec::new()],
            region: common(&own, &other),
            pair: None,
            crosses: true,
            corners,
        })
    }

    fn along_a_cylinder(a: &Wall, b: &Wall, frame: &Frame, radius: f64, tolerance: f64) -> Option<Beside> {
        let axis = frame.z;
        let reach = a.reach + b.reach;
        let margin = margin(a, b, tolerance);
        let size = (a.bounds.high - a.bounds.low).length().max((b.bounds.high - b.bounds.low).length());
        // From the axis of the first one: the way to the other side, and what is there.
        let (towards, sides, bend) = match b.surface {
            Surface::Cylinder { frame: other, radius: second } => {
                if axis.cross(other.z).length() * size > tolerance {
                    return None;
                }
                let way = other.origin - frame.origin;
                let way = way - axis * way.dot(axis);
                let (distance, towards) = (way.length(), way.unit()?);
                let inside = (distance - (radius - second).abs()).abs() < margin;
                let outside = (distance - (radius + second)).abs() < margin;
                if distance < margin || !(inside || outside) {
                    return None;
                }
                // The narrow one touches the wide one on the side away from the wide one's axis.
                let from_own = if inside && radius < *second { -towards } else { towards };
                let from_other = if inside { from_own } else { -towards };
                let bend = if inside { (1.0 / radius - 1.0 / second).abs() } else { 1.0 / radius + 1.0 / second };
                let other = Side { at: way.dot(from_own), towards: from_other, radius: *second };
                (from_own, [Side { at: 0.0, towards: from_own, radius }, other], bend)
            }
            Surface::Plane { frame: plane } => {
                let height = (plane.origin - frame.origin).dot(plane.z);
                if plane.z.dot(axis).abs() * size > tolerance || (height.abs() - radius).abs() > margin {
                    return None;
                }
                let towards = plane.z * height.signum();
                let other = Side { at: height.abs(), towards, radius: f64::INFINITY };
                (towards, [Side { at: 0.0, towards, radius }, other], 1.0 / radius)
            }
            _ => return None,
        };
        let aside = axis.cross(towards).unit()?;
        let wide = sides.iter().filter(|side| side.radius.is_finite());
        let wide = wide.map(|side| (8.0 * side.radius * reach).sqrt()).fold(0.0, f64::max);
        let mut pair = Pair { sides, aside, at: vec![0.0], around: 0.0, reach, wide, tolerance };
        let deep = pair.gap(0.0);
        let least = pair.sides.iter().map(|side| side.radius).fold(f64::INFINITY, f64::min);
        if deep.abs() > 4.0 * tolerance && pair.gap(least) * deep < 0.0 {
            let place = pair.crossing()?;
            pair.at = vec![-place, 0.0, place];
        }
        pair.around = ((2.0 * (deep.abs() + reach) / bend).sqrt() + 2.0 * wide).min(least);
        // The strip around the line of touch, as long as both.
        let [own, other] = [a, b].map(|wall| wall.bounds.grown(margin));
        let both = common(&own, &other);
        let start = frame.origin + towards * radius;
        let ends = [own, other].map(|bounds| extent(&bounds, axis, frame.origin));
        let (low, high) = (ends[0][0].max(ends[1][0]), ends[0][1].min(ends[1][1]));
        let depth = pair.around * pair.around / least;
        let mut strip = Bounds::NOTHING;
        for height in [low, high] {
            for side in [-pair.around, pair.around] {
                for down in [-depth, depth] {
                    strip.add(start + axis * height + aside * side + towards * down);
                }
            }
        }
        let region = common(&both, &strip.grown(margin));
        let line = Line { start, axis, aside };
        let corners = [a, b].map(|wall| {
            let corners = wall.corners(&line, [low, high], depth + margin);
            corners.into_iter().map(|(place, up)| (place, up + radius)).collect::<Vec<_>>()
        });
        if !both_reach(&corners, &pair.at, tolerance) {
            return None;
        }
        if low > high || region.low.x > region.high.x || region.low.y > region.high.y || region.low.z > region.high.z {
            return None;
        }
        let frames = [Some(frame), if let Surface::Cylinder { frame, .. } = b.surface { Some(frame) } else { None }];
        let lines = [0, 1].map(|i| {
            let frame = frames[i].into_iter();
            frame.flat_map(|frame| pair.at.iter().map(|&at| pair.angle(i, frame, at))).collect()
        });
        let crosses = pair.at.len() > 1;
        let (bodies, surfaces) = ([a.body, b.body], [a.number, b.number]);
        Some(Beside { bodies, surfaces, lines, region, pair: Some(pair), crosses, corners })
    }

    /// Do the surfaces go into each other?
    pub fn crosses(&self) -> bool {
        self.crosses
    }

    /// Are the facets nowhere on the wrong side of each other where both faces are, nor on one another where the surfaces
    /// are apart, and would no two corners become one beside the line of touch? The grids are in the order of their
    /// surfaces. Where a surface has none, or two of its lines are farther apart than a facet is wide, the corners stay.
    pub fn is_in_order(&self, grids: &[Grid]) -> bool {
        let Some(pair) = &self.pair else { return true };
        let ends = self.corners.each_ref().map(|corners| (corners[0].0, corners[corners.len() - 1].0));
        let low = ends[0].0.max(ends[1].0).max(-pair.around);
        let high = ends[0].1.min(ends[1].1).min(pair.around);
        if low > high {
            return true;
        }
        let is_between = |place: &f64| *place >= low && *place <= high;
        let mut corners = self.corners.clone();
        for (i, corners) in corners.iter_mut().enumerate() {
            let Ok(found) = grids.binary_search_by_key(&self.surfaces[i], |grid| grid.surface) else { continue };
            *corners = pair.with_lines(i, corners, &pair.lines(i, &grids[found]), grids[found].widest);
        }
        if pair.has_twins(&corners, is_between) {
            return false;
        }
        let sign = pair.gap(pair.around).signum();
        let is_right = |place: f64| {
            let [a, b] = [0, 1].map(|i| pair.facet(i, &corners[i], place));
            let (apart, near) = ((b - a) * sign, 2.0 * pair.tolerance);
            apart > near || apart >= -near && pair.gap(place).abs() <= 2.0 * near
        };
        let places = corners.iter().flatten().map(|corner| corner.0).chain(pair.at.iter().copied());
        places.filter(is_between).chain([low, high]).all(is_right)
    }

    /// Gives each of two grids the lines of the other one where the surfaces are close together. Tells whether one of
    /// them has got a new one.
    pub fn exchange(&self, grids: [&mut Grid; 2]) -> bool {
        let Some(pair) = &self.pair else { return false };
        let [a, b] = grids;
        let images = |i: usize, from: &Grid, to: &Grid| -> Vec<f64> {
            let places = from.angles.iter().filter_map(|&angle| pair.place(i, &from.frame, angle));
            places.filter(|&place| pair.is_close(place)).map(|place| pair.angle(1 - i, &to.frame, place)).collect()
        };
        let (for_b, for_a) = (images(0, a, b), images(1, b, a));
        let new =
            [(a, for_a), (b, for_b)].map(|(grid, angles)| angles.into_iter().filter(|&at| grid.insert(at)).count());
        new != [0, 0]
    }

    /// Takes away the lines of a grid at which the surfaces are so close together that their points would become one.
    pub fn thin_out(&self, i: usize, grid: &mut Grid) {
        let Some(pair) = &self.pair else { return };
        let frame = grid.frame;
        grid.angles.retain(|&angle| pair.place(i, &frame, angle).is_none_or(|place| !pair.is_one(place)));
    }
}

/// How far to the side a cylinder that leans into a plane gets lines, as angles from the widest to the narrowest curve in
/// which it can dip in. They depend on nothing but its radius: two rods of a size that meet in a corner lean into each
/// other's walls, and where their corners were only almost in the same places, thin slivers would stay between them.
fn ways(radius: f64, tolerance: f64) -> impl Iterator<Item = f64> {
    let widest = 2.0 * (1.0 - (geom::DISTANCE / radius).min(1.0)).acos();
    let least = (8.0 * tolerance / radius).sqrt();
    std::iter::successors(Some(widest), |way| Some(way / 1.5))
        .take_while(move |&way| way > least)
        .filter(|&way| way < 1.0)
}

/// Surfaces that touch get lines in the same places. The grids are in the order of their surfaces.
pub fn exchange(grids: &mut [Grid], besides: &[&Beside]) {
    let place = |grids: &[Grid], number: u32| grids.binary_search_by_key(&number, |grid| grid.surface).ok();
    // A new line can belong to a second pair, too.
    for _ in 0..4 {
        let mut any = false;
        for beside in besides {
            let [Some(a), Some(b)] = beside.surfaces.map(|number| place(grids, number)) else { continue };
            if let Ok(pair) = grids.get_disjoint_mut([a, b]) {
                any |= beside.exchange(pair);
            }
        }
        if !any {
            break;
        }
    }
    for beside in besides {
        for (i, number) in beside.surfaces.into_iter().enumerate() {
            if let Some(place) = place(grids, number) {
                beside.thin_out(i, &mut grids[place]);
            }
        }
    }
}

impl Pair {
    /// From the first surface to the second one.
    fn gap(&self, aside: f64) -> f64 {
        let [a, b] = &self.sides;
        b.height(a.towards, aside) - a.height(a.towards, aside)
    }

    /// Are the surfaces so close together here that their points would become one, beside the places where they touch or
    /// cross?
    fn is_one(&self, place: f64) -> bool {
        let near = 2.0 * self.tolerance;
        self.gap(place).abs() <= 2.0 * near && self.at.iter().all(|at| (at - place).abs() > near)
    }

    /// Would two corners become one beside the line of touch? Not if a corner there stands off its own surface: then its
    /// body was made along the facets of the other one, and new lines would part the two.
    fn has_twins(&self, corners: &[Vec<(f64, f64)>; 2], is_between: impl Fn(&f64) -> bool) -> bool {
        let near = 2.0 * self.tolerance;
        let close =
            |i: usize| corners[i].iter().filter(|(place, _)| is_between(place) && self.gap(*place).abs() <= 2.0 * near);
        let is_exact = |i: usize| {
            let side = &self.sides[i];
            close(i).all(|(place, height)| (side.height(self.sides[0].towards, *place) - height).abs() <= 2.0 * near)
        };
        // A corner on a flat wall needs no other corner to become one with.
        let has_corner = |i: usize, place: f64| {
            self.sides[i].radius.is_infinite() || corners[i].iter().any(|corner| (corner.0 - place).abs() <= near)
        };
        let is_twin = |place: f64| self.is_one(place) && has_corner(0, place) && has_corner(1, place);
        is_exact(0) && is_exact(1) && (0..2).any(|i| close(i).any(|(place, _)| is_twin(*place)))
    }

    /// The places of the lines that one of the two has on this side.
    fn lines(&self, i: usize, grid: &Grid) -> Vec<f64> {
        let mut lines: Vec<f64> = grid.angles.iter().filter_map(|&angle| self.place(i, &grid.frame, angle)).collect();
        lines.sort_unstable_by(f64::total_cmp);
        lines
    }

    /// The corners of one of the two when it has got these lines; its widest facet is given as an angle.
    fn with_lines(&self, i: usize, corners: &[(f64, f64)], lines: &[f64], widest: f64) -> Vec<(f64, f64)> {
        let wide = widest * self.sides[i].radius + 4.0 * self.tolerance;
        let stays = |place: f64| {
            let after = lines.partition_point(|&line| line < place);
            let around = after.checked_sub(1).map(|before| lines[before]).zip(lines.get(after));
            around.is_none_or(|(from, to)| to - from > wide)
        };
        let mut all: Vec<(f64, f64)> = corners.iter().copied().filter(|corner| stays(corner.0)).collect();
        all.extend(lines.iter().map(|&line| (line, self.sides[i].height(self.sides[0].towards, line))));
        all.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        all
    }

    /// The height of one of the two between its corners.
    fn facet(&self, i: usize, corners: &[(f64, f64)], place: f64) -> f64 {
        let after = corners.partition_point(|corner| corner.0 < place);
        let before = after.checked_sub(1).map(|before| corners[before]);
        match (before, corners.get(after)) {
            (Some(from), Some(to)) => from.1 + (to.1 - from.1) * ((place - from.0) / (to.0 - from.0)),
            (Some(end), None) | (None, Some(&end)) if (end.0 - place).abs() <= 4.0 * self.tolerance => end.1,
            _ => self.sides[i].height(self.sides[0].towards, place),
        }
    }

    /// How far aside they cross.
    fn crossing(&self) -> Option<f64> {
        let [a, b] = &self.sides;
        let height = if b.radius.is_infinite() {
            b.at
        } else {
            (b.at * b.at + a.radius * a.radius - b.radius * b.radius) / (2.0 * b.at)
        };
        let square = a.radius * a.radius - height * height;
        (square > 0.0).then(|| square.sqrt())
    }

    /// Could facets here cross each other although the surfaces do not?
    fn is_close(&self, place: f64) -> bool {
        let ends = [(place.abs() - self.wide).max(0.0), place.abs() + self.wide].map(|aside| self.gap(aside));
        ends[0] * ends[1] <= 0.0 || ends[0].abs().min(ends[1].abs()) < self.reach
    }

    /// The angle of a place on one of the two.
    fn angle(&self, i: usize, frame: &Frame, place: f64) -> f64 {
        let Side { towards, radius, .. } = self.sides[i];
        let sine = (place / radius).clamp(-1.0, 1.0);
        let way = towards * (1.0 - sine * sine).sqrt() + self.aside * sine;
        way.dot(frame.y).atan2(way.dot(frame.x)).rem_euclid(TAU)
    }

    /// The place at an angle of one of the two; `None` on the side that is away from the other one.
    fn place(&self, i: usize, frame: &Frame, angle: f64) -> Option<f64> {
        let way = frame.x * angle.cos() + frame.y * angle.sin();
        (way.dot(self.sides[i].towards) > 0.0).then(|| way.dot(self.aside) * self.sides[i].radius)
    }
}

/// Do both have a corner on either side of the same place, or there?
fn both_reach(corners: &[Vec<(f64, f64)>; 2], places: &[f64], tolerance: f64) -> bool {
    let has = |corners: &Vec<(f64, f64)>, at: f64| match (corners.first(), corners.last()) {
        (Some(first), Some(last)) => first.0 <= at + 2.0 * tolerance && last.0 >= at - 2.0 * tolerance,
        _ => false,
    };
    places.iter().any(|&at| corners.iter().all(|corners| has(corners, at)))
}

fn common(a: &Bounds, b: &Bounds) -> Bounds {
    let most = |p: Vec3, q: Vec3| Vec3::new(p.x.max(q.x), p.y.max(q.y), p.z.max(q.z));
    let least = |p: Vec3, q: Vec3| Vec3::new(p.x.min(q.x), p.y.min(q.y), p.z.min(q.z));
    Bounds { low: most(a.low, b.low), high: least(a.high, b.high) }
}

/// Where a box begins and ends along a direction, counted from a point.
fn extent(bounds: &Bounds, way: Vec3, from: Vec3) -> [f64; 2] {
    let middle = (bounds.low + bounds.high) / 2.0;
    let half = (bounds.high - bounds.low) / 2.0;
    let size = half.x * way.x.abs() + half.y * way.y.abs() + half.z * way.z.abs();
    let at = (middle - from).dot(way);
    [at - size, at + size]
}
