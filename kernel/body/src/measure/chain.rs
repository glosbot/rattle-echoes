// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines and arcs that follow each other along the free border of a surface body, found from the points of the mesh.
//!
//! A sheet knows only the surface that it lies on. Where a straight side goes on smoothly into a round corner, neither a
//! kink nor a surface tells that there are two curves; one spline through all points would cut the corner.

use super::guess::circle;
use super::order::turn;
use num::Vec3;

/// So near to a line or an arc its points lie, in millimetres. The points of another smooth curve, set as far apart as
/// facets of 0.002 mm ask for, lie a thousand times farther from the circle through three of them.
const ON: f64 = 1e-7;
/// So many points tell an arc: any three lie on a circle.
const ARC: usize = 4;
/// So far, in radians, an arc turns between two of its points at most. Corners of a polygon lie on a circle, too.
const STEP: f64 = 0.5;
/// A straight side of one step, without a point between its ends, counts only where it goes on smoothly, up to this
/// angle in radians, into the arcs beside it.
const SMOOTH: f64 = 1e-4;

/// One line or arc: up to which point it reaches, and its directions at the start and at the end.
struct Part {
    end: usize,
    single: bool,
    ways: [Vec3; 2],
}

/// The points at which lines and arcs change, when the whole row is made of such pieces; `None` when it is not. A row
/// that runs around ends with its first point; then the first change can lie at any place.
pub(super) fn changes(points: &[Vec3], ring: bool) -> Option<Vec<usize>> {
    let steps = points.len() - 1;
    if steps < 2 {
        return None;
    }
    let from = |first: usize| -> Vec<Vec3> { (0..=steps).map(|i| points[(first + i) % steps]).collect() };
    // A ring is walked from a change on: where the longest piece ends that one time around finds. The end of the first
    // one is none for sure: a short side between two arcs and one step of each have their four points on a circle, too
    let mut first = 0;
    if ring {
        let (mut at, mut long) = (0, 0);
        while at < steps {
            let part = longest(&from(at), 0)?;
            at += part.end;
            if !part.single && part.end > long {
                (first, long) = (at % steps, part.end);
            }
        }
        if long == 0 {
            return None;
        }
    }
    let row = if ring { from(first) } else { points.to_vec() };
    let mut parts: Vec<Part> = Vec::new();
    while parts.last().map_or(0, |part| part.end) < steps {
        let part = longest(&row, parts.last().map_or(0, |part| part.end))?;
        parts.push(part);
    }
    let count = parts.len();
    for (i, part) in parts.iter().enumerate().filter(|(_, part)| part.single) {
        let before = if i > 0 { Some(i - 1) } else { ring.then(|| count - 1) };
        let after = if i + 1 < count { Some(i + 1) } else { ring.then_some(0) };
        // Two steps after each other are the points of some other curve
        let smooth = |other: Option<usize>, end: usize| {
            other.is_none_or(|other| {
                let other = &parts[other];
                !other.single && turn(other.ways[1 - end], part.ways[end]) < SMOOTH
            })
        };
        if !smooth(before, 0) || !smooth(after, 1) {
            return None;
        }
    }
    let ends = parts[..count - 1].iter().map(|part| (first + part.end) % steps);
    let mut found: Vec<usize> = if ring { ends.chain([first]).collect() } else { ends.collect() };
    found.sort_unstable();
    Some(found)
}

/// The longest line or arc from a point on. Where neither holds more than the next point, it is the step to that one.
fn longest(points: &[Vec3], from: usize) -> Option<Part> {
    let row = &points[from..];
    let line = straight(row);
    match arc(row) {
        Some((end, ways)) if end > line => Some(Part { end: from + end, single: false, ways }),
        _ => {
            let way = (row[line] - row[0]).unit()?;
            Some(Part { end: from + line, single: line == 1, ways: [way; 2] })
        }
    }
}

/// How many steps from the first point on lie on one line.
fn straight(row: &[Vec3]) -> usize {
    let on = |end: usize| {
        let Some(way) = (row[end] - row[0]).unit() else { return false };
        let mut last = 0.0;
        row[1..=end].iter().all(|&p| {
            let along = (p - row[0]).dot(way);
            let forward = along >= last;
            last = along;
            forward && (p - row[0] - way * along).length() <= ON
        })
    };
    (2..row.len()).take_while(|&end| on(end)).last().unwrap_or(1)
}

/// How many steps from the first point on lie on one circle, and its directions at both ends.
fn arc(row: &[Vec3]) -> Option<(usize, [Vec3; 2])> {
    let holds = |end: usize| {
        let curve = circle(&row[..=end], false)?;
        let geom::Curve::Circle { frame, radius } = &curve else { return None };
        let mut last = 0.0;
        for (i, &p) in row[..=end].iter().enumerate() {
            let place = frame.local(p);
            let at = if i == 0 { 0.0 } else { geom::angle_near(curve.nearest(p) - curve.nearest(row[0]), last) };
            let off = (place.x.hypot(place.y) - radius).hypot(place.z);
            if off > ON || (at - last).abs() > STEP || (i > 1 && at.abs() <= last.abs()) {
                return None;
            }
            last = at;
        }
        // Less than a whole turn, otherwise it would have been taken for a circle
        let way = |p: Vec3| frame.z.cross(p - frame.origin).unit().map(|way| way * last.signum());
        Some([way(row[0])?, way(row[end])?])
    };
    (ARC - 1..row.len()).map_while(|end| holds(end).map(|ways| (end, ways))).last()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Vec3 {
        Vec3::new(x, y, 0.0)
    }

    /// A rectangle of 20 x 10 with corners of the radius 2, `steps` to each corner; `half` puts a point into each side.
    fn rounded(steps: i32, half: bool) -> Vec<Vec3> {
        let mut points = Vec::new();
        for (k, (x, y)) in [(18.0, 2.0), (18.0, 8.0), (2.0, 8.0), (2.0, 2.0)].into_iter().enumerate() {
            for i in 0..=steps {
                let angle = (k as f64 - 1.0 + f64::from(i) / f64::from(steps)) * std::f64::consts::FRAC_PI_2;
                points.push(at(x + 2.0 * angle.cos(), y + 2.0 * angle.sin()));
            }
            if half {
                points.push([at(20.0, 5.0), at(10.0, 10.0), at(0.0, 5.0), at(10.0, 0.0)][k]);
            }
        }
        points.push(points[0]);
        points
    }

    #[test]
    fn a_rounded_rectangle() {
        for (half, side) in [(false, 1), (true, 2)] {
            for turned in 0..5 {
                let mut points = rounded(6, half);
                points.pop();
                points.rotate_left(turned);
                points.push(points[0]);
                let steps = points.len() - 1;
                let mut wanted: Vec<usize> = (0..4)
                    .flat_map(|k| [k * (6 + side), k * (6 + side) + 6])
                    .map(|i| (i + steps - turned) % steps)
                    .collect();
                wanted.sort_unstable();
                assert_eq!(changes(&points, true), Some(wanted), "{half} {turned}");
            }
        }
    }

    #[test]
    fn other_curves_are_no_chain() {
        // An ellipse and a wave, with the steps of facets
        let oval: Vec<Vec3> =
            (0..=60).map(|i| f64::from(i % 60) * 0.10471975512).map(|a| at(9.0 * a.cos(), 5.0 * a.sin())).collect();
        assert_eq!(changes(&oval, true), None);
        let wave: Vec<Vec3> = (0..=40).map(|i| f64::from(i) * 0.1).map(|x| at(x, x.sin())).collect();
        assert_eq!(changes(&wave, false), None);
        // A side of one step that turns sharply into an arc could be a part of anything
        let bent = [at(-3.0, 1.0), at(0.0, 0.0), at(0.8, 0.0), at(1.5, 0.2)];
        assert_eq!(changes(&bent, false), None);
    }
}
