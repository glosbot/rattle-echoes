// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas between curves. Expected sizes were worked out by hand, or follow from the rule in the comment.

mod common;

use area2d::{Area, enclosed};
use common::{Random, length_of, some_ellipse, some_spline};
use geom::{Curve, Frame, Segment};
use num::{Fault, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// Points up to this far apart count as one, in millimetres.
const TOUCH: f64 = 1e-5;

fn flat(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn line(a: (f64, f64), b: (f64, f64)) -> Segment {
    let (start, way) = (flat(a.0, a.1), flat(b.0 - a.0, b.1 - a.1));
    Segment { curve: Curve::Line { origin: start, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(centre: (f64, f64), radius: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: flat(centre.0, centre.1), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

fn circle(x: f64, y: f64, radius: f64) -> Segment {
    arc((x, y), radius, 0.0, TAU)
}

fn way(points: &[(f64, f64)]) -> Vec<Segment> {
    points.windows(2).map(|p| line(p[0], p[1])).collect()
}

fn rectangle(x: f64, y: f64, width: f64, height: f64) -> Vec<Segment> {
    way(&[(x, y), (x + width, y), (x + width, y + height), (x, y + height), (x, y)])
}

/// Numbers the curves, finds the areas and checks the rules that always hold.
fn areas(curves: &[Segment]) -> Vec<Area> {
    areas_beyond(curves, 0.0, 1e-5)
}

/// The same when the curves do not end exactly where they meet: pieces may go this far beyond the ends of their curves,
/// and leave gaps of this size, in millimetres.
fn areas_beyond(curves: &[Segment], beyond: f64, gap: f64) -> Vec<Area> {
    let curves: Vec<(u32, Segment)> = (100..).zip(curves.iter().cloned()).collect();
    let areas = enclosed(&curves).unwrap();
    for area in &areas {
        assert!(area.size > 0.0);
        for (i, border) in area.borders.iter().enumerate() {
            let mut around = 0.0;
            for (k, (number, piece)) in border.iter().enumerate() {
                let given = &curves[*number as usize - 100].1;
                assert_eq!(piece.curve, given.curve);
                let (low, high) = (given.start.min(given.end), given.start.max(given.end));
                assert!((piece.end - piece.start).abs() <= high - low + 2.0 * beyond);
                let inside = given.curve.point(piece.start.clamp(low, high));
                assert!((piece.start_point() - inside).length() <= beyond);
                let next = &border[(k + 1) % border.len()].1;
                assert!((piece.end_point() - next.start_point()).length() <= gap, "{border:?}");
                around += common::beside(piece, Vec2::ZERO).0;
            }
            assert!((around > 0.0) == (i == 0), "{area:?}");
        }
    }
    for pair in areas.windows(2) {
        assert!(pair[0].size <= pair[1].size * (1.0 + 1e-7));
    }
    areas
}

fn sizes(curves: &[Segment]) -> Vec<f64> {
    areas(curves).iter().map(|area| area.size).collect()
}

#[track_caller]
fn same(found: &[f64], wanted: &[f64]) {
    let fits = found.len() == wanted.len() && found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-9 * b);
    assert!(fits, "{found:?} instead of {wanted:?}");
}

fn holes(areas: &[Area]) -> Vec<usize> {
    areas.iter().map(|area| area.borders.len() - 1).collect()
}

#[test]
fn rectangles_and_circles() {
    let plate = rectangle(0.0, 0.0, 6.0, 4.0);
    same(&sizes(&plate), &[24.0]);
    same(&sizes(&[plate.clone(), rectangle(4.0, 3.0, 5.0, 5.0)].concat()), &[2.0, 22.0, 23.0]);
    // A hole, and an island in it.
    let found = areas(&[&plate[..], &[circle(3.0, 2.0, 1.5), circle(3.0, 2.0, 1.0)]].concat());
    assert_eq!(holes(&found), [0, 1, 1]);
    same(&found.iter().map(|area| area.size).collect::<Vec<_>>(), &[PI, 1.25 * PI, 24.0 - 2.25 * PI]);
    assert!((found[2].centre - Vec2::new(3.0, 2.0)).length() < 1e-14);
    // Whole circles come back whole, around a hole the other way.
    assert_eq!(found[0].borders, [[(105, circle(3.0, 2.0, 1.0))]]);
    assert_eq!(found[1].borders[1], [(105, circle(3.0, 2.0, 1.0).reversed())]);
    // Two circles: a lens between two moons.
    let lens = 2.0 * PI / 3.0 - 0.75f64.sqrt();
    let found = areas(&[circle(0.0, 0.0, 1.0), circle(1.0, 0.0, 1.0)]);
    same(&found.iter().map(|area| area.size).collect::<Vec<_>>(), &[lens, PI - lens, PI - lens]);
    assert!((found[0].centre - Vec2::new(0.5, 0.0)).length() < 1e-15);
    // The centre of a half disc.
    let half = areas(&[arc((2.0, 1.0), 3.0, 0.0, PI), line((-1.0, 1.0), (5.0, 1.0))]);
    assert!((half[0].centre - Vec2::new(2.0, 1.0 + 4.0 / PI)).length() < 1e-14, "{half:?}");
}

#[test]
fn borders_begin_with_the_first_curve_and_run_on_past_the_ends_of_others() {
    // A plate, its middle line, and a loose end that starts in the middle of the lower side.
    let mut curves = rectangle(0.0, 0.0, 6.0, 4.0);
    curves.extend([line((3.0, 0.0), (3.0, 4.0)), line((1.0, 0.0), (1.0, 1.0))]);
    let found = areas(&curves);
    let numbers = |area: &Area| area.borders[0].iter().map(|piece| piece.0).collect::<Vec<_>>();
    assert_eq!(found.iter().map(numbers).collect::<Vec<_>>(), [vec![100, 104, 102, 103], vec![100, 101, 102, 104]]);
    assert_eq!((found[0].borders[0][0].1.start, found[0].borders[0][0].1.end), (0.0, 3.0));
    // The hole in a larger plate knows nothing of the middle line.
    curves.extend(rectangle(-1.0, -1.0, 8.0, 6.0));
    let found = areas(&curves);
    assert_eq!(found[2].borders[1].iter().map(|piece| piece.0).collect::<Vec<_>>(), [100, 103, 102, 101]);
    // An arc that goes on past the point where the circle begins.
    let found = areas(&[circle(0.0, 0.0, 5.0), line((3.0, -4.0), (3.0, 4.0))]);
    let [(_, small), (101, _)] = &found[0].borders[0][..] else { panic!("{found:?}") };
    assert!((small.start - (TAU - 0.8f64.asin())).abs() < 1e-15 && (small.end - TAU - 0.8f64.asin()).abs() < 1e-15);
}

#[test]
fn what_touches() {
    // Circles in each other, all through one point, given in any order and with any beginning.
    let nested: Vec<Segment> =
        [3.0, 1.0, 5.0, 2.0, 4.0].iter().map(|&r: &f64| arc((r * 0.6, r * 0.8), r, r, r + TAU)).collect();
    let found = areas(&nested);
    same(&found.iter().map(|area| area.size / PI).collect::<Vec<_>>(), &[1.0, 3.0, 5.0, 7.0, 9.0]);
    assert_eq!(holes(&found), [0, 1, 1, 1, 1]);
    // Six circles around one in a large one: each touches four others.
    let mut flower = vec![circle(0.0, 0.0, 1.0), circle(0.0, 0.0, 3.0)];
    flower.extend((0..6).map(|i| (i as f64 * PI / 3.0).sin_cos()).map(|(sin, cos)| circle(2.0 * cos, 2.0 * sin, 1.0)));
    let between = 3f64.sqrt() - PI / 2.0;
    let outer = (2.0 * PI - 6.0 * between) / 6.0;
    same(&sizes(&flower), &[[between; 6], [outer; 6]].concat().into_iter().chain([PI; 7]).collect::<Vec<_>>());
    // A slot: lines that end where they touch the arcs. Whole circles instead of the arcs: two more areas.
    let sides = [line((0.0, -1.0), (4.0, -1.0)), line((4.0, 1.0), (0.0, 1.0))];
    let ends = [arc((0.0, 0.0), 1.0, PI / 2.0, 1.5 * PI), arc((4.0, 0.0), 1.0, -PI / 2.0, PI / 2.0)];
    same(&sizes(&[&sides[..], &ends].concat()), &[8.0 + PI]);
    same(&sizes(&[&sides[..], &[circle(0.0, 0.0, 1.0), circle(4.0, 0.0, 1.0)]].concat()), &[PI, PI, 8.0 - PI]);
    // A rounded corner that is off by a rounding fault of sines, on a large circle.
    for angle in [0.1, 1.0, 2.0, 3.0, 4.0, 5.0f64] {
        let (sin, cos) = angle.sin_cos();
        let end = (500.0 * cos - 80.0 * sin, 500.0 * sin + 80.0 * cos);
        let curves = [circle(0.0, 0.0, 500.0), line((500.0 * cos, 500.0 * sin), end), line(end, (0.0, 0.0))];
        let turn = 0.16f64.atan();
        same(&sizes(&curves), &[500.0 * 40.0 - 125000.0 * turn, 250000.0 * PI]);
    }
}

#[test]
fn what_lies_on_each_other() {
    // Squares that share their sides, each drawn on its own; then rows of different widths.
    let grid = |step: usize| {
        let squares = (0..6).step_by(step).flat_map(|x| (0..6).map(move |y| (x as f64, y as f64)));
        squares.flat_map(move |(x, y)| rectangle(x, y, step as f64, 1.0)).collect::<Vec<_>>()
    };
    same(&sizes(&grid(1)), &[1.0; 36]);
    same(&sizes(&grid(2)), &[2.0; 18]);
    same(&sizes(&[grid(2), grid(3)].concat()), &[[1.0; 12], [2.0; 12]].concat());
    // The same circle three times, whole and in arcs, each with another beginning.
    let curves = [
        arc((1.0, 2.0), 3.0, 1.0, 1.0 + TAU),
        arc((1.0, 2.0), 3.0, 0.5, 0.5 + TAU),
        arc((1.0, 2.0), 3.0, 0.0, 4.0),
        arc((1.0, 2.0), 3.0, 3.5, TAU + 0.2),
    ];
    let found = areas(&curves);
    same(&[found[0].size], &[9.0 * PI]);
    assert_eq!(found[0].borders, [[(100, curves[0].clone())]]);
    assert_eq!(found.len(), 1);
}

#[test]
fn loose_ends_enclose_nothing() {
    same(&sizes(&[]), &[]);
    same(&sizes(&way(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 1e-4)])), &[]);
    same(&sizes(&[arc((0.0, 0.0), 2.0, 0.0, 6.28)]), &[]);
    // Two circles held together by a line, one of them inside the other, and lines that cross a border.
    let mut curves = vec![circle(0.0, 0.0, 5.0), circle(1.0, 0.0, 1.0), line((2.0, 0.0), (5.0, 0.0))];
    same(&sizes(&curves), &[PI, 24.0 * PI]);
    curves.extend(way(&[(-7.0, 1.0), (-2.0, 1.0), (-3.0, 3.0)]));
    curves.push(line((-3.0, 1.0), (-3.0, -1.0)));
    let found = areas(&curves);
    same(&found.iter().map(|area| area.size).collect::<Vec<_>>(), &[PI, 24.0 * PI]);
    assert_eq!(holes(&found), [0, 1]);
    assert!(found[1].borders.iter().all(|border| border.len() == 1));
    assert!((found[1].centre - Vec2::new(-1.0 / 24.0, 0.0)).length() < 1e-14, "{:?}", found[1].centre);
}

#[test]
fn gaps_and_excess_up_to_the_limit() {
    // Lines that end up to 0.000009 mm before or behind the corner.
    let mut random = Random::new(5);
    for _ in 0..200 {
        let mut near = |x: f64, y: f64| {
            let (sin, cos) = (random.unit() * TAU).sin_cos();
            (x + 4.4e-6 * cos, y + 4.4e-6 * sin)
        };
        let mut curves = Vec::new();
        for (x, y) in [(0.0, 0.0), (3.0, 0.0), (0.0, 2.0), (3.0, 2.0)] {
            for (a, b) in
                [((0.0, 0.0), (3.0, 0.0)), ((3.0, 0.0), (3.0, 2.0)), ((3.0, 2.0), (0.0, 2.0)), ((0.0, 2.0), (0.0, 0.0))]
            {
                curves.push(line(near(x + a.0, y + a.1), near(x + b.0, y + b.1)));
            }
        }
        // Every border is closed all the same, because the lines go on to where they cross.
        let found: Vec<f64> = areas_beyond(&curves, 2e-5, 1e-9).iter().map(|area| area.size).collect();
        assert!(found.len() == 4 && found.iter().all(|size| (size - 6.0).abs() < 1e-4), "{found:?}");
    }
    let open = [line((0.0, 0.0), (3.0, 0.0)), line((3.0, 0.0), (3.0, 3.0)), line((3.0, 3.0), (0.0, 3e-5))];
    same(&sizes(&open), &[]);
}

/// A triangle is an area when a circle wider than 0.00001 mm fits inside, however it is shaped. With ends close to
/// other sides it has to be twice as wide.
#[test]
fn the_smallest_triangles() {
    let mut random = Random::new(8);
    let (mut there, mut spikes, mut exact, mut unsure) = (0, 0, 0, 0);
    for round in 0..3000 {
        // Around a circle, touching it in three points that leave no side open
        let width = TOUCH * if round % 3 == 0 { 0.3 + 0.69 * random.unit() } else { 1.1 + 3.0 * random.unit() };
        let turn = random.unit() * TAU;
        let least = 10f64.powf(-6.0 * random.unit());
        let angles = [0.0, PI - least * (0.1 + 0.8 * random.unit()), PI + least * (0.1 + 0.8 * random.unit())];
        let middle = Vec2::new(20.0 * random.unit(), 20.0 * random.unit());
        let normals = angles.map(|angle| Vec2::new((angle + turn).cos(), (angle + turn).sin()));
        // Two sides cross at half the angle between their normals from both, that far from the middle
        let corner = |a: Vec2, b: Vec2| middle + (a + b) * (width / 2.0 / (1.0 + a.dot(b)));
        let corners = [0, 1, 2].map(|i| corner(normals[i], normals[(i + 1) % 3]));
        let sides = [0, 1, 2].map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            let over = (b - a) * (1.0 / (b - a).length());
            let (a, b) = (a - over * random.unit(), b + over * random.unit());
            line((a.x, a.y), (b.x, b.y))
        });
        // An end that lies nearly on another side counts as lying on it, and the corner may move there
        let ends = |side: &Segment| [side.start_point(), side.end_point()];
        let off = |end: Vec3, side: &Segment| (side.curve.point(side.curve.nearest(end)) - end).length();
        let is_beside =
            |i: usize, j: usize| i != j && ends(&sides[i]).iter().any(|&p| off(p, &sides[j]) < 1.01 * TOUCH);
        let is_exact = !(0..9).any(|k| is_beside(k / 3, k % 3));
        let size = (corners[1] - corners[0]).cross(corners[2] - corners[0]) / 2.0;
        let around: f64 = (0..3).map(|i| (corners[(i + 1) % 3] - corners[i]).length()).sum();
        let found = if is_exact { areas(&sides) } else { enclosed(&(100..).zip(sides).collect::<Vec<_>>()).unwrap() };
        if width < TOUCH {
            assert!(found.is_empty(), "round {round}: {width} wide, {found:?}");
            continue;
        }
        if !is_exact && width < 2.0 * TOUCH && found.is_empty() {
            unsure += 1;
            continue;
        }
        there += 1;
        spikes += usize::from(around > 100.0 * width);
        exact += usize::from(is_exact);
        let off = if is_exact { 1e-13 * around + 1e-9 * size } else { size };
        let fits = found.len() == 1 && (found[0].size - size).abs() < off;
        assert!(fits, "round {round}: {width} wide, {size} large, {found:?}");
    }
    assert!(there + unsure == 2000 && unsure < 50, "{there} {unsure}");
    assert!(spikes > 500 && exact > 500, "{spikes} {exact}");
}

/// Between a corner and the arc that rounds it is an area with two tips, when it is wide enough in its middle.
#[test]
fn what_is_left_of_a_rounded_corner() {
    for (turn, count) in [(0.0216f64, 1), (0.019, 0), (0.5, 1)] {
        let radius = 0.2;
        let reach = radius * (turn / 2.0).tan();
        let (sin, cos) = turn.sin_cos();
        let start = (0.0, -radius);
        let corner = (reach, -radius);
        let end = (reach + reach * cos, -radius + reach * sin);
        let round = arc((0.0, 0.0), radius, -PI / 2.0, -PI / 2.0 + turn);
        let found = areas(&[line(start, corner), line(corner, end), round]);
        // 0.0000117, 0.000009 and 0.0063 mm wide
        assert_eq!(found.len(), count, "{turn}: {found:?}");
        let size = radius * (reach - radius * turn / 2.0);
        assert!(found.iter().all(|area| (area.size - size).abs() < 1e-12), "{turn}: {size} {found:?}");
    }
}

/// Lines across a circle cut it into one more area than there are lines and crossings.
#[test]
fn lines_across_a_circle() {
    let mut random = Random::new(6);
    // With more lines, some of the areas are thinner than the limit.
    for round in 0..45 {
        let mut curves = vec![circle(3.0, -2.0, 10.0)];
        // Their ends are far enough apart.
        let mut angles: Vec<f64> = (0..200).map(|i| (i as f64 + random.unit() / 2.0) * TAU / 200.0).collect();
        for _ in 0..round {
            let [a, b] = [0, 1].map(|_| angles.swap_remove(random.below(angles.len())).sin_cos());
            curves.push(line((3.0 + 10.0 * a.1, -2.0 + 10.0 * a.0), (3.0 + 10.0 * b.1, -2.0 + 10.0 * b.0)));
        }
        let ends: Vec<[Vec2; 2]> =
            curves[1..].iter().map(|l| [l.start_point(), l.end_point()].map(|p| Vec2::new(p.x, p.y))).collect();
        let mut wanted = 1 + ends.len();
        for (i, a) in ends.iter().enumerate() {
            wanted += ends[..i].iter().filter(|b| common::cross_inside(a[0], a[1], b[0], b[1])).count();
        }
        let found = areas(&curves);
        assert_eq!(found.len(), wanted);
        same(&[found.iter().map(|area| area.size).sum()], &[100.0 * PI]);
        let centre = found.iter().fold(Vec2::ZERO, |sum, area| sum + area.centre * area.size) / (100.0 * PI);
        assert!((centre - Vec2::new(3.0, -2.0)).length() < 1e-11);
    }
}

/// Lines and circles on whole numbers: they touch, meet in one point and lie on each other all the time. The same
/// drawing in another order, turned, moved and with the curves reversed has the same areas.
#[test]
fn a_drawing_looks_the_same_from_everywhere() {
    let mut random = Random::new(7);
    let (mut total, mut with_holes) = (0, 0);
    for round in 0..1500 {
        // From crowded to sparse.
        let size = 3 + round % 25;
        let mut curves = if round % 2 == 0 { rectangle(-12.0, -12.0, 60.0, 60.0) } else { Vec::new() };
        for _ in 0..3 + random.below(12) {
            let mut number = |limit: usize| random.below(limit) as f64;
            let (x, y) = (number(size), number(size));
            match random.below(4) {
                0 => curves.push(circle(x, y, 1.0 + random.below(6) as f64 / 2.0)),
                1 => {
                    let start = random.below(4) as f64 * PI / 2.0;
                    let radius = 1.0 + random.below(5) as f64;
                    curves.push(arc((x, y), radius, start, start + (1 + random.below(3)) as f64 * PI / 2.0));
                }
                2 => curves.extend(rectangle(x, y, 1.0 + random.below(7) as f64, 1.0 + random.below(7) as f64)),
                _ => {
                    let end = (random.below(size) as f64, random.below(size) as f64);
                    if end != (x, y) {
                        curves.push(line((x, y), end));
                    }
                }
            }
        }
        let one = areas(&curves);
        total += one.len();
        with_holes += holes(&one).iter().filter(|&&count| count > 0).count();
        let (sin, cos) = (random.unit() * TAU).sin_cos();
        let turned = Frame { origin: flat(40.0, -7.0), x: flat(cos, sin), y: flat(-sin, cos), z: Vec3::Z };
        for i in (1..curves.len()).rev() {
            curves.swap(i, random.below(i + 1));
        }
        for piece in &mut curves {
            let vector = |v: Vec3| turned.vector(v);
            piece.curve = match &piece.curve {
                Curve::Line { origin, direction } => {
                    Curve::Line { origin: turned.point(*origin), direction: vector(*direction) }
                }
                Curve::Circle { frame, radius } => {
                    let Frame { origin, x, y, z } = *frame;
                    let frame = Frame { origin: turned.point(origin), x: vector(x), y: vector(y), z };
                    Curve::Circle { frame, radius: *radius }
                }
                other => other.clone(),
            };
            if random.below(2) == 0 {
                *piece = piece.reversed();
            }
        }
        let other = areas(&curves);
        assert_eq!(one.len(), other.len(), "round {round}: {curves:?}");
        let mut left = other;
        for area in &one {
            let centre = turned.point(flat(area.centre.x, area.centre.y));
            let fits = |other: &Area| {
                (other.size - area.size).abs() < 1e-9 * area.size
                    && (flat(other.centre.x, other.centre.y) - centre).length() < 1e-9
                    && other.borders.len() == area.borders.len()
            };
            let found = left.iter().position(fits);
            left.swap_remove(found.unwrap_or_else(|| panic!("round {round}: {area:?} is not there")));
        }
    }
    assert!(total > 10000 && with_holes > 700, "{total} {with_holes}");
}

#[test]
fn a_plate_with_many_holes() {
    let mut curves = rectangle(0.0, 0.0, 300.0, 300.0);
    curves.extend((0..10000).map(|i| circle(1.5 + 3.0 * (i % 100) as f64, 1.5 + 3.0 * (i / 100) as f64, 1.0)));
    let found = areas(&curves);
    assert_eq!((found.len(), found[10000].borders.len()), (10001, 10001));
    // Equally large areas in the order of their curves.
    assert!((0..10000).all(|i| found[i].borders[0][0].0 == 104 + i as u32));
}

#[test]
fn ellipses_and_splines() {
    let ellipse = |x: f64, major: f64, minor: f64, start: f64, end: f64| {
        let frame = Frame { origin: flat(x, 0.0), ..Frame::WORLD };
        Segment { curve: Curve::Ellipse { frame, major, minor }, start, end }
    };
    // Whole ones come back whole, wherever they begin.
    let curves = [ellipse(0.0, 5.0, 3.0, 1.0, 1.0 + TAU), ellipse(0.5, 2.0, 1.0, -7.0, TAU - 7.0)];
    let found = areas(&curves);
    same(&found.iter().map(|area| area.size).collect::<Vec<_>>(), &[2.0 * PI, 13.0 * PI]);
    assert_eq!(found[0].borders, [[(101, curves[1].clone())]]);
    assert_eq!(found[1].borders, [[(100, curves[0].clone())], [(101, curves[1].reversed())]]);
    assert!((found[1].centre - Vec2::new(-1.0 / 13.0, 0.0)).length() < 1e-14);
    // Halves, and an arc that goes on past the place where the ellipse begins.
    let found = areas(&[ellipse(0.0, 5.0, 3.0, 0.0, TAU), line((3.0, -9.0), (3.0, 9.0))]);
    let share = 0.6f64.acos() - 0.6 * 0.8;
    same(&found.iter().map(|area| area.size / 15.0).collect::<Vec<_>>(), &[share, PI - share]);
    assert_eq!((found[0].borders[0].len(), found[1].borders[0].len()), (2, 2));
    // The same circle as a circle, an ellipse and a spline.
    let round = [circle(0.0, 0.0, 2.0), ellipse(0.0, 2.0, 2.0, 0.5, 0.5 + TAU)];
    let spline = Segment { curve: Curve::Spline(round[0].to_spline().into()), start: 0.0, end: TAU };
    for first in 0..3 {
        let mut curves = vec![round[0].clone(), round[1].clone(), spline.clone()];
        curves.rotate_left(first);
        let found = areas(&curves);
        same(&found.iter().map(|area| area.size).collect::<Vec<_>>(), &[4.0 * PI]);
        assert_eq!(found[0].borders, [[(100, curves[0].clone())]]);
    }
    // A spline that crosses itself: a loop with two loose ends.
    let points = [(0.0, 0.0), (9.0, 6.0), (-3.0, 6.0), (6.0, 0.0)].map(|(x, y)| flat(x, y)).to_vec();
    let knots = [[0.0; 4], [1.0; 4]].concat();
    let spline = geom::Spline { degree: 3, knots, points, weights: Vec::new() };
    let found = areas(&[Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: 1.0 }]);
    let [(100, piece)] = &found[0].borders[0][..] else { panic!("{found:?}") };
    assert!(found.len() == 1 && (piece.start + piece.end - 1.0).abs() < 1e-12);
    // x = 27 t - 63 t² + 42 t³ = 3 there, besides t = 1/2.
    let root = (0.25f64 - 1.0 / 7.0).sqrt();
    assert!(((piece.end - piece.start).abs() - 2.0 * root).abs() < 1e-12, "{piece:?}");
}

/// Two half circles around one centre, written as splines: a strip between them, and what the inner one leaves.
#[test]
fn a_thin_strip_between_splines() {
    // The last one is as wide as the distance in which points count as one: there a finer limit has to decide.
    for gap in [1e-3, 1e-4, 5e-5, 2e-5, TOUCH] {
        let [one, two] = [10.0, 10.0 + gap].map(|radius| {
            let spline = arc((0.0, 0.0), radius, 0.0, PI).to_spline();
            let (start, end) = spline.domain();
            Segment { curve: Curve::Spline(spline.into()), start, end }
        });
        let found = sizes(&[one, two, line((-10.0 - gap, 0.0), (10.0 + gap, 0.0))]);
        let wanted = [PI * gap * (10.0 + gap / 2.0), 50.0 * PI];
        assert!(found.len() == 2 && found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-9), "{gap}: {found:?}");
    }
}

/// In a frame around everything the areas fill the frame. A spline or an ellipse in two pieces, on which others lie,
/// changes nothing.
#[test]
fn areas_between_any_curves_fill_their_frame() {
    let mut random = Random::new(41);
    let (mut total, mut largest) = (0, 0.0f64);
    for round in 0..200 {
        let mut curves = rectangle(-20.0, -20.0, 50.0, 50.0);
        for _ in 0..1 + random.below(6) {
            match random.below(5) {
                0 => curves.push(some_ellipse(&mut random, 10.0)),
                1 => curves.push(circle(10.0 * random.unit(), 10.0 * random.unit(), 0.2 + 5.0 * random.unit())),
                2 => {
                    let [a, b] = [random.point(10.0), random.point(10.0)];
                    curves.push(line((a.x, a.y), (b.x, b.y)));
                }
                _ => curves.push(some_spline(&mut random, 10.0)),
            }
        }
        let one = areas(&curves);
        total += one.len();
        let sum: f64 = one.iter().map(|area| area.size).sum();
        largest = largest.max((sum - 2500.0).abs());
        assert!((sum - 2500.0).abs() < 1e-5, "round {round}: {sum}");
        let mut cut = Vec::new();
        for piece in &curves {
            let middle = piece.start + (piece.end - piece.start) * (0.2 + 0.6 * random.unit());
            cut.push(Segment { end: middle, ..piece.clone() });
            cut.push(Segment { start: middle, ..piece.clone() }.reversed());
            if random.below(3) == 0 {
                cut.push(Segment { curve: Curve::Spline(piece.to_spline().into()), ..piece.clone() });
            }
        }
        let other = areas(&cut);
        let sizes = |areas: &[Area]| areas.iter().map(|area| area.size).collect::<Vec<_>>();
        assert_eq!(one.len(), other.len(), "round {round}: {:?} {:?}", sizes(&one), sizes(&other));
        for (one, other) in one.iter().zip(&other) {
            assert!((one.size - other.size).abs() < 1e-4, "round {round}: {} {}", one.size, other.size);
        }
    }
    assert!(total > 1000, "{total}");
    println!("{total} areas, together off by at most {largest:.0e}");
}

#[test]
fn what_it_cannot_do_is_an_error() {
    let fault = |segment: Segment| enclosed(&[(1, segment)]).unwrap_err().fault;
    let frame = Frame::WORLD;
    let ellipse =
        |minor: f64, end: f64| Segment { curve: Curve::Ellipse { frame, major: 2.0, minor }, start: 0.0, end };
    assert_eq!(fault(ellipse(0.0, 1.0)), Fault::Refused);
    assert_eq!(fault(ellipse(1.0, 7.0)), Fault::Broken);
    assert_eq!(fault(circle(0.0, f64::NAN, 1.0)), Fault::Refused);
    for radius in [0.0, -5.0, 1e-300, 1e-9, f64::NAN, f64::INFINITY] {
        assert_eq!(fault(circle(0.0, 0.0, radius)), Fault::Refused, "{radius}");
    }
    assert_eq!(fault(arc((0.0, 0.0), 1.0, 0.0, 7.0)), Fault::Broken);
    let mut upright = circle(0.0, 0.0, 1.0);
    upright.curve = Curve::Circle { frame: Frame { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, ..frame }, radius: 1.0 };
    assert_eq!(fault(upright), Fault::Refused);
}

/// Drawings with whole numbers, so that much touches or lies on each other, and then the same with every number a little
/// off, as after a calculation. `check` gets the areas of the exact drawing, those of the other one, and how far off it is.
fn with_small_faults(seed: u64, rounds: usize, kinds: usize, check: impl Fn(&[Area], &[Area], f64) -> Option<String>) {
    let mut random = Random::new(seed);
    let mut count = 0;
    for round in 0..rounds {
        let size = 3 + round % 12;
        let mut plan: Vec<(usize, [f64; 4])> = Vec::new();
        for _ in 0..3 + random.below(20) {
            let kind = random.below(kinds);
            let mut number = |limit: usize| random.below(limit) as f64;
            let (x, y) = (number(size), number(size));
            match kind {
                0 => plan.push((0, [x, y, 1.0 + number(6) / 2.0, 0.0])),
                1 => plan.push((1 + number(3) as usize, [x, y, 1.0 + number(5), number(4)])),
                2 => {
                    let (right, top) = (x + 1.0 + number(7), y + 1.0 + number(7));
                    plan.extend([[x, y, right, y], [right, y, right, top]].map(|side| (4, side)));
                    plan.extend([[right, top, x, top], [x, top, x, y]].map(|side| (4, side)));
                }
                // Half an ellipse, and a bow in the font's manner; each a second time as another curve.
                4 => plan.extend([5, 6].map(|kind| (kind, [x, y, 1.0 + number(5), number(4)]))),
                5 => plan.extend([7, 8].map(|kind| (kind, [x, y, 1.0 + number(5), number(4)]))),
                _ => {
                    let end = (number(size), number(size));
                    if end != (x, y) {
                        plan.push((4, [x, y, end.0, end.1]));
                    }
                }
            }
        }
        let spline = |spline: geom::Spline| {
            let (start, end) = spline.domain();
            Segment { curve: Curve::Spline(spline.into()), start, end }
        };
        let mut areas = |fault: f64| {
            let mut near = |x: f64| x + fault * (2.0 * random.unit() - 1.0);
            let curves: Vec<(u32, Segment)> = plan
                .iter()
                .map(|&(kind, [a, b, c, d])| match kind {
                    0 => circle(near(a), near(b), near(c)),
                    4 => line((near(a), near(b)), (near(c), near(d))),
                    5 | 6 => {
                        let frame = Frame { origin: flat(near(a), near(b)), ..Frame::WORLD };
                        let start = d * PI / 2.0;
                        let curve = Curve::Ellipse { frame, major: near(c), minor: near(c / 2.0) };
                        let half = Segment { curve, start, end: start + PI };
                        if kind == 5 { half } else { spline(half.to_spline()) }
                    }
                    7 | 8 => {
                        let corner = [(c, 0.0), (0.0, c), (-c, 0.0), (0.0, -c)][d as usize];
                        let points = [(a, b), (a + corner.0, b + corner.1), (a + c, b + c)];
                        let points = points.map(|(x, y)| flat(near(x), near(y))).to_vec();
                        let bow =
                            geom::Spline { degree: 2, knots: vec![0., 0., 0., 1., 1., 1.], points, weights: vec![] };
                        spline(if kind == 7 { bow } else { bow.raised(3).with_knot(0.4, 1) })
                    }
                    quarters => {
                        let start = d * PI / 2.0;
                        arc((near(a), near(b)), near(c), start, start + quarters as f64 * PI / 2.0)
                    }
                })
                .map(|curve| (0, curve))
                .collect();
            enclosed(&curves).unwrap_or_else(|error| panic!("round {round}, faults of {fault}: {error}"))
        };
        let exact = areas(0.0);
        count += exact.len();
        for fault in [1e-13, 1e-11, 1e-9, 1e-8, 1e-7, 1e-6] {
            if let Some(what) = check(&exact, &areas(fault), fault) {
                panic!("round {round}, faults of {fault}: {what}");
            }
        }
    }
    assert!(count > 16 * rounds, "{count}");
}

#[test]
fn small_faults_change_nothing() {
    with_small_faults(23, 300, 4, |exact, found, fault| {
        let sum = |areas: &[Area]| areas.iter().map(|area| area.size).sum::<f64>();
        let same = exact.len() == found.len() && (sum(exact) - sum(found)).abs() <= 1000.0 * (fault + 1e-12);
        (!same).then(|| format!("{} and {} areas, {} and {}", exact.len(), found.len(), sum(exact), sum(found)))
    });
}

/// Two splines can run so slowly away from each other that a strip begins to count as an area anywhere on a long
/// way. So here only areas that are wider than 0.0001 mm on average have to be found again.
#[test]
fn small_faults_change_no_wide_area() {
    with_small_faults(24, 60, 6, no_wide_area_is_lost);
}

#[test]
#[ignore = "takes some minutes"]
fn small_faults_change_no_wide_area_in_many_drawings() {
    with_small_faults(25, 3000, 6, no_wide_area_is_lost);
}

fn no_wide_area_is_lost(exact: &[Area], found: &[Area], fault: f64) -> Option<String> {
    let length = |area: &Area| area.borders.iter().flatten().map(|(_, piece)| length_of(piece)).sum::<f64>();
    let lost = |some: &[Area], others: &[Area]| {
        some.iter().map(|area| (area.size, area.centre, length(area))).find(|&(size, centre, length)| {
            let same = |other: &Area| {
                (other.size - size).abs() <= (TOUCH + fault) * length
                    && (other.centre - centre).length() * size <= (TOUCH + fault) * length * length
            };
            2.0 * size > 1e-4 * length && !others.iter().any(same)
        })
    };
    lost(exact, found)
        .map(|area| format!("lost: {area:?}"))
        .or_else(|| lost(found, exact).map(|area| format!("new: {area:?}")))
}
