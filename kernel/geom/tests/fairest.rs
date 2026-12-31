// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smoothest curve between two ends, against formulas.

use geom::{Curve, CurveEnd, Fair, Segment, Spline, fairest};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

const KINDS: [Fair; 2] = [Fair::LeastBend, Fair::LeastChange];

fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

/// An end that runs under an angle.
fn towards(angle: f64) -> CurveEnd {
    CurveEnd { direction: Some(at(angle.cos(), angle.sin())), bend: None }
}

fn whole(spline: &Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline.clone())), start, end }
}

/// The integral that the curve keeps low, from its curvature at many places (Simpson's rule in each step of its knots).
fn summed(spline: &Spline, kind: Fair) -> f64 {
    let curve = Curve::Spline(Arc::new(spline.clone()));
    let mut knots = spline.knots.clone();
    knots.dedup();
    let value = |t: f64| {
        let d = curve.all_derivatives(t, 3);
        // The parameter is the length, so the curvature is the length of the second derivative
        let turn = d[2] - d[1] * d[2].dot(d[1]);
        match kind {
            Fair::LeastBend => turn.dot(turn),
            Fair::LeastChange => (d[3] + d[1] * turn.dot(turn)).length().powi(2),
        }
    };
    let mut sum = 0.0;
    for pair in knots.windows(2) {
        let step = (pair[1] - pair[0]) / 16.0;
        for i in 0..16 {
            let from = pair[0] + step * f64::from(i);
            // The last place lies a little inside, because the third derivative jumps at a knot
            sum += step / 6.0 * (value(from) + 4.0 * value(from + step / 2.0) + value(from + step * (1.0 - 1e-9)));
        }
    }
    sum
}

/// Two ends that touch a circle give this circle for the least change of the bend, and nothing changes: any arc up to
/// nearly the whole circle.
#[test]
fn ends_on_a_circle_give_the_circle() {
    for (radius, half) in [(10.0, 0.2), (3.0, 1.0), (50.0, FRAC_PI_2), (7.0, 2.5), (4.0, 3.0), (0.01, 0.7), (1e5, 0.4)]
    {
        let points = [at(-radius * f64::sin(half), 0.0), at(radius * f64::sin(half), 0.0)];
        let middle = at(0.0, -radius * f64::cos(half));
        let (curve, sum) = fairest(points, [towards(half), towards(-half)], Fair::LeastChange, None).unwrap();
        let (_, last) = curve.domain();
        assert!((last - 2.0 * half * radius).abs() < 1e-9 * radius, "{radius} {half}: {last}");
        for i in 0..=200 {
            let p = curve.point(last * f64::from(i) / 200.0);
            assert!(((p - middle).length() - radius).abs() < 1e-9 * radius, "{radius} {half}: {p:?}");
        }
        assert!(sum < 1e-20 / radius.powi(3), "{radius} {half}: {sum}");
    }
}

/// With the bend of the circle too it is still the circle, and so it is with one direction alone.
#[test]
fn a_circle_with_its_bends_or_with_one_direction() {
    let half = 0.8f64;
    let points = [at(-10.0 * half.sin(), 0.0), at(10.0 * half.sin(), 0.0)];
    let middle = at(0.0, -10.0 * half.cos());
    let bent = |i: usize, angle| CurveEnd { bend: Some((middle - points[i]) / 100.0), ..towards(angle) };
    for ends in [
        [bent(0, half), bent(1, -half)],
        [bent(0, half), towards(-half)],
        [towards(half), CurveEnd::default()],
        [CurveEnd::default(), towards(-half)],
    ] {
        let (curve, _) = fairest(points, ends, Fair::LeastChange, None).unwrap();
        let (_, last) = curve.domain();
        for i in 0..=50 {
            let p = curve.point(last * f64::from(i) / 50.0);
            assert!(((p - middle).length() - 10.0).abs() < 1e-8);
        }
    }
}

#[test]
fn ends_in_one_line_give_the_line() {
    let (a, b) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 6.0, 3.0));
    let ahead = CurveEnd { direction: Some(b - a), bend: None };
    for kind in KINDS {
        for length in [None, Some(5.0)] {
            let (curve, sum) = fairest([a, b], [ahead, ahead], kind, length).unwrap();
            assert_eq!((curve.points, sum), (vec![a, b], 0.0));
        }
    }
    let none = CurveEnd::default();
    assert_eq!(fairest([a, b], [none, none], Fair::LeastBend, None).unwrap().1, 0.0);
}

/// All sizes twice as large: the curve is twice as large, the integral of the bend half, that of the change an eighth.
#[test]
fn the_double_size() {
    for (kind, part) in [(Fair::LeastBend, 2.0), (Fair::LeastChange, 8.0)] {
        for length in [None, Some(1.3)] {
            let ends = [towards(0.9), towards(0.3)];
            let make = |size: f64| {
                fairest([at(0.0, 0.0), at(10.0 * size, 0.0)], ends, kind, length.map(|l| l * 10.0 * size)).unwrap()
            };
            let ((one, sum), (two, less)) = (make(1.0), make(2.0));
            assert!((sum - part * less).abs() < 1e-12 * sum, "{kind:?}: {sum} {less}");
            for i in 0..=20 {
                let share = f64::from(i) / 20.0;
                let gap = one.point(one.domain().1 * share) * 2.0 - two.point(two.domain().1 * share);
                assert!(gap.length() < 1e-8, "{kind:?}: {gap:?}");
            }
        }
    }
}

/// Euler's rectangular elastica: a batten that leaves the line at a right angle and has no bend in its ends. One arch of
/// the height 1 has the curvature 2 y at the height y, the length 2 A and the chord 2 B, with
/// A = ∫ 1/√(1-x⁴) dx = 1.311028777146060 and B = ∫ x²/√(1-x⁴) dx = 0.599070117367796 from 0 to 1.
#[test]
fn the_rectangular_elastica() {
    let (a, b) = (1.311_028_777_146_06, 0.599_070_117_367_796);
    let size = 10.0 / (2.0 * b);
    // Free ends have no bend, and a batten of this length leaves them at right angles by itself
    let (curve, sum) = fairest(
        [at(0.0, 0.0), at(10.0, 0.0)],
        [towards(FRAC_PI_2), CurveEnd::default()],
        Fair::LeastBend,
        Some(2.0 * a * size),
    )
    .unwrap();
    let last = curve.domain().1;
    let top = curve.point(last / 2.0);
    assert!((top - at(5.0, size)).length() < 1e-8, "{top:?}");
    // ∫ κ² ds = 4 ∫ y² ds, and along an arch ∫ y² ds = 2 B
    assert!((sum - 8.0 * b / size).abs() < 1e-10, "{sum}");
    let way = curve.derivatives(last)[1];
    assert!((way - at(0.0, -1.0)).length() < 1e-8, "{way:?}");
    assert!(whole(&curve).beyond(true).unwrap().bend.unwrap().length() < 1e-8);
}

/// The parameter is the length, the ends are the given ones, and the integral is that of the curve that comes back.
#[test]
fn what_comes_back_is_what_was_asked() {
    for kind in KINDS {
        for (a, b, length) in [
            (0.5, -0.4, None),
            (1.2, 0.7, None),
            (-0.6, 0.9, Some(14.0)),
            (2.0, -2.0, Some(25.0)),
            (3.0, -1.5, Some(20.0)),
            (0.4, 0.4, Some(13.0)),
        ] {
            let (curve, sum) = fairest([at(0.0, 0.0), at(10.0, 0.0)], [towards(a), towards(b)], kind, length).unwrap();
            curve.check().unwrap();
            let (first, last) = curve.domain();
            assert!((curve.length(first, last) - last).abs() < 1e-8);
            assert!(length.is_none_or(|length| length == last));
            for (t, angle) in [(first, a), (last, b)] {
                assert!((curve.derivatives(t)[1] - at(angle.cos(), angle.sin())).length() < 1e-9);
            }
            assert!((curve.point(first)).length() < 1e-12 && (curve.point(last) - at(10.0, 0.0)).length() < 1e-12);
            let again = summed(&curve, kind);
            assert!((again - sum).abs() < 1e-5 * sum, "{kind:?} {a} {b} {length:?}: {sum} {again}");
        }
    }
}

/// No curve near it is smoother: bumps that leave the ends as they are make the integral larger, whatever their side.
#[test]
fn curves_beside_it_are_less_smooth() {
    for kind in KINDS {
        let (curve, _) = fairest([at(0.0, 0.0), at(10.0, 0.0)], [towards(0.9), towards(0.2)], kind, None).unwrap();
        // Counted without the length as a parameter, from the derivatives themselves
        let cost = |curve: &Spline| {
            let own = Curve::Spline(Arc::new(curve.clone()));
            let last = curve.domain().1;
            let mut sum = 0.0;
            for i in 0..4000 {
                let d = own.all_derivatives(last * (f64::from(i) + 0.5) / 4000.0, 3);
                let speed = d[1].length();
                let turn = d[1].x * d[2].y - d[1].y * d[2].x;
                let bend = turn / speed.powi(3);
                let change = ((d[1].x * d[3].y - d[1].y * d[3].x) / speed.powi(3)
                    - 3.0 * turn * d[1].dot(d[2]) / speed.powi(5))
                    / speed;
                sum += last / 4000.0 * speed * if kind == Fair::LeastBend { bend * bend } else { change * change };
            }
            sum
        };
        let own = cost(&curve);
        let count = curve.points.len();
        for i in 6..count - 6 {
            for way in [at(0.0, 0.01), at(0.0, -0.01), at(0.01, 0.0)] {
                let mut other = curve.clone();
                // Three neighbours together, so that the bump is smooth
                for (j, share) in [(i - 1, 0.5), (i, 1.0), (i + 1, 0.5)] {
                    other.points[j] = other.points[j] + way * share;
                }
                assert!(cost(&other) > own, "{kind:?}: point {i} by {way:?}");
            }
        }
    }
}

#[test]
fn in_space_and_far_away() {
    let home = [at(0.0, 0.0), at(10.0, 0.0)];
    let ends = [towards(0.9), towards(0.4)];
    // A tilted plane a kilometre away
    let (x, y) = (Vec3::new(0.6, 0.8, 0.0), Vec3::new(-0.48, 0.36, 0.8));
    let turned = |p: Vec3| x * p.x + y * p.y;
    let away = Vec3::new(1e6, -2e6, 3e5);
    for kind in KINDS {
        let (here, one) = fairest(home, ends, kind, None).unwrap();
        let moved = ends.map(|end| CurveEnd { direction: end.direction.map(turned), bend: None });
        let (there, two) = fairest(home.map(|p| away + turned(p)), moved, kind, None).unwrap();
        assert!((one - two).abs() < 1e-7 * one);
        for i in 0..=20 {
            let share = f64::from(i) / 20.0;
            let gap = away + turned(here.point(here.domain().1 * share)) - there.point(there.domain().1 * share);
            assert!(gap.length() < 1e-8, "{gap:?}");
        }
    }
}

#[test]
fn wrong_input_is_refused() {
    let points = [at(0.0, 0.0), at(10.0, 0.0)];
    let none = CurveEnd::default();
    let bent = CurveEnd { bend: Some(at(-0.1 * 0.5f64.sin(), 0.1 * 0.5f64.cos())), ..towards(0.5) };
    let off = CurveEnd { direction: Some(Vec3::new(1.0, 0.0, 0.3)), bend: None };
    let back = towards(PI);
    let least = Fair::LeastBend;
    let change = Fair::LeastChange;
    for (points, ends, kind, length, word) in [
        ([points[0]; 2], [towards(0.5), none], least, None, "one place"),
        ([points[0], at(f64::NAN, 0.0)], [towards(0.5), none], least, None, "one place"),
        (points, [towards(0.5), towards(0.5)], least, Some(9.0), "shorter"),
        (points, [towards(0.5), towards(0.5)], least, Some(10.0), "longer"),
        (points, [towards(0.5), towards(0.5)], least, Some(f64::INFINITY), "shorter"),
        (points, [bent, none], least, None, "takes no given bend"),
        (points, [none, none], change, None, "direction"),
        (points, [none, none], least, Some(12.0), "plane"),
        (points, [back, towards(0.0)], least, None, "plane"),
        (points, [towards(0.5), off], least, None, "one plane"),
        (points, [CurveEnd { direction: None, ..bent }, towards(0.5)], change, None, "needs a direction"),
        (points, [CurveEnd { direction: Some(Vec3::ZERO), bend: None }, none], least, None, "no length"),
        (points, [towards(2.5), towards(-2.5)], least, None, "the longer it is"),
    ] {
        let error = fairest(points, ends, kind, length).unwrap_err();
        assert!(error.fault == Fault::Refused && error.text.contains(word), "{word}: {error}");
    }
}
