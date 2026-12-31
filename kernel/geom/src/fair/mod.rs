// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smoothest curve between two ends in a plane: a thin batten, or the curve whose bend changes least.

mod dense;
mod search;

use crate::{CurveEnd, Spline};
use num::{Error, Result, Vec3};
use search::{Ends, Turning, find};

/// What the smoothest curve keeps as low as it can. Both integrals run along the curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fair {
    /// The integral of the curvature squared, in 1/mm: the shape of a thin springy batten that is held at its ends
    /// (L. Euler, 1744, "elastica").
    LeastBend,
    /// The integral of the square of how fast the curvature changes, in 1/mm³: a circle wherever the ends
    /// allow it (H. P. Moreton and C. H. Séquin, 1992, "minimum variation curve").
    LeastChange,
}

/// Two ends nearer to each other than this, in millimetres, have no direction between them.
const TOUCH: f64 = 1e-9;
/// Directions and bends may leave the common plane by so much, in radians: numbers written with seven digits do.
const FLAT: f64 = 1e-6;
/// The spline lies within this part of the distance of its ends from the curve that was found.
const NEAR: f64 = 1e-10;
/// The most pieces of the spline.
const MOST: usize = 2048;

/// The curve with the least bend or the least change of its bend between two points, and the integral that it keeps
/// low, see [`Fair`]. `ends` are the directions in which it runs at its first and its last point; for the least change
/// also its bends there. Everything has to lie in one plane.
///
/// `length` is how long the curve has to be; with None the length is free, and is what makes the integral least.
///
/// The curve is of degree 5 with its length as the parameter, from 0. It lies within a part of 1e-10 of the distance of
/// its ends from the exact one, and its ends are exactly the given ones.
///
/// Many curves can be the smoothest of their neighbourhood, with more or fewer turns. This one is found from the calmest
/// guess: no direction is taken to turn more than half a turn away from the straight way between the ends, and a longer
/// curve bulges out on the side to which the shortest one bends already.
///
/// At an end without a direction the curve chooses it. For the least bend both may be free, then it is a straight line; for the
/// least change one has to be given, since otherwise every circle through both points would do.
///
/// Refused:
/// - ends in one place, numbers that are none, a length that is not above the distance of the ends;
/// - directions and bends that lie in no common plane, or that name no plane when the curve has to leave the line;
/// - a bend at an end for the least bend, because the integral can come as near as one wants to the one without it, and
///   a bend without a direction;
/// - ends for which the integral gets lower the longer the curve is, so that there is no smoothest one: this happens where
///   both directions turn far away from the straight way. A given length helps.
pub fn fairest(points: [Vec3; 2], ends: [CurveEnd; 2], kind: Fair, length: Option<f64>) -> Result<(Spline, f64)> {
    let way = points[1] - points[0];
    let far = way.length();
    if !(far > TOUCH && far.is_finite()) {
        return Err(Error::refused("the two ends of a smoothest curve lie in one place"));
    }
    if length.is_some_and(|length| !(length.is_finite() && length >= far * (1.0 - 1e-12))) {
        return Err(Error::refused("the smoothest curve cannot be shorter than the straight way between its ends"));
    }
    let ends = [ends[0].checked()?, ends[1].checked()?];
    for end in ends {
        if end.bend.is_some() && kind == Fair::LeastBend {
            return Err(Error::refused("a curve with the least bend takes no given bend at its ends"));
        }
        if end.bend.is_some() && end.direction.is_none() {
            return Err(Error::refused("a bend at an end of a smoothest curve needs a direction there"));
        }
    }
    let along = way / far;
    let is_longer = length.is_some_and(|length| length > far * (1.0 + 1e-12));
    let directions = [ends[0].direction, ends[1].direction];
    if kind == Fair::LeastChange && directions == [None, None] {
        return Err(Error::refused("every circle through both points bends evenly: a direction is needed at one end"));
    }
    let Some(across) = across(along, ends)? else {
        // Everything lies in one line
        let is_ahead = directions.iter().flatten().all(|way| way.dot(along) > 0.0);
        if !is_ahead || is_longer {
            return Err(Error::refused("nothing says in which plane the smoothest curve leaves the straight line"));
        }
        let knots = vec![0.0, 0.0, far, far];
        return Ok((Spline { degree: 1, knots, points: points.to_vec(), weights: Vec::new() }, 0.0));
    };
    if !is_longer && length.is_some() {
        return Err(Error::refused("a curve that leaves the straight way is longer than the distance of its ends"));
    }

    let mut angles = directions.map(|way| way.map(|way| way.dot(across).atan2(way.dot(along))));
    // Straight back is half a turn to either side: to the one from which the other end is reached without crossing over
    for i in 0..2 {
        if let (Some(own), Some(other)) = (angles[i], angles[1 - i])
            && std::f64::consts::PI - own.abs() < 1e-9
        {
            angles[i] = Some(if other > 0.0 { -own.abs() } else { own.abs() });
        }
    }
    let bends = [0, 1].map(|i| {
        let (way, bend) = (ends[i].direction?, ends[i].bend?);
        Some(bend.dot(across * way.dot(along) - along * way.dot(across)) * far)
    });
    let wanted = Ends { angles, bends, length: length.map(|length| length / far) };
    let found = find(&wanted, kind)?;
    let curve = drawn(&found, points, [along, across], directions, bends)?;
    let size = if kind == Fair::LeastBend { far } else { far.powi(3) };
    Ok((curve, found.integral / size))
}

/// The direction in the plane of all ends that stands square to the way between them, to the left when the plane is seen
/// from the side where the first end turns left. None when everything lies in one line.
fn across(along: Vec3, ends: [CurveEnd; 2]) -> Result<Option<Vec3>> {
    let mut all: Vec<Vec3> = ends.iter().filter_map(|end| end.direction).collect();
    all.extend(ends.iter().filter_map(|end| end.bend?.unit()));
    let beside = |way: Vec3| way - along * way.dot(along);
    let mut best = Vec3::ZERO;
    for way in &all {
        let side = beside(*way);
        // The first one decides, unless it lies nearly in the line
        if side.length() > 1e-3 && best.length() <= 1e-3 || side.length() > 1e3 * best.length() {
            best = side;
        }
    }
    let Some(side) = best.unit().filter(|_| best.length() > 1e-12) else { return Ok(None) };
    let normal = along.cross(side);
    if all.iter().any(|way| way.dot(normal).abs() > FLAT) {
        return Err(Error::refused("the ends of a smoothest curve do not lie in one plane"));
    }
    Ok(Some(side))
}

/// The spline of what was found: pieces of degree 5 that have its places, directions and bends at both their ends.
fn drawn(
    found: &Turning,
    points: [Vec3; 2],
    axes: [Vec3; 2],
    directions: [Option<Vec3>; 2],
    bends: [Option<f64>; 2],
) -> Result<Spline> {
    let far = (points[1] - points[0]).length();
    let long = found.length * far;
    let mut count = 8;
    loop {
        // The place, direction and bend at even steps, and the places at three shares of each step
        let marks = found.places(count, &[0.25, 0.5, 0.75]);
        let step = long / count as f64;
        let mut net = Vec::with_capacity(3 * count + 3);
        let mut most = 0.0f64;
        // All places count from the first point, so that a curve far from the origin loses nothing
        let lay = |[x, y]: [f64; 2]| (axes[0] * x + axes[1] * y) * far;
        let own = [Vec3::ZERO, points[1] - points[0]];
        let ends: Vec<[Vec3; 3]> = (0..=count)
            .map(|i| {
                let (place, angle, bend) = (marks[i].place, marks[i].angle, marks[i].bend);
                let end = if i == 0 {
                    Some(0)
                } else if i == count {
                    Some(1)
                } else {
                    None
                };
                let point = end.map_or_else(|| lay(place), |end| own[end]);
                let way = axes[0] * angle.cos() + axes[1] * angle.sin();
                let side = axes[1] * angle.cos() - axes[0] * angle.sin();
                let way = end.and_then(|end| directions[end]).unwrap_or(way);
                let bend = end.and_then(|end| bends[end]).unwrap_or(bend);
                [point, way, side * (bend / far)]
            })
            .collect();
        for i in 0..count {
            let ([a, way, turn], [b, on, bow]) = (ends[i], ends[i + 1]);
            let (one, two) = (a + way * (step / 5.0), b - on * (step / 5.0));
            let piece = [
                a,
                one,
                a + way * (step * 0.4) + turn * (step * step / 20.0),
                b - on * (step * 0.4) + bow * (step * step / 20.0),
                two,
                b,
            ];
            for (place, t) in marks[i].inner.iter().zip([0.25, 0.5, 0.75]) {
                most = most.max((bezier(piece, t) - lay(*place)).length());
            }
            // The end of a piece is the beginning of the next one, and the three points around it need no knot of their own
            net.extend(if i == 0 { &piece[..] } else { &piece[1..] });
        }
        if most <= NEAR * far {
            let mut curve = joined(&net, step, count);
            curve.points.iter_mut().for_each(|point| *point = points[0] + *point);
            let last = curve.points.len() - 1;
            curve.points[last] = points[1];
            return Ok(curve);
        }
        count *= 2;
        if count > MOST {
            return Err(Error::limit("a smoothest curve with more than 2048 pieces"));
        }
    }
}

/// The point of a polynomial of degree 5 from its six points.
fn bezier(mut net: [Vec3; 6], t: f64) -> Vec3 {
    for level in 1..6 {
        for i in 0..6 - level {
            net[i] = net[i] * (1.0 - t) + net[i + 1] * t;
        }
    }
    net[0]
}

/// One spline of pieces of degree 5 that pass into each other with their second derivative, all of the same length: each
/// joint keeps its knot three times. The points left out follow from the others.
fn joined(net: &[Vec3], step: f64, count: usize) -> Spline {
    let mut knots = vec![0.0; 6];
    let mut points = vec![net[0], net[1], net[2]];
    for i in 1..count {
        let joint = 5 * i;
        // Going back from the joint, and on from it, the outer points of the steps with three knots at each joint
        points.extend([net[joint - 2], net[joint - 1] * 2.0 - net[joint - 2], net[joint + 2]]);
        knots.extend([step * i as f64; 3]);
    }
    points.extend(&net[net.len() - 3..]);
    knots.extend([step * count as f64; 6]);
    Spline { degree: 5, knots, points, weights: Vec::new() }
}
