// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Offsets of curves of every kind, beside formulas and beside a slow count of points that knows nothing of how they are
//! made.

use geom::Segment;
use num::{Fault, Vec3};
use sketch::{
    Area, Corners, Curve, CurveKind, Drawing, Ends, areas, offset, offset_areas, offset_both, offset_with,
    outline_around,
};
use std::f64::consts::{PI, TAU};

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

fn fitted(drawing: &mut Drawing, places: &[Vec3], closed: bool) -> u32 {
    let points = places.iter().map(|&place| drawing.point(place)).collect();
    add(drawing, CurveKind::Fitted { points, closed, directions: [None, None] })
}

/// The new curves alone.
fn only(drawing: &Drawing, new: &[u32]) -> Drawing {
    let curves = new.iter().map(|&curve| drawing.curves[curve as usize].clone()).collect();
    Drawing { curves, ..drawing.clone() }
}

fn size(drawing: &Drawing, new: &[u32]) -> f64 {
    areas(&only(drawing, new)).unwrap().iter().map(|area| area.size).sum()
}

/// Points along a curve, close enough that a chord is less than 0.000001 of its length beside it.
fn points(segment: &Segment, count: usize) -> Vec<Vec3> {
    let at = |i: usize| segment.start + (segment.end - segment.start) * i as f64 / count as f64;
    (0..=count).map(|i| segment.curve.point(at(i))).collect()
}

fn length(segment: &Segment) -> f64 {
    let sum = |count| points(segment, count).windows(2).map(|pair| (pair[1] - pair[0]).length()).sum::<f64>();
    let (one, two) = (sum(4000), sum(8000));
    two + (two - one) / 3.0
}

fn from_line(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let t = ((p - a).dot(b - a) / (b - a).dot(b - a)).clamp(0.0, 1.0);
    (a + (b - a) * t - p).length()
}

fn from_chain(p: Vec3, chain: &[Vec3]) -> f64 {
    chain.windows(2).map(|pair| from_line(p, pair[0], pair[1])).fold(f64::INFINITY, f64::min)
}

/// Whether a closed chain goes around a point.
fn is_inside(p: Vec3, chain: &[Vec3]) -> bool {
    let crosses = |pair: &&[Vec3]| {
        let (a, b) = (pair[0], pair[1]);
        (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
    };
    chain.windows(2).filter(crosses).count() % 2 == 1
}

/// Short lines, at most 0.0001 mm beside the curve.
fn in_lines(piece: &Segment) -> Vec<Vec3> {
    let mut places: Vec<Vec3> = piece.facets(1e-4, &[]).unwrap().into_iter().map(|t| piece.curve.point(t)).collect();
    // The list of a full turn begins at any place.
    if (piece.end_point() - piece.start_point()).length() > 1e-9 {
        places.insert(0, piece.start_point());
        places.push(piece.end_point());
    }
    places
}

fn chains(area: &Area) -> Vec<Vec<Vec3>> {
    let chain = |border: &Vec<(u32, Segment)>| border.iter().flat_map(|(_, piece)| in_lines(piece)).collect();
    area.borders.iter().map(chain).collect()
}

/// Numbers that look like chance and are always the same.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }
}

/// Around something without dents, the area grows by its length times the distance and a circle (Steiner). Inside a curve
/// that bends nowhere more sharply than the distance the same holds with the other sign.
#[test]
fn an_ellipse_and_a_closed_spline() {
    let mut drawing = Drawing::default();
    let centre = drawing.point(p(3.0, 1.0));
    let ellipse = add(&mut drawing, CurveKind::Ellipse { centre, major: p(8.0, 6.0), minor: 5.0, ends: None });
    let egg: Vec<Vec3> = [(20.0, 0.0), (12.0, 11.0), (-3.0, 12.0), (-14.0, 2.0), (-9.0, -9.0), (8.0, -11.0)]
        .map(|(x, y)| p(x, y))
        .to_vec();
    let egg = fitted(&mut drawing, &egg, true);
    for curve in [ellipse, egg] {
        let old = drawing.segment(curve).unwrap();
        let (around, inside) = (length(&old), size(&drawing, &[curve]));
        // The ellipse bends with a radius of 2.5 at its tips.
        for (distance, towards) in [(3.0, p(50.0, 0.0)), (40.0, p(50.0, 0.0)), (2.4, p(3.0, 1.0)), (0.001, p(3.0, 1.0))]
        {
            let mut drawing = drawing.clone();
            let new = offset(&mut drawing, &[curve], towards, distance).unwrap();
            assert_eq!(new.len(), 1);
            let grown = if towards.x > 40.0 { distance } else { -distance };
            let expected = inside + around * grown + PI * grown * grown;
            let found = size(&drawing, &new);
            assert!((found - expected).abs() < 1e-7 * expected, "{distance}: {found} instead of {expected}");
            let chain = points(&old, 20_000);
            for place in points(&drawing.segment(new[0]).unwrap(), 50) {
                assert!((from_chain(place, &chain) - distance).abs() < 1e-6);
            }
        }
    }
}

/// Further inside than its tips bend, the new curve has a corner on the long axis. There the old one is equally far away
/// above and below: at (x, 0) with x = (a² - b²) / a cos t, where the distance is b √(1 - (x / c)²), c² = a² - b².
#[test]
fn deep_inside_an_ellipse() {
    let (a, b) = (10.0, 5.0);
    let mut drawing = Drawing::default();
    let centre = drawing.point(p(0.0, 0.0));
    let ellipse = add(&mut drawing, CurveKind::Ellipse { centre, major: p(a, 0.0), minor: b, ends: None });
    for distance in [2.501, 2.6, 4.0, 4.999] {
        let new = offset(&mut drawing, &[ellipse], p(0.0, 0.0), distance).unwrap();
        // An upper and a lower half, or one of them cut where the ellipse begins.
        assert!((2..=3).contains(&new.len()), "{distance}: {new:?}");
        let tip = ((a * a - b * b) * (1.0 - distance * distance / (b * b))).sqrt();
        let ends = new.iter().flat_map(|&curve| {
            let segment = drawing.segment(curve).unwrap();
            [segment.start_point(), segment.end_point()]
        });
        let far = ends.fold(0.0, |far: f64, end| far.max(end.x));
        assert!((far - tip).abs() < 1e-6, "{distance}: {far} instead of {tip}");
    }
    for distance in [5.0, 5.001, 9.0] {
        assert!(offset(&mut drawing, &[ellipse], p(0.0, 0.0), distance).unwrap().is_empty());
    }
}

/// Of many closed splines with bumps and dents: a point belongs to the larger area when it lies inside the old one or
/// nearer to it than the distance, and to the smaller one when it lies inside and is not nearer.
#[test]
fn round_offsets_hold_what_is_near() {
    let mut dice = Dice(7);
    let (mut apart, mut empty, mut holes, mut count) = (0, 0, 0, 0);
    for round in 0..60 {
        let corners = 5 + (dice.next() * 6.0) as usize;
        let place = |i: usize, dice: &mut Dice| {
            let (sin, cos) = (TAU * i as f64 / corners as f64).sin_cos();
            p(cos, sin) * dice.between(4.0, 24.0)
        };
        let places: Vec<Vec3> = if round % 5 == 4 {
            // A ring that is open for a tenth of a turn.
            let at = |i: i32, r: f64| {
                p(r, 0.0) * f64::from(i).mul_add(0.628, 0.314).cos()
                    + p(0.0, r) * f64::from(i).mul_add(0.628, 0.314).sin()
            };
            let radius = dice.between(14.0, 18.0);
            (0..10).map(|i| at(i, 22.0)).chain((0..10).rev().map(|i| at(i, radius))).collect()
        } else {
            (0..corners).map(|i| place(i, &mut dice)).collect()
        };
        let corners = places.len();
        let mut drawing = Drawing::default();
        if round % 2 == 0 {
            fitted(&mut drawing, &places, true);
        } else {
            // The same places with lines and arcs in turn between them.
            let points: Vec<u32> = places.iter().map(|&place| drawing.point(place)).collect();
            for i in 0..corners {
                let (start, end) = (points[i], points[(i + 1) % corners]);
                let (from, to) = (places[i], places[(i + 1) % corners]);
                if i % 2 == 0 {
                    add(&mut drawing, CurveKind::Line { start, end });
                } else {
                    let way = to - from;
                    let out = p(way.y, -way.x);
                    let centre = drawing.point((from + to) / 2.0 - out * dice.between(0.8, 2.0));
                    add(&mut drawing, CurveKind::Arc { centre, start, end });
                }
            }
        }
        let old = areas(&drawing).unwrap();
        // Curves that cross themselves are another matter.
        let [old] = &old[..] else { continue };
        if old.borders.len() > 1 || old.borders[0].len() != drawing.curves.len() {
            continue;
        }
        let border = &chains(old)[0];
        for part in [0.4, 1.0, -0.2, -0.5, -0.8] {
            let distance = part * dice.between(5.0, 11.0);
            let new = offset_areas(std::slice::from_ref(old), distance, Corners::Round)
                .unwrap_or_else(|error| panic!("{round}, {distance}: {}", error.text));
            let borders: Vec<Vec<Vec<Vec3>>> = new.iter().map(chains).collect();
            count += 1;
            apart += usize::from(new.len() > 1);
            empty += usize::from(new.is_empty());
            holes += new.iter().map(|area| area.borders.len() - 1).sum::<usize>();
            for _ in 0..150 {
                let place = p(dice.between(-36.0, 36.0), dice.between(-36.0, 36.0));
                let (near, inside) = (from_chain(place, border), is_inside(place, border));
                // The chains lie a little beside the curves.
                if (near - distance.abs()).abs() < 1e-3 || near < 1e-3 {
                    continue;
                }
                let expected = if distance > 0.0 { inside || near < distance } else { inside && near > -distance };
                let times = borders.iter().filter(|area| area.iter().filter(|b| is_inside(place, b)).count() % 2 == 1);
                assert_eq!(times.count(), usize::from(expected), "{round}, {distance}: {place:?}, {near}");
            }
            for place in
                new.iter().flat_map(|area| area.borders.iter().flatten()).flat_map(|(_, piece)| points(piece, 9))
            {
                let near = |(_, piece): &(u32, Segment)| (piece.curve.point(piece.nearest(place)) - place).length();
                let off = (old.borders[0].iter().map(near).fold(f64::INFINITY, f64::min) - distance.abs()).abs();
                assert!(off < 1e-6, "{round}, {distance}: {place:?} is {off} off");
            }
        }
    }
    println!("{count} offsets, {apart} fall apart, of {empty} nothing is left, {holes} holes");
    assert!(apart > 5 && empty > 3 && holes > 3);
}

/// A square of 10 with each kind of corner, 2 further out.
#[test]
fn corners_of_a_square() {
    let mut drawing = Drawing::default();
    let points = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)].map(|place| drawing.point(place));
    let square: Vec<u32> =
        (0..4).map(|i| add(&mut drawing, CurveKind::Line { start: points[i], end: points[(i + 1) % 4] })).collect();
    // The cut leaves of a corner of 2 x 2 a triangle that is √2 - 1 times 2 high.
    let cut = 4.0 * (2.0 * (2f64.sqrt() - 1.0)).powi(2);
    let cases = [
        (Corners::Sharp, 4, 196.0),
        (Corners::Straight, 4, 196.0),
        (Corners::Round, 8, 180.0 + 4.0 * PI),
        (Corners::Cut, 8, 196.0 - cut),
    ];
    for (corners, count, expected) in cases {
        let mut drawing = drawing.clone();
        let new = offset_with(&mut drawing, &square, p(20.0, 5.0), 2.0, corners).unwrap();
        assert_eq!(new.len(), count);
        assert!((size(&drawing, &new) - expected).abs() < 1e-9, "{corners:?}: {}", size(&drawing, &new));
        if corners == Corners::Round {
            for &arc in &new[4..] {
                let CurveKind::Arc { centre, .. } = drawing.curves[arc as usize].kind else { panic!("no arc") };
                assert!(points.contains(&centre));
            }
        }
        // Inside all of them are the same.
        let new = offset_with(&mut drawing, &square, p(5.0, 5.0), 2.0, corners).unwrap();
        assert!(new.len() == 4 && (size(&drawing, &new) - 36.0).abs() < 1e-9);
    }
}

#[test]
fn on_both_sides_at_once() {
    let mut drawing = Drawing::default();
    let centre = drawing.point(p(0.0, 0.0));
    let circle = add(&mut drawing, CurveKind::Circle { centre, radius: 10.0 });
    let [out, inside] = offset_both(&mut drawing, &[circle], p(20.0, 0.0), [1.0, 3.0], Corners::Sharp).unwrap();
    assert_eq!(drawing.curves[out[0] as usize].kind, CurveKind::Circle { centre, radius: 11.0 });
    assert_eq!(drawing.curves[inside[0] as usize].kind, CurveKind::Circle { centre, radius: 7.0 });
    // An open run with a corner.
    let points = [p(20.0, 0.0), p(40.0, 0.0), p(40.0, 20.0)].map(|place| drawing.point(place));
    let run = [0, 1].map(|i| add(&mut drawing, CurveKind::Line { start: points[i], end: points[i + 1] }));
    let [left, right] = offset_both(&mut drawing, &run, p(30.0, 5.0), [2.0, 3.0], Corners::Sharp).unwrap();
    let ends = |curve: u32| {
        let segment = drawing.segment(curve).unwrap();
        [segment.start_point(), segment.end_point()]
    };
    let near = |found: [Vec3; 2], expected: [Vec3; 2]| (0..2).all(|i| (found[i] - expected[i]).length() < 1e-9);
    assert!(near(ends(left[0]), [p(20.0, 2.0), p(38.0, 2.0)]) && near(ends(left[1]), [p(38.0, 2.0), p(38.0, 20.0)]));
    assert!(
        near(ends(right[0]), [p(20.0, -3.0), p(43.0, -3.0)]) && near(ends(right[1]), [p(43.0, -3.0), p(43.0, 20.0)])
    );
    // One of the two that cannot be drawn leaves the drawing as it was.
    let before = drawing.clone();
    for wrong in [[1.0, 0.0], [-1.0, 1.0], [1.0, f64::NAN]] {
        let error = offset_both(&mut drawing, &run, p(30.0, 5.0), wrong, Corners::Sharp).unwrap_err();
        assert!(error.fault == Fault::Refused && drawing == before);
    }
}

/// Around a curve that bends nowhere more sharply than the distance, a slot has the size of its middle line times its
/// width, whichever way it bends (Pappus), and its ends come on top.
#[test]
fn slots_around_lines_arcs_and_splines() {
    let mut drawing = Drawing::default();
    let [start, end, centre] = [p(10.0, 0.0), p(-10.0, 0.0), p(0.0, 0.0)].map(|place| drawing.point(place));
    let arc = add(&mut drawing, CurveKind::Arc { centre, start, end });
    let line = add(&mut drawing, CurveKind::Line { start, end });
    let wave = fitted(&mut drawing, &[p(0.0, 0.0), p(20.0, 9.0), p(40.0, -4.0), p(65.0, 10.0)], false);
    let ends = drawing.point(p(0.0, 5.0));
    let ellipse = CurveKind::Ellipse { centre, major: p(10.0, 0.0), minor: 5.0, ends: Some([start, ends]) };
    let ellipse = add(&mut drawing, ellipse);
    for curve in [arc, line, wave, ellipse] {
        let middle = length(&drawing.segment(curve).unwrap());
        for (ends, cap) in [(Ends::Flat, 0.0), (Ends::Round, PI * 4.0), (Ends::Square, 2.0 * 4.0 * 2.0)] {
            let mut drawing = drawing.clone();
            let new = outline_around(&mut drawing, &[curve], p(1.0, 60.0), [2.0; 2], Corners::Sharp, ends).unwrap();
            let expected = middle * 4.0 + cap;
            let found = size(&drawing, &new);
            assert!((found - expected).abs() < 1e-6 * expected, "{curve} {ends:?}: {found} instead of {expected}");
        }
        // On one side only, up to the curve itself.
        let new = outline_around(&mut drawing, &[curve], p(1.0, 60.0), [2.0, 0.0], Corners::Sharp, Ends::Flat).unwrap();
        assert_eq!(new.len(), 4);
    }
    let error = outline_around(&mut drawing, &[line], p(1.0, 60.0), [0.0; 2], Corners::Sharp, Ends::Flat).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
}

/// Of a random open run the two-sided outline with round ends holds just what is near, and new curves on one side are
/// never too near and never too far.
#[test]
fn open_runs() {
    let mut dice = Dice(11);
    for round in 0..40 {
        let places: Vec<Vec3> =
            (0..6).map(|i| p(f64::from(i) * 8.0 + dice.between(-6.0, 6.0), dice.between(-12.0, 12.0))).collect();
        let mut drawing = Drawing::default();
        let run: Vec<u32> = if round % 2 == 0 {
            vec![fitted(&mut drawing, &places, false)]
        } else {
            let points: Vec<u32> = places.iter().map(|&place| drawing.point(place)).collect();
            points.windows(2).map(|p| add(&mut drawing, CurveKind::Line { start: p[0], end: p[1] })).collect()
        };
        let chain: Vec<Vec3> = run.iter().flat_map(|&curve| in_lines(&drawing.segment(curve).unwrap())).collect();
        for distance in [0.5, 2.0, 5.0, 9.0] {
            let mut drawing = drawing.clone();
            let new = outline_around(&mut drawing, &run, p(1.0, 99.0), [distance; 2], Corners::Round, Ends::Round)
                .unwrap_or_else(|error| panic!("{round}, {distance}: {}", error.text));
            let found = areas(&only(&drawing, &new)).unwrap();
            // The outer one, less its holes. What `areas` lists beside it are the holes themselves.
            let outer = found.iter().max_by(|a, b| extent(a).total_cmp(&extent(b))).unwrap();
            let borders = chains(outer);
            for _ in 0..200 {
                let place = p(dice.between(-20.0, 60.0), dice.between(-25.0, 25.0));
                let near = from_chain(place, &chain);
                if (near - distance).abs() > 1e-3 {
                    let inside = borders.iter().filter(|b| is_inside(place, b)).count() % 2 == 1;
                    assert_eq!(inside, near < distance, "{round}, {distance}: {place:?} is {near} away");
                }
            }
            for towards in [p(20.0, 200.0), p(20.0, -200.0)] {
                let new = offset_with(&mut drawing, &run, towards, distance, Corners::Round)
                    .unwrap_or_else(|error| panic!("{round}, {distance}: {}", error.text));
                for place in new.iter().flat_map(|&curve| points(&drawing.segment(curve).unwrap(), 40)) {
                    let near = from_chain(place, &chain);
                    // Beside the ends a new curve may come nearer to them.
                    let end =
                        places.first().into_iter().chain(places.last()).any(|&end| (place - end).length() < distance);
                    assert!(near < distance + 2e-4 && (near > distance - 2e-4 || end), "{round}, {distance}: {near}");
                }
            }
        }
    }
}

fn extent(area: &Area) -> f64 {
    area.borders[0].iter().map(|(_, piece)| piece.start_point().length()).fold(0.0, f64::max)
}

/// Two squares of 10 that lie 3 apart grow together at 1.5, and a hole of 4 is gone at 2.
#[test]
fn areas_with_holes_and_neighbours() {
    let mut drawing = Drawing::default();
    let mut square = |x: f64, y: f64, size: f64| {
        let points = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)].map(|(u, v)| drawing.point(p(x + u, y + v)));
        for i in 0..4 {
            add(&mut drawing, CurveKind::Line { start: points[i], end: points[(i + 1) % 4] });
        }
    };
    square(0.0, 0.0, 10.0);
    square(13.0, 0.0, 10.0);
    square(3.0, 3.0, 4.0);
    let all = areas(&drawing).unwrap();
    let plates: Vec<Area> = all.into_iter().filter(|area| area.size > 20.0).collect();
    let sizes = |distance: f64| {
        let mut sizes: Vec<f64> =
            offset_areas(&plates, distance, Corners::Sharp).unwrap().iter().map(|area| area.size).collect();
        sizes.sort_by(f64::total_cmp);
        sizes
    };
    let near = |found: Vec<f64>, expected: &[f64]| {
        found.len() == expected.len() && found.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-9)
    };
    assert!(near(sizes(1.0), &[140.0, 144.0]), "{:?}", sizes(1.0));
    assert!(near(sizes(1.5), &[26.0 * 13.0 - 1.0]), "{:?}", sizes(1.5));
    assert!(near(sizes(2.0), &[27.0 * 14.0]), "{:?}", sizes(2.0));
    // The walls around the hole are 3 thick.
    assert!(near(sizes(-1.0), &[64.0 - 36.0, 64.0]), "{:?}", sizes(-1.0));
    assert!(near(sizes(-1.5), &[49.0]), "{:?}", sizes(-1.5));
    assert!(near(sizes(-5.0), &[]), "{:?}", sizes(-5.0));
    assert!(offset_areas(&[], 1.0, Corners::Sharp).unwrap().is_empty());
    assert_eq!(offset_areas(&plates, 0.0, Corners::Sharp).unwrap_err().fault, Fault::Refused);
}

/// Far away, and tiny beside huge.
#[test]
fn far_away_and_very_different_sizes() {
    for (at, scale) in [(p(1e5, -1e5), 1.0), (p(0.0, 0.0), 1e-2), (p(0.0, 0.0), 1e3)] {
        let mut drawing = Drawing::default();
        let centre = drawing.point(at);
        let ellipse = CurveKind::Ellipse { centre, major: p(10.0, 0.0) * scale, minor: 5.0 * scale, ends: None };
        let ellipse = add(&mut drawing, ellipse);
        let new = offset(&mut drawing, &[ellipse], at + p(99.0, 0.0) * scale, 2.0 * scale).unwrap();
        let old = length(&drawing.segment(ellipse).unwrap()) / scale;
        let expected = 50.0 * PI + 2.0 * old + 4.0 * PI;
        let found = size(&drawing, &new) / scale / scale;
        assert!((found - expected).abs() < 1e-5 * expected, "{found} instead of {expected}");
    }
}

/// A spline can be straight. Then the outline around it is that of a line, with all three kinds of ends.
#[test]
fn a_straight_spline_is_a_line() {
    let (long, wide) = (44.0, 9.0);
    for (from, angle) in [(p(0.0, -22.0), PI / 2.0), (p(3.0, 4.0), 0.0), (p(-7.0, 130.0), 0.7), (p(1.0, 2.0), 3.9)] {
        let way = p(angle.cos(), angle.sin());
        for stops in [vec![0.0, 0.25, 0.75, 1.0], vec![0.0, 1.0], vec![0.0, 0.1, 0.35, 0.4, 0.8, 1.0]] {
            let places: Vec<Vec3> = stops.iter().map(|&stop| from + way * (stop * long)).collect();
            let more = [(Ends::Flat, 0.0), (Ends::Round, PI * wide * wide / 4.0), (Ends::Square, wide * wide)];
            for (ends, more) in more {
                for distances in [[wide / 2.0; 2], [2.0, 7.0]] {
                    let mut drawing = Drawing::default();
                    let curve = fitted(&mut drawing, &places, false);
                    let beside = from + p(-way.y, way.x) * 60.0;
                    let new = outline_around(&mut drawing, &[curve], beside, distances, Corners::Round, ends).unwrap();
                    let (size, exact) = (size(&drawing, &new), long * wide + more);
                    assert!((size - exact).abs() < 1e-7 * exact, "{angle} {stops:?} {ends:?}: {size} for {exact}");
                }
            }
        }
    }
}
