// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What another program makes of the faces in a file: a look at the borders from its side before they are written.
//!
//! A reader knows a face by its surface and its borders, and takes what lies to their left, seen from outside. Around a
//! sphere, a ring or a closed spline surface both sides of a border are a part of the surface. A border that runs the
//! wrong way, or a splinter whose two sides cross each other, then stands for all the rest. So the area to the left of
//! the borders has to be the one that the face has.
//!
//! On a spline surface that takes long, and only two things go wrong there: the side of the border, and a border that
//! jumps from one place of the surface to another one in a corner, because an edge is missing where the surface meets
//! itself. The area is looked for only where a border jumps.

use super::chart::{Chart, Step, area, beside, is_across};
use super::scene::Pieces;
use crate::exact::{Loop, Side};
use geom::{Curve, SplineSurface, Surface};
use std::f64::consts::TAU;

/// A body is the same when no more than this part of its area is read as something else.
const SAME: f64 = 1e-5;
/// Where the way around a surface is shorter than this for a radian, in millimetres, it has no u.
const FLAT: f64 = 1e-6;
/// The end of a meridian this close to a pole is there, in radians.
const POLE: f64 = 1e-6;
/// A border around less than this part of a spline surface is around nothing.
const NOTHING: f64 = 1e-12;
/// Places and weights for a sum over three places between 0 and 1.
const GAUSS: [(f64, f64); 3] =
    [(0.112_701_665_379_258_3, 5.0 / 18.0), (0.5, 8.0 / 18.0), (0.887_298_334_620_741_7, 5.0 / 18.0)];
/// The sum over three places goes no farther around than this, in radians, but with no more than `MOST` sums for a step.
const AROUND: f64 = 0.1;
const MOST: f64 = 64.0;
/// So many places each way tell how large a spline surface is.
const PLACES: usize = 64;
/// A border that goes on this far away jumps, as a part of the width of the surface.
const JUMP: f64 = 0.01;
/// The places of a jump are one point of the surface when the one between them is no farther from the corner than this, in
/// millimetres, or twice as far as they are.
const POINT: f64 = 1e-3;

/// The faces of a body that are another part of their surface for a reader.
pub struct Misread {
    /// The one with the largest difference comes first. Without these the body would be the same.
    pub faces: Vec<usize>,
    /// The area of all faces of the body, and the area that a reader finds, in mm².
    pub area: [f64; 2],
}

/// `None` when a reader finds the same body. Faces in `without` are left out: they have no seam, so that there is more than
/// one way to read them.
pub fn misread(pieces: &Pieces, without: &[usize]) -> Option<Misread> {
    let own: f64 = pieces.areas.iter().sum();
    let (mut all, mut other) = (own, Vec::new());
    for number in (0..pieces.faces.len()).filter(|number| !without.contains(number)) {
        if let Some(found) = found(pieces, number) {
            all += found.area - pieces.areas[number];
            other.push((number, found.other));
        }
    }
    other.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut rest: f64 = other.iter().map(|(_, other)| other).sum();
    let mut faces = Vec::new();
    for (number, other) in other {
        if rest <= SAME * own {
            break;
        }
        rest -= other;
        faces.push(number);
    }
    (!faces.is_empty()).then_some(Misread { faces, area: [own, all] })
}

/// What a reader makes of one face.
struct Found {
    /// The area to the left of its borders.
    area: f64,
    /// How much of the surface it takes for the face, or not, and should not. An area can be right by chance: it is when
    /// half of a ring is read as the other half.
    other: f64,
}

/// `None` on a surface that does not go around, where a border has only one inside. A spline surface can meet itself
/// without that.
fn found(pieces: &Pieces, number: usize) -> Option<Found> {
    let face = &pieces.faces[number];
    let edges = |border: &Loop| if let Loop::Edges(sides) = border { Some(sides.clone()) } else { None };
    let borders: Vec<Vec<Side>> = face.loops.iter().filter_map(edges).collect();
    let near = beside(face, &pieces.edges)?;
    let chart = Chart::of_spline(&face.surface).or_else(|| Chart::new(&face.surface, near))?;
    let is_broken = match &face.surface {
        Surface::Spline(spline) => borders.iter().any(|sides| jumps(&chart, spline, pieces, sides)),
        _ => false,
    };
    if !is_broken && !chart.closed.contains(&true) {
        return None;
    }
    let traces: Vec<Vec<Step>> = borders.iter().map(|sides| chart.trace(pieces, sides, face.flipped)).collect();
    // Seen along the normal of the surface, the face is to the left or to the right
    let sign = if face.flipped { -1.0 } else { 1.0 };
    // The poles of a ball, and the tips of a ring that crosses its axis
    let (middle, tip) = ((chart.range[1].0 + chart.range[1].1) / 2.0, chart.range[1].1);
    let has_poles = chart.pole(0, 0).is_some() && chart.pole(0, 1).is_some();
    // The area below a height v for each radian around the axis, and the whole of the surface
    let below = |v: f64| match face.surface {
        Surface::Cylinder { radius, .. } => radius * v,
        Surface::Cone { radius, half_angle, .. } => {
            let out = radius + v * half_angle.tan();
            out * out.abs() / (2.0 * half_angle.sin())
        }
        Surface::Sphere { radius, .. } => radius * radius * v.sin(),
        // From the middle of a lemon or an apple, or from the outer side of a whole ring
        Surface::Torus { major, minor, .. } => {
            let middle = if chart.closed[1] { 0.0 } else { middle };
            minor * (major * (v - middle) + minor * (v.sin() - middle.sin()))
        }
        Surface::Plane { .. } | Surface::Spline(_) => 0.0,
    };
    let own = pieces.areas[number];
    let whole = match &face.surface {
        Surface::Sphere { radius, .. } => 2.0 * TAU * radius * radius,
        Surface::Torus { .. } if has_poles => 2.0 * TAU * below(tip).abs(),
        Surface::Torus { major, minor, .. } => TAU * TAU * major * minor,
        Surface::Spline(spline) => {
            if is_broken {
                let area = enclosed(&chart, spline, &traces).abs();
                return Some(Found { area, other: (area - own).abs() });
            }
            // Only the side is known here, and not even that where a border still runs around
            let runs_around = (0..2).any(|way| traces.iter().any(|steps| chart.turns(way, steps) != 0));
            let is_other = !runs_around && sign * area(&traces) < -NOTHING * chart.turn(0) * chart.turn(1);
            let whole = if is_other { size(spline) } else { 0.0 };
            return Some(Found { area: if is_other { whole - own } else { own }, other: whole });
        }
        Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. } => 0.0,
    };
    // A surface can begin far from the face. Then every error of a sum around a border counts as much as that way is long,
    // so the heights are measured from the middle of the borders. Around a tip or a tube only the true height will do.
    let runs_around: i32 = traces.iter().map(|steps| chart.turns(0, steps)).sum();
    let base = match face.surface {
        Surface::Cylinder { .. } | Surface::Cone { .. } if runs_around == 0 => {
            let heights = traces.iter().flatten().map(|step| step.at[1]);
            let (low, high) = heights.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
            below((low + high) / 2.0)
        }
        _ => 0.0,
    };
    let mut sum = 0.0;
    for (sides, steps) in borders.iter().zip(&traces) {
        let curve = |side: usize| &pieces.edges[sides[side].edge as usize].curve.curve;
        for two in steps.windows(2).filter(|two| two[0].side == two[1].side) {
            let stays = two[0].t == two[1].t;
            // What goes around in a pole is counted by `over_poles`
            if stays && has_poles {
                continue;
            }
            // The step around is known from its ends, so the sum over places is only needed for what differs from the middle:
            // over the knots of a spline it is 1e-5 off. In a pole the ends say nothing. In the tip of a cone or a ring a
            // border goes around without a length, and there they say all.
            let is_pole = |step: &Step| face.surface.derivatives(step.at[0], step.at[1]).u.length() < FLAT;
            let level = if has_poles || !stays && two.iter().any(is_pole) {
                0.0
            } else {
                below((two[0].at[1] + two[1].at[1]) / 2.0) - base
            };
            sum -= sign * level * (two[1].at[0] - two[0].at[0]);
            if stays {
                continue;
            }
            // Beside a pole a step can go far around
            let count = ((two[1].at[0] - two[0].at[0]).abs() / AROUND).ceil().clamp(1.0, MOST);
            let curve = curve(two[0].side);
            for ends in smooth_parts(curve, two[0].t, two[1].t).windows(2) {
                let way = (ends[1] - ends[0]) / count;
                for (part, weight) in
                    (0..count as usize).flat_map(|i| GAUSS.map(|(part, weight)| (i as f64 + part, weight)))
                {
                    let [p, along, _] = curve.derivatives(ends[0] + way * part);
                    let [u, v] = chart.place(p);
                    let v = if chart.closed[1] { v + ((two[0].at[1] - v) / TAU).round() * TAU } else { v };
                    let around = face.surface.derivatives(u, v).u;
                    sum -= sign * weight * way * (below(v) - base - level) * along.dot(around) / around.dot(around);
                }
            }
        }
        if has_poles {
            sum += over_poles(&chart, sides, steps, curve, sign) * below(tip);
        }
    }
    // Across the axis `below` counts backwards
    if is_across(face, &pieces.edges) {
        sum = -sum;
    }
    if sum < 0.0 && whole > 0.0 {
        return Some(Found { area: whole + sum, other: whole });
    }
    // A pipe or a cone is endless on the other side, so a reader turns the border round
    Some(Found { area: sum.abs(), other: (sum.abs() - own).abs() })
}

/// A step along a curve, divided at the knots of a spline. How fast the place moves can change there, and three places in
/// a step over a knot give a wrong sum: 0.00003 radians too little cost a face of 470 mm² 0.016 mm².
fn smooth_parts(curve: &Curve, from: f64, to: f64) -> Vec<f64> {
    let mut parts = vec![from];
    if let Curve::Spline(spline) = curve {
        let (low, high) = (from.min(to), from.max(to));
        parts.extend(spline.knots.iter().filter(|knot| **knot > low && **knot < high));
        if to < from {
            parts[1..].reverse();
        }
        parts.dedup();
    }
    parts.push(to);
    parts
}

/// How far a border turns in the poles of its surface, in radians. There the way around has no length, but the face lies on
/// one side of all of it.
fn over_poles<'a, 'b>(
    chart: &Chart,
    sides: &[Side],
    steps: &'b [Step],
    curve: impl Fn(usize) -> &'a Curve,
    sign: f64,
) -> f64 {
    let parts: Vec<&[Step]> = steps.chunk_by(|a, b| a.side == b.side).collect();
    let around = |a: &Step, b: &Step| chart.place(curve(a.side).point((a.t + b.t) / 2.0))[0];
    let (low, high) = chart.range[1];
    let up = |v: f64| v - (low + high) / 2.0;
    let mut angle = 0.0;
    for (i, part) in parts.iter().enumerate() {
        let ([.., end], [start, after, ..]) = (*part, parts[(i + 1) % parts.len()]) else { continue };
        // The last step can stand there twice, before and behind the way around the pole
        let Some(before) = part.iter().rev().find(|step| step.t != end.t) else { continue };
        if (high - low) / 2.0 - up(end.at[1]).abs() > POLE {
            continue;
        }
        let turn = (around(before, end) - around(start, after)) * sign * up(end.at[1]).signum();
        // Up the seam and down again goes past all of the surface
        let is_seam = sides[end.side].edge == sides[start.side].edge;
        angle += if is_seam { TAU } else { turn.rem_euclid(TAU) };
    }
    angle
}

/// Whether a border goes on at another place of the surface than the one where it came to a corner.
fn jumps(chart: &Chart, spline: &SplineSurface, pieces: &Pieces, sides: &[Side]) -> bool {
    (0..sides.len()).any(|i| {
        let (side, next) = (sides[i], sides[(i + 1) % sides.len()]);
        let (a, b) = (chart.beside(pieces, side, true), chart.beside(pieces, next, false));
        if (0..2).all(|way| chart.closed[way] || (a[way] - b[way]).abs() <= JUMP * chart.turn(way)) {
            return false;
        }
        // All of one side of the surface can be a single point
        let edge = &pieces.edges[side.edge as usize];
        let corner = pieces.corners[if side.forward { edge.end } else { edge.start } as usize];
        let off = |[u, v]: [f64; 2]| (spline.point(u, v) - corner).length();
        off([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]) > POINT + 2.0 * off(a).max(off(b))
    })
}

/// The area to the left of borders on a spline surface, roughly.
fn enclosed(chart: &Chart, spline: &SplineSurface, traces: &[Vec<Step>]) -> f64 {
    let [(u0, _), (v0, _)] = chart.range;
    let (wide, high) = (chart.turn(0) / PLACES as f64, chart.turn(1) / PLACES as f64);
    // The area below each v, for one unit of u
    let column = |i: usize| {
        let mut below = vec![0.0];
        for j in 0..PLACES {
            let on = spline.derivatives(u0 + wide * (i as f64 + 0.5), v0 + high * (j as f64 + 0.5));
            below.push(below[j] + on.u.cross(on.v).length() * high);
        }
        below
    };
    let columns: Vec<Vec<f64>> = (0..PLACES).map(column).collect();
    let below = |[u, v]: [f64; 2]| {
        let whole = |at: f64| if at >= PLACES as f64 { PLACES - 1 } else { at.max(0.0) as usize };
        let column = &columns[whole(((u - u0) / wide).rem_euclid(PLACES as f64))];
        // Around a surface that is closed in v, too, it is once more all of it for every turn
        let row = (v - v0) / high;
        let turns = if chart.closed[1] { (row / PLACES as f64).floor() } else { 0.0 };
        let row = (row - turns * PLACES as f64).clamp(0.0, PLACES as f64);
        let j = whole(row);
        turns * column[PLACES] + column[j] + (column[j + 1] - column[j]) * (row - j as f64)
    };
    let one = |two: &[Step]| {
        let [a, b] = [two[0].at, two[1].at];
        (b[0] - a[0]) * below([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
    };
    -traces.iter().flat_map(|steps| steps.windows(2)).filter(|two| two[0].side == two[1].side).map(one).sum::<f64>()
}

/// The area of a whole spline surface, roughly.
fn size(spline: &SplineSurface) -> f64 {
    let ((u0, u1), (v0, v1)) = (spline.domain_u(), spline.domain_v());
    let at = |(start, end): (f64, f64), i: usize| start + (end - start) * (i as f64 + 0.5) / PLACES as f64;
    let one = |i: usize, j: usize| {
        let on = spline.derivatives(at((u0, u1), i), at((v0, v1), j));
        on.u.cross(on.v).length()
    };
    let sum: f64 = (0..PLACES).flat_map(|i| (0..PLACES).map(move |j| (i, j))).map(|(i, j)| one(i, j)).sum();
    sum * (u1 - u0) * (v1 - v0) / (PLACES * PLACES) as f64
}

#[cfg(test)]
mod tests {
    use super::super::seams;
    use super::*;
    use crate::exact::{Edge, Face};
    use geom::{Frame, Segment};
    use num::Vec3;

    /// A face of a sphere with a radius of 2 and this border. Its area is what it says to have.
    fn face(edges: Vec<Edge>, corners: Vec<Vec3>, sides: &[(u32, bool)], area: f64) -> Pieces {
        let side = |&(edge, forward): &(u32, bool)| Side { edge, forward };
        let face = Face {
            name: String::new(),
            color: None,
            surface: Surface::Sphere { frame: Frame::WORLD, radius: 2.0 },
            flipped: false,
            loops: vec![Loop::Edges(sides.iter().map(side).collect())],
        };
        Pieces { faces: vec![face], triangles: vec![Vec::new()], areas: vec![area], edges, corners }
    }

    #[test]
    fn a_cap_is_what_lies_to_the_left_of_its_border() {
        // A cap of the height h has the area 2 π r h, and the sphere 4 π r²
        let (small, large) = (TAU * 2.0 * 0.5, TAU * 2.0 * 3.5);
        for (forward, own, other) in [(true, small, large), (false, large, small)] {
            let frame = Frame { origin: Vec3::Z * 1.5, ..Frame::WORLD };
            let curve = Segment { curve: Curve::Circle { frame, radius: 1.75f64.sqrt() }, start: 0.0, end: TAU };
            let corner = curve.start_point();
            let mut pieces = face(vec![Edge { curve, start: 0, end: 0 }], vec![corner], &[(0, forward)], own);
            assert!(seams::add(&mut pieces).is_empty());
            assert!((found(&pieces, 0).unwrap().area - own).abs() < 1e-9);
            assert!(misread(&pieces, &[]).is_none());
            pieces.areas[0] = other;
            let wrong = misread(&pieces, &[]).unwrap();
            assert_eq!(wrong.faces, [0]);
            assert!((wrong.area[0] - other).abs() < 1e-9 && (wrong.area[1] - own).abs() < 1e-9);
            assert!(misread(&pieces, &[0]).is_none());
        }
    }

    #[test]
    fn a_splinter_with_crossed_sides_is_the_rest_of_the_sphere() {
        // Two arcs from one corner up to another: along the meridian of x, and 0.001 mm east of it in the middle
        let (half, tilt) = (0.1f64, 0.1f64);
        let corners = vec![Vec3::new(half.cos(), 0.0, -half.sin()) * 2.0, Vec3::new(half.cos(), 0.0, half.sin()) * 2.0];
        let arc = |tilt: f64| {
            let (x, z) = (Vec3::new(tilt.cos(), tilt.sin(), 0.0), Vec3::new(tilt.sin(), -tilt.cos(), 0.0));
            let out = z.dot(corners[0]);
            let frame = Frame { origin: z * out, x, y: Vec3::Z, z };
            let radius = (4.0 - out * out).sqrt();
            let end = (corners[1].z / radius).asin();
            Edge { curve: Segment { curve: Curve::Circle { frame, radius }, start: -end, end }, start: 0, end: 1 }
        };
        let edges = vec![arc(0.0), arc(tilt)];
        assert!((edges[1].curve.end_point() - corners[1]).length() < 1e-12);
        let right = found(&face(edges.clone(), corners.clone(), &[(1, true), (0, false)], 0.0), 0).unwrap().area;
        // Two thirds of its height and its width, as under a parabola
        assert!((right - 2.0 / 3.0 * 0.4 * 0.001).abs() < 1e-5, "{right}");
        let pieces = face(edges, corners, &[(0, true), (1, false)], right);
        let wrong = misread(&pieces, &[]).unwrap();
        assert_eq!(wrong.faces, [0]);
        assert!((wrong.area[1] - (8.0 * TAU - right)).abs() < 1e-9);
    }

    #[test]
    fn a_pipe_that_begins_far_away_is_found() {
        // A window in a pipe, 0.2 mm wide and 0.1 mm high, 750 mm from where the pipe begins and 750 mm from the origin.
        // Its lower side is a spline that lies 1e-5 mm beside it, as the edges of a file do; were all sides so, the errors would
        // take each other away
        let frame = Frame { origin: Vec3::new(750.0, -300.0, 0.0), ..Frame::WORLD };
        let (radius, high) = (5.0, 750.0);
        let place =
            |u: f64, v: f64, off: f64| frame.origin + Vec3::new(u.cos() * (radius + off), u.sin() * (radius + off), v);
        let corners = [(0.0, 0.0), (0.04, 0.0), (0.05, 0.1), (0.01, 0.1)].map(|(u, v)| place(u, high + v, 0.0));
        let side = |from: (f64, f64), to: (f64, f64)| {
            let at = |i: usize| {
                let part = i as f64 / 6.0;
                let off = if i % 6 == 0 || from.1 != to.1 || from.1 > 0.0 { 0.0 } else { 1e-5 };
                place(from.0 + (to.0 - from.0) * part, high + from.1 + (to.1 - from.1) * part, off)
            };
            let spline = geom::Spline::through(&(0..=6).map(at).collect::<Vec<_>>(), None, None).unwrap();
            let (start, end) = spline.domain();
            Segment { curve: Curve::Spline(std::sync::Arc::new(spline)), start, end }
        };
        let ways = [(0.0, 0.0), (0.04, 0.0), (0.05, 0.1), (0.01, 0.1), (0.0, 0.0)];
        let edges =
            (0..4).map(|i| Edge { curve: side(ways[i], ways[i + 1]), start: i as u32, end: (i as u32 + 1) % 4 });
        let own = 0.04 * radius * 0.1;
        let sides = [(0, true), (1, true), (2, true), (3, true)];
        let mut pieces = face(edges.collect(), corners.to_vec(), &sides, own);
        pieces.faces[0].surface = Surface::Cylinder { frame, radius };
        let found = found(&pieces, 0).unwrap().area;
        assert!((found / own - 1.0).abs() < 1e-5, "{found} instead of {own}");
        assert!(misread(&pieces, &[]).is_none());
    }

    #[test]
    fn a_ring_is_found_with_its_seams() {
        // Half of a ring, cut at x = 0: π times the way around the tube times the radius of its middle
        let half = |minor: f64| Surface::Torus { frame: Frame::WORLD, major: 5.0, minor };
        let end = |x: f64| {
            let frame = Frame { origin: Vec3::X * x, x: Vec3::X * x.signum(), y: Vec3::Z, z: -Vec3::Y * x.signum() };
            Segment { curve: Curve::Circle { frame, radius: 1.0 }, start: 0.0, end: TAU }
        };
        let own = TAU / 2.0 * TAU * 5.0;
        let edges = vec![Edge { curve: end(5.0), start: 0, end: 0 }, Edge { curve: end(-5.0), start: 1, end: 1 }];
        let corners = edges.iter().map(|edge| edge.curve.start_point()).collect();
        // For y > 0: up the tube at its end, and down where it begins
        let mut pieces = face(edges, corners, &[(1, true)], own);
        pieces.faces[0].surface = half(1.0);
        pieces.faces[0].loops.push(Loop::Edges(vec![Side { edge: 0, forward: false }]));
        assert!(seams::add(&mut pieces).is_empty());
        assert!((found(&pieces, 0).unwrap().area - own).abs() < 1e-9 && misread(&pieces, &[]).is_none());
        for border in &mut pieces.faces[0].loops {
            let Loop::Edges(sides) = border else { continue };
            sides.reverse();
            sides.iter_mut().for_each(|side| side.forward = !side.forward);
        }
        // The other half has the same area
        let wrong = misread(&pieces, &[]).unwrap();
        assert!(wrong.faces == [0] && (wrong.area[1] - own).abs() < 1e-9);
    }
}
