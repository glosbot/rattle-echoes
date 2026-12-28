// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas joined, cut and intersected. Expected sizes were worked out by hand; random loops are checked by counting how
//! often they go around points.

mod common;

use area2d::{Area, Border, common as shared, cut, enclosed, join};
use common::{Random, squares};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

fn line(a: Vec2, b: Vec2) -> Segment {
    let (start, way) = (Vec3::new(a.x, a.y, 0.0), Vec3::new(b.x - a.x, b.y - a.y, 0.0));
    Segment { curve: Curve::Line { origin: start, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn circle(x: f64, y: f64, radius: f64) -> Border {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    vec![(7, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })]
}

/// Through these points and back to the first one; the numbers of the lines from 0 on.
fn outline(points: &[(f64, f64)]) -> Border {
    let points: Vec<Vec2> = points.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    let next = points.iter().cycle().skip(1);
    (0..).zip(points.iter().zip(next).map(|(&a, &b)| line(a, b))).collect()
}

fn rectangle(x: f64, y: f64, width: f64, height: f64) -> Border {
    outline(&[(x, y), (x + width, y), (x + width, y + height), (x, y + height)])
}

fn reversed(border: &Border) -> Border {
    border.iter().rev().map(|(number, segment)| (*number, segment.reversed())).collect()
}

fn borders(areas: Vec<Area>) -> Vec<Border> {
    areas.into_iter().flat_map(|area| area.borders).collect()
}

fn sizes(areas: &Result<Vec<Area>>) -> Vec<f64> {
    areas.as_ref().unwrap().iter().map(|area| area.size).collect()
}

#[track_caller]
fn same(areas: &Result<Vec<Area>>, wanted: &[f64]) {
    let found = sizes(areas);
    let fits = found.len() == wanted.len() && found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-12 * b);
    assert!(fits, "{found:?} instead of {wanted:?}");
}

#[test]
fn two_squares() {
    let (one, other) = ([rectangle(0.0, 0.0, 3.0, 3.0)], [rectangle(2.0, 1.0, 4.0, 1.0)]);
    let both = [one[0].clone(), other[0].clone()];
    same(&join(&both), &[12.0]);
    same(&cut(&one, &other), &[8.0]);
    same(&cut(&other, &one), &[3.0]);
    same(&shared(&one, &other), &[1.0]);
    // The sides keep their numbers and stay whole where the other square only meets them.
    let numbers = |areas: Result<Vec<Area>>| -> Vec<u32> {
        areas.unwrap()[0].borders[0].iter().map(|(number, _)| *number).collect()
    };
    assert_eq!(numbers(join(&both)), [0, 1, 0, 1, 2, 1, 2, 3]);
    assert_eq!(numbers(cut(&one, &other)), [0, 1, 0, 3, 2, 1, 2, 3]);
    // Whichever way they run.
    same(&cut(&[reversed(&one[0])], &other), &[8.0]);
    same(&shared(&one, &[reversed(&other[0])]), &[1.0]);
    // Where one goes around in one way and the other in the other way, there is a hole.
    same(&join(&[one[0].clone(), reversed(&other[0])]), &[3.0, 8.0]);
}

#[test]
fn squares_with_common_sides() {
    let one = [rectangle(0.0, 0.0, 3.0, 3.0)];
    same(&join(&[one[0].clone(), one[0].clone()]), &[9.0]);
    same(&join(&[one[0].clone(), reversed(&one[0])]), &[]);
    same(&cut(&one, &one), &[]);
    same(&cut(&one, &[]), &[9.0]);
    same(&shared(&one, &one), &[9.0]);
    // Side by side, with sides of different lengths.
    let beside = [rectangle(3.0, 1.0, 2.0, 5.0)];
    let joined = join(&[one[0].clone(), beside[0].clone()]);
    same(&joined, &[19.0]);
    assert_eq!(joined.unwrap()[0].borders.len(), 1);
    same(&shared(&one, &beside), &[]);
    same(&cut(&one, &beside), &[9.0]);
    // Only a corner in common.
    same(&join(&[one[0].clone(), rectangle(3.0, 3.0, 1.0, 1.0)]), &[1.0, 9.0]);
    // Cut into two, and to a frame.
    same(&cut(&one, &[rectangle(1.0, -1.0, 1.0, 9.0)]), &[3.0, 3.0]);
    let frame = cut(&one, &[rectangle(1.0, 1.0, 1.0, 1.0)]);
    same(&frame, &[8.0]);
    let frame = borders(frame.unwrap());
    assert_eq!(frame.len(), 2);
    // An island in the hole, and the hole filled up again.
    let island = rectangle(1.25, 1.25, 0.5, 0.5);
    same(&join(&[frame.clone(), vec![island]].concat()), &[0.25, 8.0]);
    let filled = join(&[frame.clone(), vec![rectangle(1.0, 1.0, 1.0, 1.0)]].concat());
    same(&filled, &[9.0]);
    assert_eq!(filled.unwrap()[0].borders, one);
}

#[test]
fn curves() {
    let lens = 2.0 * (PI / 3.0) - 3f64.sqrt() / 2.0;
    let (one, other) = ([circle(0.0, 0.0, 1.0)], [circle(1.0, 0.0, 1.0)]);
    let both = join(&[one[0].clone(), other[0].clone()]);
    same(&both, &[TAU - lens]);
    assert_eq!(both.unwrap()[0].borders[0].len(), 2);
    same(&shared(&one, &other), &[lens]);
    same(&cut(&one, &other), &[PI - lens]);
    // A circle that touches from inside, and one that touches from outside.
    same(&cut(&one, &[circle(0.5, 0.0, 0.5)]), &[0.75 * PI]);
    same(&join(&[one[0].clone(), circle(3.0, 0.0, 2.0)]), &[PI, 4.0 * PI]);
    // A whole circle comes back whole, also as a hole.
    let ring = cut(&[circle(0.0, 0.0, 4.0)], &one).unwrap();
    assert_eq!(ring[0].borders, [circle(0.0, 0.0, 4.0), reversed(&one[0])]);
    // An eight: both of its loops, though they run in different ways.
    let points = [(0.0, 0.0), (4.0, 3.0), (4.0, 0.0), (0.0, 3.0)];
    same(&join(&[outline(&points)]), &[3.0, 3.0]);
    // A star with a middle that is gone around twice.
    let star: Vec<(f64, f64)> = (0..5).map(|i| (TAU * 0.4 * i as f64).sin_cos()).collect();
    assert_eq!(join(&[outline(&star)]).unwrap().len(), 1);
}

#[test]
fn what_is_no_border_is_refused() {
    let mut open = rectangle(0.0, 0.0, 1.0, 1.0);
    open.pop();
    for wrong in [open, Vec::new()] {
        let fault = |areas: Result<Vec<Area>>| areas.unwrap_err().fault;
        assert_eq!(fault(join(&[wrong.clone()])), Fault::Refused);
        assert_eq!(fault(cut(&[circle(0.0, 0.0, 1.0)], &[wrong])), Fault::Refused);
    }
}

/// The largest distance between the end of a piece and the start of the next one.
fn gap(border: &Border) -> f64 {
    let next = border.iter().cycle().skip(1);
    let gaps = border.iter().zip(next).map(|((_, one), (_, next))| (one.end_point() - next.start_point()).length());
    gaps.fold(0.0, f64::max)
}

#[track_caller]
fn all_meet(areas: Result<Vec<Area>>) -> Vec<Area> {
    let areas = areas.unwrap();
    let worst = areas.iter().flat_map(|area| &area.borders).map(gap).fold(0.0, f64::max);
    assert!(worst <= 1e-9, "a gap of {worst}");
    areas
}

/// Small gaps are closed where the curves cross, larger ones are refused.
#[test]
fn borders_with_gaps() {
    let square = |x: f64, gap: f64| {
        let corners = [(x, 0.0), (x + 2.0, 0.0), (x + 2.0, 2.0), (x, 2.0)].map(|(x, y)| Vec2::new(x, y));
        let side = |i: usize| (i as u32, line(corners[i] + Vec2::new(gap, 0.0), corners[(i + 1) % 4]));
        (0..4).map(side).collect::<Border>()
    };
    let close = 4.9e-5;
    let size = |areas: Result<Vec<Area>>| {
        let areas = all_meet(areas);
        assert!(areas.len() == 1 && areas[0].borders.len() == 1);
        areas[0].size
    };
    assert!((size(join(&[square(0.0, close)])) - 4.0).abs() < 4.0 * close);
    assert!((size(join(&[square(0.0, close), square(1.0, close)])) - 6.0).abs() < 6.0 * close);
    assert!((size(shared(&[square(0.0, close)], &[square(1.0, close)])) - 2.0).abs() < 4.0 * close);
    assert_eq!(join(&[square(0.0, 5.1e-5)]).unwrap_err().fault, Fault::Refused);
}

/// Two nearly parallel lines are 0.000011 mm apart where a third one crosses both. All three meet in one place, but the
/// first two only cross 0.07 mm away: the border needs the small piece of the third.
#[test]
fn a_corner_with_a_small_piece() {
    let one = outline(&[
        (4.532803750961509, 1.5220085813432598),
        (2.486614597316951, 0.48035091200816726),
        (4.672451377649311, 1.5934793913572736),
        (0.7146838666526129, 4.423300610293673),
        (0.3822714293232282, 2.623974012136539),
    ]);
    let other = outline(&[
        (2.067870374871731, 4.296241198740419),
        (3.797234991691641, 0.3301290018011055),
        (0.8980451635542414, 2.0554815517305522),
        (1.1526648385252236, 1.8401518436096886),
        (1.4005173652387932, 0.8951213335944763),
        (2.929268467427465, 0.3877046082445845),
    ]);
    let (one, other) = ([one], [other]);
    let sum = |areas: Result<Vec<Area>>| all_meet(areas).iter().map(|area| area.size).sum::<f64>();
    let both = sum(shared(&one, &other));
    assert!((sum(cut(&one, &other)) + both - sum(join(&one))).abs() < 1e-6);
    assert!((sum(cut(&other, &one)) + both - sum(join(&other))).abs() < 1e-6);
}

/// Many squares of a grid that share sides and corners.
#[test]
fn squares_of_a_grid() {
    let mut random = Random::new(3);
    for round in 0..200 {
        let size = 2 + round % 9;
        let mut grids = [0, 1].map(|_| {
            let filled = 0.2 + 0.6 * random.unit();
            let outline = squares(&mut random, size, size, filled, true);
            let point = |&i: &u32| (outline.points[i as usize].x, outline.points[i as usize].y);
            let loops = outline.loops.iter().map(|border| border.iter().map(point).collect::<Vec<_>>());
            let borders: Vec<Border> = loops.map(|points| self::outline(&points)).collect();
            (borders, outline.area())
        });
        let [(one, one_size), (other, other_size)] = &mut grids;
        let sum = |areas: Result<Vec<Area>>| sizes(&areas).iter().sum::<f64>();
        let all = sum(join(&[one.clone(), other.clone()].concat()));
        let shared = sum(shared(one, other));
        assert!((sum(join(one)) - *one_size).abs() < 1e-9);
        assert!((all + shared - *one_size - *other_size).abs() < 1e-9, "round {round}");
        assert!((sum(cut(one, other)) - *one_size + shared).abs() < 1e-9, "round {round}");
    }
}

/// Loops of lines, arcs and splines in any order, that may cross themselves.
fn some_loops(random: &mut Random, size: f64, on_grid: bool, only_lines: bool) -> Vec<Border> {
    (0..1 + random.below(3))
        .map(|_| {
            let mut points: Vec<Vec2> = Vec::new();
            for _ in 0..3 + random.below(6) {
                let p = random.point(size);
                let p = if on_grid { Vec2::new(p.x.floor(), p.y.floor()) } else { p };
                if points.last() != Some(&p) && points.first() != Some(&p) {
                    points.push(p);
                }
            }
            if points.len() < 2 {
                points = vec![Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)];
            }
            let mut border = Vec::new();
            for i in 0..points.len() {
                let (a, b) = (points[i], points[(i + 1) % points.len()]);
                let segment = match if only_lines { 0 } else { random.below(5) } {
                    0 | 1 => line(a, b),
                    2 => {
                        // A half circle to the right.
                        let (middle, half) = ((a + b) / 2.0, (a - b) / 2.0);
                        let x = Vec3::new(half.x, half.y, 0.0).unit().unwrap();
                        let y = Vec3::new(-x.y, x.x, 0.0);
                        let frame = Frame { origin: Vec3::new(middle.x, middle.y, 0.0), x, y, z: Frame::WORLD.z };
                        Segment { curve: Curve::Circle { frame, radius: half.length() }, start: 0.0, end: PI }
                    }
                    degree => {
                        let degree = degree - 1;
                        let mut points = vec![a];
                        points.extend((1..degree).map(|_| random.point(size)));
                        points.push(b);
                        let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
                        let points = points.into_iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect();
                        let spline = Spline { degree, knots, points, weights: Vec::new() };
                        Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: 1.0 }
                    }
                };
                border.push((i as u32, segment));
            }
            border
        })
        .collect()
}

/// Loops as points on the way, for counting. A line has no points in between, other curves 400.
struct Way(Vec<(Vec2, Vec2, bool)>);

impl Way {
    fn new(loops: &[Border]) -> Way {
        let mut steps = Vec::new();
        for (_, segment) in loops.iter().flatten() {
            let is_line = matches!(segment.curve, Curve::Line { .. });
            let count = if is_line { 1 } else { 400 };
            let at = |i: usize| {
                let p = segment.curve.point(segment.start + (segment.end - segment.start) * i as f64 / count as f64);
                Vec2::new(p.x, p.y)
            };
            steps.extend((0..count).map(|i| (at(i), at(i + 1), is_line)));
        }
        Way(steps)
    }

    /// How often the loops go around a point; `None` near a curve.
    fn rounds(&self, p: Vec2) -> Option<i32> {
        let mut turned = 0.0;
        for &(a, b, is_line) in &self.0 {
            let (way, from) = (b - a, p - a);
            let foot = a + way * (from.dot(way) / way.dot(way)).clamp(0.0, 1.0);
            // The curve between two points stays closer to its chord than this.
            if (p - foot).length() < if is_line { 1e-3 } else { 1e-3 + way.length() } {
                return None;
            }
            turned += (a - p).cross(b - p).atan2((a - p).dot(b - p));
        }
        let rounds = (turned / TAU).round();
        assert!((turned / TAU - rounds).abs() < 1e-3);
        Some(rounds as i32)
    }
}

fn check_rules(seed: u64, rounds_of: usize, on_grid: bool, only_lines: bool) {
    let mut random = Random::new(seed);
    let (mut areas, mut points, mut worst) = (0, 0, 0.0f64);
    for round in 0..rounds_of {
        let size = 3.0 + (round % 8) as f64;
        let [one, other] = [0, 1].map(|_| some_loops(&mut random, size, on_grid, only_lines));
        let results = [
            join(&one),
            join(&other),
            shared(&one, &other),
            cut(&one, &other),
            cut(&other, &one),
            // All of one that is not in the other, and the other.
            join(&[borders(cut(&one, &other).unwrap()), borders(join(&other).unwrap())].concat()),
            enclosed(&[&one[..], &other[..]].concat().concat()),
        ];
        let sum = |i: usize| sizes(&results[i]).iter().sum::<f64>();
        for (sum, wanted) in [(sum(3) + sum(2), sum(0)), (sum(4) + sum(2), sum(1)), (sum(5), sum(1) + sum(3))] {
            worst = worst.max((sum - wanted).abs());
            assert!((sum - wanted).abs() < 1e-5 * size, "round {round}: {sum} {wanted}");
        }
        let results = results.map(|areas| areas.unwrap());
        areas += results.iter().map(Vec::len).sum::<usize>();
        for area in results.iter().flatten() {
            let around: Vec<f64> = area
                .borders
                .iter()
                .map(|border| {
                    let gap = gap(border);
                    assert!(gap <= 1e-9, "round {round}: a gap of {gap} in {border:?}");
                    sizes(&join(&[border.clone()])).iter().sum()
                })
                .collect();
            // The outer border without the holes.
            let size = around[0] - around[1..].iter().sum::<f64>();
            assert!((size - area.size).abs() < 1e-5 * area.size.max(1.0), "round {round}: {size} {}", area.size);
        }
        let results = results.map(|areas| Way::new(&borders(areas)));
        let [one, other] = [one, other].map(|loops| Way::new(&loops));
        for _ in 0..10 {
            let p = random.point(size);
            let (Some(a), Some(b)) = (one.rounds(p), other.rounds(p)) else { continue };
            let (a, b) = (a != 0, b != 0);
            points += 1;
            for (i, wanted) in [a, b, a && b, a && !b, b && !a, a || b].into_iter().enumerate() {
                let found = results[i].rounds(p);
                assert!(found.is_none_or(|n| n == wanted as i32), "round {round}, result {i}, {p:?}: {found:?}");
            }
        }
    }
    println!("{areas} areas and {points} points fit, sizes off by at most {worst:.0e}");
}

#[test]
fn random_polygons_keep_the_rules() {
    check_rules(1, 500, false, true);
    check_rules(2, 500, true, true);
}

#[test]
fn random_curves_keep_the_rules() {
    check_rules(3, 30, false, false);
    check_rules(4, 30, true, false);
}

#[test]
#[ignore = "takes some minutes"]
fn many_random_loops_keep_the_rules() {
    check_rules(5, 10000, false, true);
    check_rules(6, 10000, true, true);
    check_rules(7, 2000, false, false);
    check_rules(8, 2000, true, false);
}
