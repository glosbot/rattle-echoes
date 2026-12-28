// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fewer points for a curve that is made of many short pieces.
//!
//! Where two surfaces meet in no curve with a name, `body::topology` gives an edge that goes through every place it has
//! found, with a piece of degree 3 between each two. Here as many of these pieces as possible become one of degree 5. It
//! begins and ends in the same places and directions and runs past all others within `NEAR`.

use geom::Spline;
use num::Vec3;

/// So far may a curve be beside a place through which it went, in millimetres.
const NEAR: f64 = 1e-7;
/// And beside the middle between two of them, where the curve before was not more exact itself.
const BETWEEN: f64 = 1e-6;
/// So many times farther may it be earlier or later on its way.
const ALONG: f64 = 1e3;
/// Curves with fewer pieces stay as they are.
const FEW: usize = 6;
/// What is shorter has no direction, in millimetres: it is rounding.
const NOTHING: f64 = 1e-12;
/// A piece never turns more than this, in radians.
const TURN: f64 = 1.0;

/// A place on a curve, its direction, and how far along the curve it is.
#[derive(Clone, Copy)]
struct Node {
    place: Vec3,
    way: Vec3,
    at: f64,
    /// The middle of the piece that begins here.
    middle: Vec3,
}

/// The same curve with fewer points. `None` when there are none, or it is not made of pieces of degree 3 that go on into
/// each other without a kink.
pub fn thinner(spline: &Spline) -> Option<Spline> {
    let nodes = nodes(spline)?;
    let last = nodes.len() - 1;
    let (mut points, mut knots) = (vec![nodes[0].place], vec![0.0; 6]);
    let (mut from, mut at) = (0, 0.0);
    while from < last {
        // Twice as far each time, then back by halves
        let fits = |to: usize| joined(&nodes[from..=to]);
        let (mut to, mut inner, mut step) = (from + 1, fits(from + 1)?, 1);
        while to < last {
            let next = (to + step).min(last);
            let Some(found) = fits(next) else { break };
            (to, inner, step) = (next, found, 2 * step);
        }
        while step > 0 {
            if to + step <= last
                && let Some(found) = fits(to + step)
            {
                (to, inner) = (to + step, found);
            }
            step /= 2;
        }
        points.extend(&inner[1..5]);
        // Both pieces have the same direction and speed there, so the place itself is no point of its own
        at += length(&nodes[from..=to]);
        knots.extend([at; 4]);
        from = to;
        if points.len() >= spline.points.len() {
            return None;
        }
    }
    points.push(nodes[last].place);
    knots.extend([at; 2]);
    let thin = Spline { degree: 5, knots, points, weights: Vec::new() };
    thin.check().is_ok().then_some(thin)
}

/// The places between the pieces of a curve.
fn nodes(spline: &Spline) -> Option<Vec<Node>> {
    let (points, count) = (&spline.points, spline.points.len() / 3);
    let is_made_of_pieces = spline.degree == 3
        && spline.weights.is_empty()
        && points.len() == 3 * count + 1
        && spline.knots[4..spline.knots.len() - 4].chunks(3).all(|three| three.len() == 3 && three[0] == three[2]);
    if !is_made_of_pieces || count < FEW {
        return None;
    }
    let way = |i: usize| {
        let step = |i: usize| points.get(i + 1).map_or(Vec3::ZERO, |next| *next - points[i]);
        let (before, behind) = (if i > 0 { step(3 * i - 1) } else { Vec3::ZERO }, step(3 * i));
        // The shorter one of the two says less about the direction
        let (short, long) = if before.length() < behind.length() { (before, behind) } else { (behind, before) };
        let way = long.unit()?;
        let beside = short.cross(way).length();
        let goes_on = short.dot(way) >= 0.0 && beside < NOTHING.max(1e-9 * short.length());
        (goes_on || short.length() < NOTHING).then_some(way)
    };
    let mut nodes: Vec<Node> = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let (place, way) = (points[3 * i], way(i)?);
        let at = match nodes.last() {
            // The arc between two places with these directions is a little longer than its chord
            Some(last) => {
                let half = last.way.cross(way).length().atan2(last.way.dot(way)) / 2.0;
                last.at + (place - last.place).length() * if half > 1e-6 { half / half.sin() } else { 1.0 }
            }
            None => 0.0,
        };
        let four = points.get(3 * i..3 * i + 4);
        let middle = four.map_or(place, |four| (four[0] + (four[1] + four[2]) * 3.0 + four[3]) * 0.125);
        nodes.push(Node { place, way, at, middle });
    }
    Some(nodes)
}

/// How far one piece reaches in its parameter. A curve goes through all its places as fast as one unit of it for one
/// millimetre.
fn length(nodes: &[Node]) -> f64 {
    let (a, b) = (nodes[0], nodes[nodes.len() - 1]);
    if nodes.len() == 2 { (b.place - a.place).length() } else { b.at - a.at }
}

/// The six points of the one piece that goes past all these places. `None` when it does not.
fn joined(nodes: &[Node]) -> Option<[Vec3; 6]> {
    let (a, b, long) = (nodes[0], nodes[nodes.len() - 1], length(nodes));
    if long <= 0.0 || (nodes.len() > 2 && a.way.dot(b.way) < TURN.cos()) {
        return None;
    }
    let ends = [a.place, a.place + a.way * (long / 5.0), b.place - b.way * (long / 5.0), b.place];
    if nodes.len() == 2 {
        // The piece of degree 3 as it was, written as one of degree 5. That is only so if it was as fast everywhere
        if ((a.place + b.place) * 0.5 + (a.way - b.way) * (long / 8.0) - a.middle).length() > BETWEEN {
            return None;
        }
        let (p, q) = (a.place + a.way * (long / 3.0), b.place - b.way * (long / 3.0));
        let inner = [(a.place + p * 6.0 + q * 3.0) * 0.1, (p * 3.0 + q * 6.0 + b.place) * 0.1];
        return Some([ends[0], ends[1], inner[0], inner[1], ends[2], ends[3]]);
    }
    let shares = |at: f64| {
        let (t, s) = ((at - a.at) / long, (b.at - at) / long);
        [
            s.powi(5),
            5.0 * s.powi(4) * t,
            10.0 * s.powi(3) * t * t,
            10.0 * s * s * t.powi(3),
            5.0 * s * t.powi(4),
            t.powi(5),
        ]
    };
    let outer = |w: &[f64; 6]| ends[0] * w[0] + ends[1] * w[1] + ends[2] * w[4] + ends[3] * w[5];
    let inside = &nodes[1..nodes.len() - 1];
    let places = || {
        let middles = nodes.windows(2).map(|two| (two[0].middle, (two[0].at + two[1].at) / 2.0, BETWEEN));
        inside.iter().map(|node| (node.place, node.at, NEAR)).chain(middles)
    };
    let (mut aa, mut ab, mut bb, mut pa, mut pb) = (0.0, 0.0, 0.0, Vec3::ZERO, Vec3::ZERO);
    for (place, at, limit) in places() {
        // The middles are less exact, so they count for less
        let (w, weight) = (shares(at), (NEAR / limit).powi(2));
        let rest = (place - outer(&w)) * weight;
        (aa, ab, bb) = (aa + weight * w[2] * w[2], ab + weight * w[2] * w[3], bb + weight * w[3] * w[3]);
        (pa, pb) = (pa + rest * w[2], pb + rest * w[3]);
    }
    let whole = aa * bb - ab * ab;
    if whole <= 1e-12 * aa * bb {
        return None;
    }
    let inner = [(pa * bb - pb * ab) * (1.0 / whole), (pb * aa - pa * ab) * (1.0 / whole)];
    let all = [ends[0], ends[1], inner[0], inner[1], ends[2], ends[3]];
    let is_near = |(place, at, limit): (Vec3, f64, f64)| {
        let off = all.iter().zip(shares(at)).fold(Vec3::ZERO, |sum, (&p, w)| sum + p * w) - place;
        // Along the curve it may be earlier or later there
        let (t, s) = ((at - a.at) / long, (b.at - at) / long);
        let speeds = [s.powi(4), 4.0 * s.powi(3) * t, 6.0 * s * s * t * t, 4.0 * s * t.powi(3), t.powi(4)];
        let way = all.windows(2).zip(speeds).fold(Vec3::ZERO, |sum, (two, speed)| sum + (two[1] - two[0]) * speed);
        way.unit().is_some_and(|way| off.cross(way).length() <= limit) && off.length() <= ALONG * limit
    };
    places().all(is_near).then_some(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// As `body::topology` makes it from places and directions on a curve.
    fn pieces(place: &dyn Fn(f64) -> [Vec3; 2], last: f64, count: u32) -> Spline {
        let nodes: Vec<[Vec3; 2]> = (0..=count).map(|i| place(last * f64::from(i) / f64::from(count))).collect();
        let (mut points, mut knots, mut t) = (vec![nodes[0][0]], vec![0.0; 4], 0.0);
        for two in nodes.windows(2) {
            let [[a, from], [b, to]] = [two[0], two[1]];
            let step = (b - a).length();
            points.extend([a + from.unit().unwrap() * (step / 3.0), b - to.unit().unwrap() * (step / 3.0), b]);
            t += step;
            knots.extend([t; 3]);
        }
        knots.push(t);
        Spline { degree: 3, knots, points, weights: Vec::new() }
    }

    /// The curve on which a rod of radius 3 meets one of radius 10, all around.
    fn around_a_rod(at: f64) -> [Vec3; 2] {
        let (sin, cos) = at.sin_cos();
        let (x, y) = (3.0 * cos, 3.0 * sin);
        let z = (100.0 - x * x).sqrt();
        [Vec3::new(x, y, z), Vec3::new(-y, x, x * y / z)]
    }

    fn helix(at: f64) -> [Vec3; 2] {
        let (sin, cos) = at.sin_cos();
        [Vec3::new(10.0 * cos, 10.0 * sin, 0.3 * at), Vec3::new(-10.0 * sin, 10.0 * cos, 0.3)]
    }

    #[test]
    fn a_long_edge_gets_a_few_pieces_and_stays_where_it_is() {
        // How far a place is from both rods, and from the helix
        let rods = |p: Vec3| (p.x.hypot(p.y) - 3.0).abs().max((p.x.hypot(p.z) - 10.0).abs());
        let screw = |p: Vec3| {
            let turn = p.z / 0.3;
            let across = (p.y.atan2(p.x) - turn).rem_euclid(TAU);
            (p.x.hypot(p.y) - 10.0).abs().max(10.0 * across.min(TAU - across) * 0.03)
        };
        let kinds: [(&dyn Fn(f64) -> [Vec3; 2], f64, &dyn Fn(Vec3) -> f64, usize); 2] =
            [(&around_a_rod, 1.0, &rods, 90), (&helix, 3.0, &screw, 300)];
        for (place, turns, off, most) in kinds {
            let many = pieces(place, TAU * turns, 400 * turns as u32);
            let few = thinner(&many).unwrap();
            assert!(few.points.len() <= most, "{} points", few.points.len());
            let (low, high) = few.domain();
            for (i, j) in [(0, 0), (few.points.len() - 1, many.points.len() - 1)] {
                assert_eq!(few.points[i], many.points[j]);
            }
            for i in 0..=5000 {
                let t = low + (high - low) * f64::from(i) / 5000.0;
                assert!(off(few.point(t)) < 2e-7, "{i}: {:e}", off(few.point(t)));
                // About 1 mm for each step of the parameter
                assert!((few.derivatives(t)[1].length() - 1.0).abs() < 0.02);
            }
        }
    }

    #[test]
    fn a_piece_too_short_to_have_a_direction_is_no_kink() {
        let mut many = pieces(&around_a_rod, TAU, 400);
        let few = thinner(&many).unwrap();
        // The first 1e-9 mm of the tenth piece alone, with a direction that is only rounding
        let (a, b) = (many.points[30], many.points[31]);
        let near = a + (b - a).unit().unwrap() * 1e-9;
        many.points.splice(30..31, [a, a + Vec3::X * 1e-13, near - Vec3::Y * 1e-13, near]);
        let knots = [many.knots[31] + 1e-9; 3];
        many.knots.splice(34..34, knots);
        let again = thinner(&many).unwrap();
        assert_eq!(again.points.len(), few.points.len());
        assert!((again.point(9.0) - few.point(9.0)).length() < 1e-7);
    }

    #[test]
    fn a_curve_that_is_short_already_or_has_a_kink_or_is_not_as_fast_everywhere_stays() {
        assert_eq!(thinner(&pieces(&around_a_rod, 1.0, 5)), None);
        // Up and down with a corner in the middle
        let roof = |at: f64| {
            let rise = if at < 1.0 { 1.0 } else { -1.0 };
            [Vec3::new(at, 1.0 - (at - 1.0).abs(), 0.0), Vec3::new(1.0, rise, 0.0)]
        };
        let mut kinked = pieces(&roof, 2.0, 20);
        // The way into the corner still goes up
        kinked.points[29] = kinked.points[30] - (kinked.points[30] - kinked.points[27]) / 3.0;
        assert_eq!(thinner(&kinked), None);
        // Pieces that somebody has drawn, each with a long handle at one end
        let mut drawn = pieces(&around_a_rod, TAU, 20);
        for i in 0..20 {
            drawn.points[3 * i + 1] = drawn.points[3 * i] + (drawn.points[3 * i + 1] - drawn.points[3 * i]) * 1.5;
        }
        assert_eq!(thinner(&drawn), None);
    }
}
