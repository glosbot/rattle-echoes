// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines that run back over themselves: the edge between two pipes, seen across the plane of both axes, covers one and
//! the same curve from both sides.

use super::round::stops;
use crate::plane::TOUCH;
use geom::{Curve, Segment, Spline};
use num::Vec3;

/// A spline that turns back more often than this is left as it is.
const TURNS: usize = 8;
/// So many halvings find the place where a curve turns back to the last digit.
const HALVINGS: usize = 60;
/// The piece that stays is laid anew within this distance, in millimetres.
const NEAR: f64 = 1e-6;

/// The longest piece between two places where a spline turns back, when everything else of the spline lies on it. `None` for
/// a spline that does not turn back, and for one that goes another way then.
///
/// Where a curve turns back it stands still, and what is swept or raised along a curve needs a direction at its ends. So the
/// piece is a new spline that runs evenly, at most `NEAR` beside the old one.
pub(super) fn unfolded(piece: &Segment) -> Option<Segment> {
    let Curve::Spline(spline) = &piece.curve else { return None };
    let places = stops(piece, &spline.knots, spline.degree);
    let way = |t: f64| spline.derivatives(t)[1];
    let fastest = places.iter().map(|&t| way(t).length()).fold(0.0, f64::max);
    let mut ends = vec![piece.start];
    let mut before: Option<(f64, Vec3)> = None;
    for &t in &places {
        let now = way(t);
        // Where it turns it stands still, and has no direction
        if now.length() <= 1e-9 * fastest {
            continue;
        }
        if let Some((from, old)) = before
            && old.dot(now) < 0.0
        {
            let (mut low, mut high) = (from, t);
            for _ in 0..HALVINGS {
                let middle = (low + high) / 2.0;
                if way(middle).dot(old) > 0.0 { low = middle } else { high = middle }
            }
            ends.push((low + high) / 2.0);
        }
        before = Some((t, now));
    }
    if ends.len() < 2 || ends.len() > TURNS + 1 {
        return None;
    }
    ends.push(piece.end);
    let parts: Vec<Segment> =
        ends.windows(2).map(|two| Segment { curve: piece.curve.clone(), start: two[0], end: two[1] }).collect();
    let lengths: Vec<f64> = parts.iter().map(Segment::length).collect();
    let longest = (0..parts.len()).max_by(|&a, &b| lengths[a].total_cmp(&lengths[b]))?;
    let kept = &parts[longest];
    let is_on = |p: Vec3| (spline.point(kept.nearest(p)) - p).length() <= TOUCH;
    let others = parts.iter().enumerate().filter(|(i, part)| *i != longest && part.start != part.end);
    let mut asked = others.flat_map(|(_, part)| stops(part, &spline.knots, spline.degree));
    asked.all(|t| is_on(spline.point(t))).then(|| even(kept, spline).unwrap_or_else(|| kept.clone()))
}

/// The same curve with its length as parameter.
fn even(piece: &Segment, spline: &Spline) -> Option<Segment> {
    let places = stops(piece, &spline.knots, spline.degree);
    let way = |from: f64, to: f64| spline.length(from.min(to), from.max(to));
    let mut passed = vec![0.0];
    for two in places.windows(2) {
        passed.push(passed[passed.len() - 1] + way(two[0], two[1]));
    }
    let whole = *passed.last()?;
    let place = |length: f64| {
        let at = passed.partition_point(|&before| before < length).clamp(1, places.len() - 1);
        let (from, rest) = (places[at - 1], length - passed[at - 1]);
        let (mut low, mut high) = (from, places[at]);
        for _ in 0..HALVINGS {
            let middle = (low + high) / 2.0;
            if way(from, middle) < rest { low = middle } else { high = middle }
        }
        Ok(spline.point((low + high) / 2.0))
    };
    let curve = Spline::along(whole, &[], NEAR, &place).ok()?;
    let (start, end) = curve.domain();
    Some(Segment { curve: Curve::Spline(curve.into()), start, end })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// y = x² / 10 over x = 10 sin(a u) and the like: a polynomial that goes to and fro along a parabola.
    fn along_a_parabola(ways: [f64; 4]) -> Segment {
        // x is a curve of degree 3 through these control values, and y its square: degree 6, with 7 control points
        let binomial = |n: usize, k: usize| (0..k).fold(1.0, |all, i| all * (n - i) as f64 / (i + 1) as f64);
        let x = |k: usize| {
            // Raised from degree 3 to 6
            (0..=3)
                .filter(|&i| i <= k && k - i <= 3)
                .map(|i| binomial(3, i) * binomial(3, k - i) / binomial(6, k) * ways[i])
                .sum::<f64>()
        };
        let square = |k: usize| {
            (0..=3)
                .filter(|&i| i <= k && k - i <= 3)
                .map(|i| binomial(3, i) * binomial(3, k - i) / binomial(6, k) * ways[i] * ways[k - i])
                .sum::<f64>()
        };
        let points = (0..=6).map(|k| Vec3::new(x(k), square(k) / 10.0, 0.0)).collect();
        let knots = [[0.0; 7], [1.0; 7]].concat();
        let spline = Spline { degree: 6, knots, points, weights: Vec::new() };
        Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
    }

    #[test]
    fn what_turns_back_comes_once() {
        // To 7.5 and back to 0: x = 30 u (1 - u)
        let there = unfolded(&along_a_parabola([0.0, 10.0, 10.0, 0.0])).expect("it turns back");
        let ends = [there.start_point().x, there.end_point().x];
        assert!((ends[0].max(ends[1]) - 7.5).abs() < 1e-9 && ends[0].min(ends[1]).abs() < 1e-9, "{ends:?}");
        // Out, back over the start and to the other side, and out again: the middle covers all of it
        let middle = unfolded(&along_a_parabola([0.0, 20.0, -20.0, 0.0])).expect("it turns back twice");
        assert!(middle.start_point().x > 5.0 && middle.end_point().x < -5.0, "{middle:?}");
        for piece in [there, middle] {
            let Curve::Spline(spline) = &piece.curve else { panic!("no spline") };
            for i in 0..=100 {
                let t = piece.start + (piece.end - piece.start) * f64::from(i) / 100.0;
                let [p, way, _] = piece.curve.derivatives(t);
                assert!((p.y - p.x * p.x / 10.0).abs() < 2e-6, "{p:?}");
                assert!((way.length() - 1.0).abs() < 1e-3, "{t}: {way:?}");
            }
            assert!(spline.points.len() < 400, "{}", spline.points.len());
        }
    }

    #[test]
    fn others_stay_whole() {
        assert_eq!(unfolded(&along_a_parabola([0.0, 3.0, 6.0, 9.0])), None);
        // A cusp whose two branches part: x = u², y = u³ for u from -1 to 1
        let points = vec![
            Vec3::new(1.0, -1.0, 0.0),
            Vec3::new(-1.0 / 3.0, 1.0, 0.0),
            Vec3::new(-1.0 / 3.0, -1.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
        ];
        let knots = [[0.0; 4], [1.0; 4]].concat();
        let cusp = Spline { degree: 3, knots, points, weights: Vec::new() };
        assert_eq!(unfolded(&Segment { curve: Curve::Spline(Arc::new(cusp)), start: 0.0, end: 1.0 }), None);
    }
}
