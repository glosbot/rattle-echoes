// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles for areas with holes. Expected numbers follow from the rules in the comments or were worked out by hand.

mod common;

use area2d::{Triangles, triangulate, triangulate_within};
use common::{Outline, Random, area_of, circle, squares, turn};
use num::{Fault, Vec2};
use std::collections::HashMap;

/// The rules that must hold. Together they say that the triangles fill the area once: they have its border and
/// none lies upside down.
fn check(outline: &Outline) -> Triangles {
    let result = triangulate(&outline.points, &outline.loops).unwrap();
    assert_eq!(result.fault, 0.0);
    for t in &result.triangles {
        let [a, b, c] = t.map(|i| outline.points[i as usize]);
        let side = turn(a, b, c);
        // Without area only where two points share a place.
        assert!(side > 0 || side == 0 && (a == b || b == c || c == a), "{t:?} {side} {a:?} {b:?} {c:?}");
    }
    check_edges(outline, &result);
    result
}

/// The rules that hold for an unsound border too.
fn check_edges(outline: &Outline, result: &Triangles) {
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &result.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edges.entry((a, b)).or_default() += 1;
        }
    }
    if result.fault == 0.0 {
        assert!(edges.values().all(|&count| count == 1), "an edge has two triangles on one side");
    }
    for border in &outline.loops {
        for (i, &a) in border.iter().enumerate() {
            *edges.entry((a, border[(i + 1) % border.len()])).or_default() -= 1;
        }
    }
    for (&(a, b), &count) in &edges {
        assert!(count == edges.get(&(b, a)).copied().unwrap_or(0), "edge {a} {b} has no neighbour");
    }
    let area = |t: &[u32; 3]| area_of(&t.map(|i| outline.points[i as usize]));
    let (sum, size) = result.triangles.iter().map(area).fold((0.0, 0.0), |s, a| (s.0 + a, s.1 + a.abs()));
    if outline.points.is_empty() {
        return;
    }
    let reach = outline.points.iter().map(|&p| (p - outline.points[0]).length()).fold(0.0, f64::max);
    let rounding = 1e-15 * (2.0 * reach).powi(2) * outline.count() as f64;
    assert!((sum - outline.area()).abs() <= 1e-12 * size + rounding, "area {sum} instead of {}", outline.area());
}

#[test]
fn random_squares_with_points_in_line_and_touching_corners() {
    let mut random = Random::new(2);
    let mut points = 0;
    for round in 0..3000 {
        let (width, height) = (1 + random.below(12), 1 + random.below(12));
        let filled = random.unit();
        let mut outline = squares(&mut random, width, height, filled, round % 2 == 0);
        if round % 3 > 0 {
            // Turned, so that points in one line are so only up to the last digit.
            let (sin, cos) = random.unit().sin_cos();
            for p in &mut outline.points {
                *p = Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos) * 7.3;
            }
        }
        points += outline.count();
        check(&outline);
    }
    assert!(points > 100_000);
}

#[test]
fn a_large_field_of_squares() {
    let outline = squares(&mut Random::new(3), 150, 150, 0.6, false);
    assert!(outline.count() > 15_000);
    check(&outline);
}

#[test]
fn a_plate_with_many_round_holes() {
    let mut outline = Outline::default();
    outline.add([(0.0, 0.0), (400.0, 0.0), (400.0, 300.0), (0.0, 300.0)].map(|(x, y)| Vec2::new(x, y)));
    for i in 0..38 {
        for j in 0..28 {
            outline.add(circle(Vec2::new(10.0 * i as f64 + 15.0, 10.0 * j as f64 + 15.0), 4.9, 48, true));
            // An island in every seventh hole.
            if (i + j) % 7 == 0 {
                outline.add(circle(Vec2::new(10.0 * i as f64 + 15.0, 10.0 * j as f64 + 15.0), 3.0, 30, false));
            }
        }
    }
    let result = check(&outline);
    let islands = 38 * 28 / 7;
    assert_eq!(result.triangles.len(), outline.count() + 2 * 38 * 28 - 2 * (1 + islands));
}

#[test]
fn slivers_and_long_lines() {
    // Two waves a billionth of a millimetre apart, and a triangle with a thousand points on each side.
    let mut outline = Outline::default();
    let wave = |i: usize, shift: f64| Vec2::new(i as f64 * 0.01, (i as f64 * 0.02).sin() * 5.0 + shift);
    outline.add((0..3000).map(|i| wave(i, 0.0)).chain((0..3000).rev().map(|i| wave(i, 1e-9))));
    check(&outline);

    let corners = [Vec2::new(0.1, 0.2), Vec2::new(90.3, 11.7), Vec2::new(33.3, 70.1)];
    let mut outline = Outline::default();
    outline.add((0..3000).map(|i| {
        let (a, b) = (corners[i / 1000], corners[(i / 1000 + 1) % 3]);
        a + (b - a) * ((i % 1000) as f64 / 1000.0)
    }));
    let result = triangulate(&outline.points, &outline.loops).unwrap();
    check_edges(&outline, &result);
    assert_eq!(result.triangles.len(), 2998);
    assert_eq!(result.fault, 0.0);

    // Exactly in line, all on one side of the area.
    let mut outline = Outline::default();
    outline.add((0..2000).map(|i| Vec2::new(i as f64, 0.0)).chain([Vec2::new(700.0, 1e-7)]));
    check(&outline);
}

#[test]
fn a_long_spiral() {
    let turn = |i: usize, radius: f64| {
        let angle = i as f64 * 0.05;
        Vec2::new(angle.cos(), angle.sin()) * (radius + angle)
    };
    let mut outline = Outline::default();
    outline.add((0..4000).map(|i| turn(i, 5.0)).rev().chain((0..4000).map(|i| turn(i, 7.0))));
    let result = check(&outline);
    assert_eq!(result.triangles.len(), 7998);
}

#[test]
fn holes_that_touch_the_border_and_each_other() {
    let at = |list: &[(f64, f64)]| list.iter().map(|&(x, y)| Vec2::new(x, y)).collect::<Vec<_>>();
    // Leftmost corners in one place, a hole that touches in two places, holes that touch each other.
    let mut outline = Outline::default();
    outline.add(at(&[(0.0, 0.0), (10.0, -10.0), (20.0, 0.0), (10.0, 10.0)]));
    outline.add(at(&[(0.0, 0.0), (5.0, 2.0), (6.0, 0.0), (5.0, -2.0)]));
    outline.add(at(&[(6.0, 0.0), (9.0, 1.0), (20.0, 0.0), (9.0, -1.0)]));
    outline.add(at(&[(5.0, 2.0), (5.0, 4.0), (6.0, 4.0)]));
    check(&outline);

    // Corners of a hole on the edges of the outer border, which have no point there. Two triangles without area
    // are needed, one per place.
    let mut outline = Outline::default();
    outline.add(at(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]));
    outline.add(at(&[(0.0, 5.0), (5.0, 7.0), (6.0, 0.0)]));
    let result = triangulate(&outline.points, &outline.loops).unwrap();
    assert_eq!(result.fault, 0.0);
    check_edges(&outline, &result);
    let areas = result.triangles.iter().map(|t| area_of(&t.map(|i| outline.points[i as usize])));
    assert_eq!(areas.filter(|&area| area == 0.0).count(), 2);
}

/// A plate with holes that touch each other and its sides, in corners or in the middle of an edge.
fn touching_holes(random: &mut Random, kind: usize) -> Outline {
    let (width, height) = (1 + random.below(9), 1 + random.below(9));
    let (w, h) = (width as f64, height as f64);
    let mut outline = Outline::default();
    if kind == 2 {
        // Round holes on a slanted side, each with an island that touches it along two edges.
        let along = Vec2::new(w, 0.3) / Vec2::new(w, 0.3).length();
        let up = Vec2::new(-along.y, along.x);
        outline.add([along * -1.0, along * (w + 1.0), along * w + up * (1.0 + h), up]);
        for x in 0..width {
            let middle = along * (x as f64 + 0.45) + up * 0.4;
            let count = 4 * (1 + random.below(12));
            let place = |p: Vec2| middle + along * p.x + up * p.y;
            outline.add(circle(Vec2::ZERO, 0.4, count, true).map(place));
            outline.add(circle(Vec2::new(0.0, 0.2), 0.2, count, false).map(place));
        }
        return outline;
    }
    outline.add([(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| Vec2::new(x, y)));
    for x in 0..width {
        for y in 0..height {
            let middle = Vec2::new(x as f64 + 0.5, y as f64 + 0.5);
            if random.unit() < 0.7 {
                outline.add(circle(middle, 0.5, if kind == 0 { 4 } else { 3 + random.below(30) }, true));
            }
        }
    }
    outline
}

#[test]
fn what_almost_touches() {
    let mut random = Random::new(5);
    let mut unsound = 0;
    for round in 0..1600 {
        let mut outline = touching_holes(&mut random, round % 3);
        if round % 2 == 0 {
            let (sin, cos) = (random.unit() * 7.0).sin_cos();
            for p in &mut outline.points {
                *p = Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos) + Vec2::new(17.0, 3.0);
            }
        }
        let size = [0.0, 1e-15, 1e-13, 1e-11, 1e-9, 1e-7][random.below(6)];
        for p in &mut outline.points {
            *p = *p + (random.point(2.0) - Vec2::new(1.0, 1.0)) * size;
        }
        let result = triangulate(&outline.points, &outline.loops).unwrap();
        check_edges(&outline, &result);
        let limit = 40.0 * f64::max(size, 1e-14);
        assert!(result.fault <= limit, "{} with faults of {size}", result.fault);
        assert!(least_area(&outline, &result) >= -limit);
        unsound += (result.fault > 0.0) as usize;
    }
    assert!(unsound > 1000, "{unsound}");
}

#[test]
fn corners_on_edges_without_a_fault() {
    for (width, height) in [(1, 1), (2, 1), (3, 5), (12, 12)] {
        let mut outline = Outline::default();
        let (w, h) = (width as f64, height as f64);
        outline.add([(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| Vec2::new(x, y)));
        for i in 0..width * height {
            let (x, y) = ((i % width) as f64, (i / width) as f64);
            outline.add([(0.0, 0.5), (0.5, 1.0), (1.0, 0.5), (0.5, 0.0)].map(|(u, v)| Vec2::new(x + u, y + v)));
        }
        let result = triangulate(&outline.points, &outline.loops).unwrap();
        check_edges(&outline, &result);
        assert_eq!(result.fault, 0.0);
        assert_eq!(least_area(&outline, &result), 0.0);
    }
}

fn least_area(outline: &Outline, result: &Triangles) -> f64 {
    let areas = result.triangles.iter().map(|t| area_of(&t.map(|i| outline.points[i as usize])));
    areas.fold(f64::INFINITY, f64::min)
}

#[test]
fn any_simple_loop() {
    // Random points, and the way between them changed until it no longer crosses itself.
    let mut random = Random::new(6);
    for round in 0..150 {
        let count = 4 + random.below(60);
        // On a coarse grid many points lie in one line.
        let mut points: Vec<Vec2> = Vec::new();
        while points.len() < count {
            let p = random.point(20.0);
            let p = if round % 2 == 0 { Vec2::new(p.x.floor(), p.y.floor()) } else { p };
            if !points.contains(&p) {
                points.push(p);
            }
        }
        let mut changed = true;
        while changed {
            changed = false;
            for i in 0..count - 1 {
                for j in i + 2..count {
                    let (a, b, c, d) = (points[i], points[i + 1], points[j], points[(j + 1) % count]);
                    if (a - c).length() + (b - d).length() < (a - b).length() + (c - d).length() - 1e-9 {
                        points[i + 1..=j].reverse();
                        changed = true;
                    }
                }
            }
        }
        if area_of(&points) < 0.0 {
            points.reverse();
        }
        let on_edge =
            (0..count).any(|i| points.iter().any(|&p| common::is_between(p, points[i], points[(i + 1) % count])));
        if area_of(&points) > 0.0 && !on_edge {
            let mut outline = Outline::default();
            outline.add(points);
            check(&outline);
        }
    }
}

#[test]
fn an_unsound_border_keeps_its_edges() {
    let mut random = Random::new(4);
    let mut unsound = 0;
    for round in 0..2000 {
        let mut outline = squares(&mut random, 8, 8, 0.6, round % 2 == 0);
        // From rounding faults up to points thrown about.
        let size = [1e-15, 1e-12, 1e-3, 0.3, 3.0][round % 5];
        for p in &mut outline.points {
            *p = *p + (random.point(2.0) - Vec2::new(1.0, 1.0)) * size;
        }
        let result = triangulate(&outline.points, &outline.loops).unwrap();
        check_edges(&outline, &result);
        for most in [0.0, 1e-9, 0.1, result.fault, f64::INFINITY] {
            let within = triangulate_within(&outline.points, &outline.loops, most).unwrap();
            assert_eq!(within.as_ref(), (result.fault <= most).then_some(&result.triangles));
        }
        unsound += (result.fault > 0.0) as usize;
        if size < 1e-6 {
            // Nothing larger than the fault itself may lie upside down.
            assert!(result.fault < 20.0 * size, "{} with faults of {size}", result.fault);
            let worst = least_area(&outline, &result);
            assert!(worst > -20.0 * size, "{worst} with faults of {size}");
        }
    }
    assert!(unsound > 500, "{unsound}");
}

/// A square of 4 whose border runs from the middle of its upper side to `tip` and back.
fn square_with_a_way_to(tip: &[Vec2], apart: bool) -> Outline {
    let corners = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (2.0, 4.0)].map(|(x, y)| Vec2::new(x, y));
    let mut outline = Outline::default();
    outline.add(corners.iter().chain(tip).copied());
    let back: Vec<u32> = if apart {
        let first = outline.points.len() as u32;
        outline.points.extend(tip[..tip.len() - 1].iter().rev().chain([&corners[3]]));
        (first..outline.points.len() as u32).collect()
    } else {
        (3..outline.points.len() as u32 - 1).rev().collect()
    };
    outline.loops[0].extend(back);
    outline.loops[0].push(outline.points.len() as u32);
    outline.points.push(Vec2::new(0.0, 4.0));
    outline
}

#[test]
fn a_border_that_runs_out_and_back_on_itself() {
    let into = [Vec2::new(2.0, 3.0), Vec2::new(1.0, 1.0), Vec2::new(3.0, 2.0)];
    let away = [Vec2::new(2.0, 5.0), Vec2::new(1.0, 7.0), Vec2::new(3.0, 6.0)];
    for count in 1..=3 {
        for apart in [false, true] {
            let slit = check(&square_with_a_way_to(&into[..count], apart));
            assert_eq!(slit.triangles.len(), 3 + 2 * count, "a slit of {count}, apart: {apart}");
            let line = square_with_a_way_to(&away[..count], apart);
            let result = triangulate(&line.points, &line.loops).unwrap();
            assert_eq!(result.fault, 0.0);
            check_edges(&line, &result);
        }
    }
    // From a hole, and around the corner furthest left.
    let mut plate = Outline::default();
    plate.add([(-9.0, 9.0), (-9.0, -9.0), (9.0, -9.0), (9.0, 9.0)].map(|(x, y)| Vec2::new(x, y)));
    plate.add([(0.0, 0.0), (0.0, 4.0), (4.0, 0.0), (-3.0, -3.0), (-1.0, -5.0)].map(|(x, y)| Vec2::new(x, y)));
    plate.loops[1] = vec![4, 5, 6, 4, 7, 8, 7];
    check(&plate);
    // Nothing but a way out and back.
    let mut outline = Outline { points: away.to_vec(), loops: vec![vec![0, 1, 2, 1]] };
    assert_eq!(check(&outline).triangles, Vec::<[u32; 3]>::new());
    outline.loops = vec![vec![0, 1]];
    assert_eq!(check(&outline).triangles, Vec::<[u32; 3]>::new());
}

#[test]
fn an_area_inside_another_one_is_a_fault() {
    let outline = |loops: &[(f64, f64, f64, bool)]| {
        let mut outline = Outline::default();
        for &(x, y, radius, clockwise) in loops {
            outline.add(circle(Vec2::new(x, y), radius, 24, clockwise));
        }
        outline
    };
    let fault = |loops: &[(f64, f64, f64, bool)]| {
        let outline = outline(loops);
        let result = triangulate(&outline.points, &outline.loops).unwrap();
        check_edges(&outline, &result);
        result.fault
    };
    // An island in a hole, and two areas side by side.
    check(&outline(&[(0.0, 0.0, 9.0, false), (0.0, 0.0, 6.0, true), (0.0, 0.0, 4.0, false)]));
    check(&outline(&[(0.0, 0.0, 9.0, false), (20.0, 0.0, 6.0, false)]));
    // The fault is the width of the smaller one, wherever it lies and whatever else is there.
    for (x, y) in [(0.0, 0.0), (5.0, 0.0), (-3.0, 4.0)] {
        assert!((fault(&[(0.0, 0.0, 9.0, false), (x, y, 2.0, false)]) - 32f64.sqrt()).abs() < 1e-9);
    }
    let ring = [(0.0, 0.0, 9.0, false), (0.0, 0.0, 6.0, true)];
    assert!(fault(&[&ring[..], &[(7.5, 0.0, 1.0, false)]].concat()) > 2.0);
    assert!(fault(&[&ring[..], &[(0.0, 0.0, 9.0, false)]].concat()) > 20.0);
    assert!(fault(&[(0.0, 0.0, 9.0, false), (0.0, 0.0, 6.0, false), (0.0, 0.0, 4.0, true)]) > 10.0);
    // It touches the other border from inside, in a corner.
    let inside = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (1.0, 2.0), (2.0, 3.0)];
    let mut touching = Outline::default();
    touching.points.extend(inside.map(|(x, y)| Vec2::new(x, y)));
    touching.loops = vec![vec![0, 1, 2, 3], vec![0, 5, 4]];
    let result = triangulate(&touching.points, &touching.loops).unwrap();
    check_edges(&touching, &result);
    assert!(result.fault > 2.0, "{}", result.fault);
    touching.loops[1].reverse();
    check(&touching);
}

/// The same loops the other way round have the same triangles, also the other way round, and no sound border. Before, the
/// comb took a thousand times as long as the right way round: more than a minute.
#[test]
fn a_border_that_runs_the_wrong_way_round_is_filled_as_quickly() {
    let mut comb = Outline::default();
    let teeth = 4000;
    let tooth = |i: usize| [Vec2::new(i as f64 + 0.5, 9.0), Vec2::new(i as f64, 1.0)];
    let corners = [Vec2::ZERO, Vec2::new(teeth as f64, 0.0)];
    comb.add(corners.into_iter().chain((0..teeth).rev().flat_map(tooth)));
    let mut ring = Outline::default();
    ring.add(circle(Vec2::ZERO, 9.0, 24, false));
    ring.add(circle(Vec2::new(1.0, 2.0), 5.0, 24, true));
    for right in [comb, ring] {
        let sound = check(&right);
        let mut wrong = right.clone();
        wrong.loops.iter_mut().for_each(|border| border.reverse());
        let found = triangulate(&wrong.points, &wrong.loops).unwrap();
        check_edges(&wrong, &found);
        assert_eq!((found.triangles.len(), found.fault), (sound.triangles.len(), f64::INFINITY));
        assert_eq!(triangulate_within(&wrong.points, &wrong.loops, 1e9).unwrap(), None);
    }
}

#[test]
fn a_wrong_call_is_an_error() {
    let points = [Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(0.0, f64::NAN)];
    let fault = |border: Vec<u32>| triangulate(&points, &[border]).unwrap_err().fault;
    assert_eq!(fault(vec![0, 1, 7]), Fault::Broken);
    assert_eq!(fault(vec![0, 1, 2]), Fault::Refused);
    assert_eq!(triangulate(&points, &[vec![0, 1]]).unwrap().triangles, Vec::<[u32; 3]>::new());
}
