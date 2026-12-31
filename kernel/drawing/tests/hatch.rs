// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Hatching: chords worked out by hand, the rule that the length of all lines times the spacing is the area, and wrong
//! input.

use drawing::{Hatching, Ink, Pattern, Pen, arc, hatch, neighbours, spacing_for};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_4, PI, TAU};
use std::sync::Arc;

fn line(a: (f64, f64), b: (f64, f64)) -> Segment {
    drawing::line(Vec2::new(a.0, a.1), Vec2::new(b.0, b.1)).expect("two places")
}

fn polygon(corners: &[(f64, f64)]) -> Vec<Segment> {
    (0..corners.len()).map(|i| line(corners[i], corners[(i + 1) % corners.len()])).collect()
}

fn square(x: f64, y: f64, w: f64, h: f64) -> Vec<Segment> {
    polygon(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)])
}

fn circle(x: f64, y: f64, r: f64) -> Vec<Segment> {
    vec![arc(Vec2::new(x, y), r, 0.0, TAU)]
}

fn how(angle: f64, spacing: f64, offset: f64) -> Hatching {
    Hatching { angle, spacing: Some(spacing), offset, kind: Pattern::General, thin: 0.0 }
}

fn total(ink: &Ink) -> f64 {
    assert!(ink.strokes.iter().all(|s| s.pen == Pen::Hatch));
    ink.strokes.iter().map(|s| s.curve.length()).sum()
}

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} instead of {b}");
}

#[test]
fn rectangle_level() {
    // 40 x 20 at y = 1, 3 ... 19: ten lines of 40
    let ink = hatch(&[square(0.0, 0.0, 40.0, 20.0)], &how(0.0, 2.0, 1.0), &[]).unwrap();
    assert_eq!(ink.strokes.len(), 10);
    close(total(&ink), 400.0, 1e-9);
    // Lines on the edges themselves: the lower one counts, the upper one not
    let ink = hatch(&[square(0.0, 0.0, 40.0, 20.0)], &how(0.0, 2.0, 0.0), &[]).unwrap();
    assert_eq!(ink.strokes.len(), 10);
    close(total(&ink), 400.0, 1e-6);
}

#[test]
fn square_at_45_degrees() {
    // The line y = x + b is b/sqrt 2 from the origin, so a spacing of 2 sqrt 2 puts them at b = -8, -4, 0, 4, 8; each
    // chord is sqrt 2 (10 - |b|) long: (2 + 6 + 10 + 6 + 2) sqrt 2
    let ink = hatch(&[square(0.0, 0.0, 10.0, 10.0)], &how(FRAC_PI_4, 2.0 * 2f64.sqrt(), 0.0), &[]).unwrap();
    assert_eq!(ink.strokes.len(), 5);
    close(total(&ink), 26.0 * 2f64.sqrt(), 1e-9);
    for stroke in &ink.strokes {
        let d = stroke.curve.end_point() - stroke.curve.start_point();
        close(d.x, d.y, 1e-9);
    }
}

#[test]
fn circle_and_ring() {
    let chord = |r: f64, d: f64| if d.abs() < r { 2.0 * (r * r - d * d).sqrt() } else { 0.0 };
    let places = (-6..6).map(|k| 1.5 + 3.0 * f64::from(k));
    let ink = hatch(&[circle(0.0, 0.0, 10.0)], &how(0.0, 3.0, 1.5), &[]).unwrap();
    close(total(&ink), places.clone().map(|d| chord(10.0, d)).sum(), 1e-9);
    for stroke in &ink.strokes {
        close(stroke.curve.start_point().length(), 10.0, 1e-9);
        close(stroke.curve.end_point().length(), 10.0, 1e-9);
    }
    // A hole, given in the same direction as the outer border
    let ring = hatch(&[circle(0.0, 0.0, 10.0), circle(0.0, 0.0, 5.0)], &how(0.7, 3.0, 1.5), &[]).unwrap();
    close(total(&ring), places.map(|d| chord(10.0, d) - chord(5.0, d)).sum(), 1e-9);
}

#[test]
fn length_times_spacing_is_the_area() {
    let ellipse =
        vec![Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: 30.0, minor: 12.0 }, start: 0.0, end: TAU }];
    // A parabola over a base of 40, 30 high at its middle: area 2/3 of the box
    let points = vec![Vec3::ZERO, Vec3::new(20.0, 60.0, 0.0), Vec3::new(40.0, 0.0, 0.0)];
    let parabola = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    let top = Segment { curve: Curve::Spline(Arc::new(parabola)), start: 0.0, end: 1.0 };
    let dome = vec![top, line((40.0, 0.0), (0.0, 0.0))];
    for (border, area) in [(ellipse, PI * 360.0), (dome, 2.0 / 3.0 * 40.0 * 30.0)] {
        for angle in [0.0, 0.3, FRAC_PI_4, 2.0] {
            let ink = hatch(std::slice::from_ref(&border), &how(angle, 0.25, 0.1), &[]).unwrap();
            close(total(&ink) * 0.25, area, area * 2e-3);
        }
    }
}

#[test]
fn a_line_that_only_touches() {
    // Lines at y = 10 and -10 touch the circle; only the middle one has a length
    let ink = hatch(&[circle(0.0, 0.0, 10.0)], &how(0.0, 10.0, 0.0), &[]).unwrap();
    close(total(&ink), 20.0, 1e-6);
}

#[test]
fn room_for_words() {
    // A box of 10 x 4 in the middle of 20 x 10, lines at y = 0.5 ... 9.5: four of them (3.5 .. 6.5) lose 10 mm
    let free = [[Vec2::new(5.0, 3.0), Vec2::new(15.0, 7.0)]];
    let ink = hatch(&[square(0.0, 0.0, 20.0, 10.0)], &how(0.0, 1.0, 0.5), &free).unwrap();
    close(total(&ink), 200.0 - 40.0, 1e-9);
    assert_eq!(ink.strokes.len(), 14);
}

#[test]
fn thin_parts_are_black() {
    // Mean width of 40 x 0.5 is 2 * 20 / 81 < 1
    let thin = Hatching { thin: 1.0, ..Hatching::default() };
    let ink = hatch(&[square(0.0, 0.0, 40.0, 0.5)], &thin, &[]).unwrap();
    assert!(ink.strokes.is_empty() && ink.fills.len() == 1);
    let black = Hatching { kind: Pattern::Black, ..Hatching::default() };
    // A hole given counter-clockwise is turned
    let ink = hatch(&[square(0.0, 0.0, 20.0, 20.0), square(5.0, 5.0, 5.0, 5.0)], &black, &[]).unwrap();
    assert_eq!(ink.fills[0].borders.len(), 2);
    let hole = &ink.fills[0].borders[1];
    let area: f64 = hole.iter().map(|s| s.start_point().cross(s.end_point()).z / 2.0).sum();
    close(area, -25.0, 1e-9);
}

#[test]
fn spacing_grows_with_the_area() {
    assert_eq!([4.0, 400.0, 900.0, 1e6].map(spacing_for), [1.0, 2.0, 3.0, 6.0]);
    let small = hatch(&[square(0.0, 0.0, 10.0, 10.0)], &Hatching::default(), &[]).unwrap();
    let large = hatch(&[square(0.0, 0.0, 100.0, 100.0)], &Hatching::default(), &[]).unwrap();
    close(total(&small) * 1.0, 100.0, 4.0);
    close(total(&large) * 6.0, 1e4, 200.0);
}

#[test]
fn patterns() {
    let border = [square(0.0, 0.0, 60.0, 60.0)];
    let with = |kind| hatch(&border, &Hatching { kind, ..how(0.0, 4.0, 1.0) }, &[]).unwrap();
    // 15 lines of 60 mm
    close(total(&with(Pattern::General)), 900.0, 1e-9);
    // Pairs, every 6 mm: 10 pairs
    close(total(&with(Pattern::Steel)), 1200.0, 1e-9);
    // Both directions
    close(total(&with(Pattern::Plastic)), 1800.0, 1e-9);
    // Whole lines every 8 mm and dashed ones between: 8 whole of 60, and 7 of dashes of 3 with gaps of 1
    close(total(&with(Pattern::Brass)), 8.0 * 60.0 + 7.0 * 45.0, 1.0);
    let zigzag = with(Pattern::Insulation);
    assert!(!zigzag.is_empty());
    for stroke in &zigzag.strokes {
        for p in [stroke.curve.start_point(), stroke.curve.end_point()] {
            assert!((-1e-9..=60.0 + 1e-9).contains(&p.x) && (-1e-9..=60.0 + 1e-9).contains(&p.y));
        }
    }
}

#[test]
fn neighbours_differ() {
    // Three squares in a row and one far away: the far one starts again with the first choice
    let parts: Vec<Vec<Vec<Segment>>> =
        [0.0, 10.0, 20.0, 100.0].iter().map(|x| vec![square(*x, 0.0, 10.0, 10.0)]).collect();
    let chosen = neighbours(&parts, &Hatching::default());
    let key = |h: &Hatching| (h.angle, h.offset);
    assert_ne!(key(&chosen[0]), key(&chosen[1]));
    assert_ne!(key(&chosen[1]), key(&chosen[2]));
    assert_eq!(key(&chosen[3]), key(&chosen[0]));
    close(chosen[0].angle, FRAC_PI_4, 1e-12);
    close(chosen[1].angle, 3.0 * FRAC_PI_4, 1e-12);
    // Four in a square: neighbours by a side get a choice of their own
    let four: Vec<Vec<Vec<Segment>>> = [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0), (10.0, 10.0)]
        .iter()
        .map(|(x, y)| vec![square(*x, *y, 10.0, 10.0)])
        .collect();
    let chosen = neighbours(&four, &Hatching::default());
    // Those that share a side differ; diagonal ones meet in a point only and may not
    for (i, j) in [(0, 1), (0, 2), (1, 3), (2, 3)] {
        assert_ne!(key(&chosen[i]), key(&chosen[j]));
    }
}

#[test]
fn wrong_input() {
    let good = Hatching::default();
    let open = vec![line((0.0, 0.0), (10.0, 0.0)), line((10.0, 0.0), (10.0, 10.0))];
    assert_eq!(hatch(&[open], &good, &[]).unwrap_err().fault, Fault::Argument);
    assert_eq!(hatch(&[], &good, &[]).unwrap_err().fault, Fault::Argument);
    let border = [square(0.0, 0.0, 10.0, 10.0)];
    for bad in [how(0.0, 0.0, 0.0), how(f64::NAN, 1.0, 0.0), how(0.0, -1.0, 0.0), how(0.0, 1.0, f64::INFINITY)] {
        assert_eq!(hatch(&border, &bad, &[]).unwrap_err().fault, Fault::Argument);
    }
    let huge = [square(0.0, 0.0, 1e6, 1e6)];
    assert_eq!(hatch(&huge, &how(0.0, 1.0, 0.0), &[]).unwrap_err().fault, Fault::Limit);
    // An area of nothing gives nothing
    let flat = polygon(&[(0.0, 0.0), (10.0, 0.0), (5.0, 0.0)]);
    assert!(hatch(&[flat], &good, &[]).unwrap().is_empty());
}
