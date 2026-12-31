// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of one line, circle or ellipse that follow each other are one curve.
//!
//! Where two faces nearly touch, small triangles lie beside their crossing, and the curve is found once for each group of
//! them. The parts would become edges of a thousandth of a millimetre and less. Between them can be a gap: a side of the
//! net that lies along a curve that is known already asks for no other one, also where it is just beyond its end.

use super::rims::ALONG;
use geom::{Curve, Segment};

/// Pieces are of one curve when they are this close to it, in millimetres.
const SAME: f64 = 1e-7;

/// The curve through both pieces, if they are parts of one curve that follow each other.
fn both(one: &Segment, other: &Segment) -> Option<Segment> {
    if matches!(one.curve, Curve::Spline(_)) || matches!(other.curve, Curve::Spline(_)) {
        return None;
    }
    let turn = one.curve.period();
    if turn.is_some_and(|turn| [one, other].iter().any(|part| (part.end - part.start).abs() >= turn - 1e-9)) {
        return None;
    }
    let middle = other.curve.point((other.start + other.end) / 2.0);
    let on = |p| (one.curve.point(one.curve.nearest(p)) - p).length() <= SAME;
    if ![other.start_point(), middle, other.end_point()].into_iter().all(on) {
        return None;
    }
    let near = |a: num::Vec3, b: num::Vec3| (a - b).length() <= ALONG;
    for at_end in [true, false] {
        let own = if at_end { one.end_point() } else { one.start_point() };
        for far in [(other.start_point(), other.end_point()), (other.end_point(), other.start_point())]
            .into_iter()
            .filter(|ends| near(ends.0, own))
            .map(|ends| ends.1)
        {
            let (from, back) = if at_end { (one.end, one.start) } else { (one.start, one.end) };
            // The way on from this end, not back over the piece itself
            let rising = from > back;
            let on_from = |p| {
                let t = one.curve.nearest(p);
                let Some(turn) = turn else { return t };
                let gone = if rising { (t - from).rem_euclid(turn) } else { (from - t).rem_euclid(turn) };
                if rising { from + gone } else { from - gone }
            };
            let (to, half) = (on_from(far), on_from(middle));
            let goes_on = (half - from) * (to - half) > 0.0 && (half > from) == rising;
            if !goes_on || turn.is_some_and(|turn| (to - back).abs() > turn + 1e-9) {
                continue;
            }
            let (start, end) = if at_end { (back, to) } else { (to, back) };
            return Some(Segment { curve: one.curve.clone(), start, end });
        }
    }
    None
}

/// The same curves with as few pieces as possible.
pub(super) fn joined(mut curves: Vec<Segment>) -> Vec<Segment> {
    // Each step leaves one piece less
    'again: loop {
        for i in 0..curves.len() {
            for j in i + 1..curves.len() {
                if let Some(whole) = both(&curves[i], &curves[j]) {
                    curves[i] = whole;
                    curves.remove(j);
                    continue 'again;
                }
            }
        }
        return curves;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::Frame;
    use num::Vec3;

    fn arc(start: f64, end: f64) -> Segment {
        Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 5.0 }, start, end }
    }

    #[test]
    fn arcs_that_follow_each_other_are_one() {
        // In any order and direction, and over the place where the angle begins
        let all = joined(vec![arc(1.0, 2.0), arc(-0.5, 0.0), arc(1.0, 0.0), arc(2.0001, 2.1)]);
        assert_eq!(all.len(), 1, "{all:?}");
        assert!((all[0].length() - 13.0).abs() < 1e-9, "{all:?}");
        assert_eq!(joined(vec![arc(0.0, 1.0), arc(1.5, 2.0)]).len(), 2);
        // Two halves are a whole circle
        let ring = joined(vec![arc(0.0, 3.0), arc(3.0, std::f64::consts::TAU)]);
        assert_eq!(ring.len(), 1, "{ring:?}");
        assert!((ring[0].length() - 10.0 * std::f64::consts::PI).abs() < 1e-9, "{ring:?}");
    }

    #[test]
    fn lines_that_only_touch_stay_two() {
        let line =
            |to: Vec3| Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: to }, start: 0.0, end: 3.0 };
        assert_eq!(joined(vec![line(Vec3::X), line(Vec3::Y)]).len(), 2);
        assert_eq!(joined(vec![line(Vec3::X), line(-Vec3::X)]).len(), 1);
    }
}
