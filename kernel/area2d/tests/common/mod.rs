// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests share: random numbers and outlines, and measures that do not come from the crate itself.
#![allow(dead_code)]

use geom::{Curve, Frame, Segment, Spline};
use num::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;
use std::sync::Arc;

/// The same numbers in every run.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Random {
        Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678_9abc_def1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }

    /// From 0 up to but not including 1.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn point(&mut self, size: f64) -> Vec2 {
        Vec2::new(self.unit() * size, self.unit() * size)
    }
}

/// Points and loops of their numbers, as `triangulate` takes them.
#[derive(Clone, Default)]
pub struct Outline {
    pub points: Vec<Vec2>,
    pub loops: Vec<Vec<u32>>,
}

impl Outline {
    pub fn add(&mut self, points: impl IntoIterator<Item = Vec2>) {
        let first = self.points.len() as u32;
        self.points.extend(points);
        self.loops.push((first..self.points.len() as u32).collect());
    }

    pub fn area(&self) -> f64 {
        let area = |border: &Vec<u32>| area_of(&border.iter().map(|&i| self.points[i as usize]).collect::<Vec<_>>());
        self.loops.iter().map(area).sum()
    }

    pub fn count(&self) -> usize {
        self.loops.iter().map(Vec::len).sum()
    }
}

pub fn circle(centre: Vec2, radius: f64, count: usize, clockwise: bool) -> impl Iterator<Item = Vec2> {
    (0..count).map(move |i| {
        let i = if clockwise { count - i } else { i };
        let (sin, cos) = (std::f64::consts::TAU * i as f64 / count as f64).sin_cos();
        centre + Vec2::new(cos, sin) * radius
    })
}

/// The border of random squares of a grid: holes, islands, many points in one line, squares that touch in a corner.
/// `apart`: loops that meet in a corner have their own point there; otherwise they share its number.
pub fn squares(random: &mut Random, width: usize, height: usize, filled: f64, apart: bool) -> Outline {
    let cells: Vec<bool> = (0..width * height).map(|_| random.unit() < filled).collect();
    let full = |x: isize, y: isize| {
        x >= 0 && y >= 0 && x < width as isize && y < height as isize && cells[y as usize * width + x as usize]
    };
    // Border edges by their start, each with the area to its left.
    let mut edges: HashMap<(isize, isize), Vec<(isize, isize)>> = HashMap::new();
    let mut order = Vec::new();
    for y in 0..height as isize {
        for x in 0..width as isize {
            for (from, to, beside) in [
                ((x, y), (x + 1, y), (x, y - 1)),
                ((x + 1, y), (x + 1, y + 1), (x + 1, y)),
                ((x + 1, y + 1), (x, y + 1), (x, y + 1)),
                ((x, y + 1), (x, y), (x - 1, y)),
            ] {
                if full(x, y) && !full(beside.0, beside.1) {
                    edges.entry(from).or_default().push(to);
                    order.push((from, to));
                }
            }
        }
    }
    let mut outline = Outline::default();
    let mut numbers: HashMap<(isize, isize), u32> = HashMap::new();
    let mut used = HashSet::new();
    for mut edge in order {
        let mut border = Vec::new();
        while used.insert(edge) {
            let (from, to) = edge;
            let known = numbers.get(&from).copied().filter(|_| !apart);
            border.push(known.unwrap_or(outline.points.len() as u32));
            if known.is_none() {
                numbers.insert(from, outline.points.len() as u32);
                outline.points.push(Vec2::new(from.0 as f64, from.1 as f64));
            }
            // Where two squares touch in a corner, turn left: the way stays at the same square.
            let left = (to.0 - (to.1 - from.1), to.1 + (to.0 - from.0));
            let next = &edges[&to];
            edge = (to, if next.contains(&left) { left } else { next[0] });
        }
        if !border.is_empty() {
            outline.loops.push(border);
        }
    }
    outline
}

/// Part of an ellipse or a whole one, somewhere in a square.
pub fn some_ellipse(random: &mut Random, size: f64) -> Segment {
    let (centre, (sin, cos)) = (random.point(size), (random.unit() * TAU).sin_cos());
    let up = if random.below(2) == 0 { 1.0 } else { -1.0 };
    let frame = Frame {
        origin: Vec3::new(centre.x, centre.y, 0.0),
        x: Vec3::new(cos, sin, 0.0),
        y: Vec3::new(-sin * up, cos * up, 0.0),
        z: Vec3::new(0.0, 0.0, up),
    };
    let major = size * (0.05 + 0.5 * random.unit());
    let start = random.unit() * 9.0 - 4.0;
    let end = start + if random.below(2) == 0 { TAU } else { 0.1 + 6.0 * random.unit() };
    Segment { curve: Curve::Ellipse { frame, major, minor: major * (0.05 + 0.95 * random.unit()) }, start, end }
}

/// A spline of a degree from 1 to 5 through a square, with or without weights, or a piece of one.
pub fn some_spline(random: &mut Random, size: f64) -> Segment {
    let degree = 1 + random.below(5);
    let count = degree + 1 + random.below(7);
    let points = (0..count).map(|_| random.point(size)).map(|p| Vec3::new(p.x, p.y, 0.0)).collect();
    let mut knots = vec![0.0; degree + 1];
    while knots.len() < count {
        // A knot may be there several times, up to a kink.
        let (last, times) = (knots[knots.len() - 1], 1 + random.below(degree));
        let next = last + 0.2 + random.unit();
        knots.extend(vec![next; times.min(count - knots.len())]);
    }
    knots.extend(vec![knots[count - 1] + 1.0; degree + 1]);
    let rational = random.below(3) == 0;
    let weights = if rational { (0..count).map(|_| 0.3 + 2.0 * random.unit()).collect() } else { Vec::new() };
    let last = knots[count];
    let (start, end) = if random.below(3) == 0 { (last * 0.3 * random.unit(), last * 0.8) } else { (0.0, last) };
    Segment { curve: Curve::Spline(Arc::new(Spline { degree, knots, points, weights })), start, end }
}

/// The area inside a closed loop of points: positive when it runs counter-clockwise.
pub fn area_of(points: &[Vec2]) -> f64 {
    let Some(&first) = points.first() else { return 0.0 };
    points.windows(2).map(|p| (p[0] - first).cross(p[1] - first)).sum::<f64>() / 2.0
}

/// 1 when c lies left of the way from a to b, -1 when it lies right of it, 0 when it is exactly in line.
pub fn turn(a: Vec2, b: Vec2, c: Vec2) -> i8 {
    num::side_of_line(a, b, c) as i8
}

/// Does p lie on the straight piece from a to b, its ends not counted?
pub fn is_between(p: Vec2, a: Vec2, b: Vec2) -> bool {
    p != a && p != b && turn(a, b, p) == 0 && (a - p).dot(b - p) < 0.0
}

/// Do the straight pieces a b and c d cross in a point that is no end of either?
pub fn cross_inside(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    turn(a, b, c) * turn(a, b, d) < 0 && turn(c, d, a) * turn(c, d, b) < 0
}

/// Adds up a function of the parameter along a curve with Gauss' rule, from one parameter to another.
pub fn along(curve: &Curve, from: f64, to: f64, mut value: impl FnMut(Vec2, Vec2, f64)) {
    let (low, high) = (from.min(to), from.max(to));
    let mut ends = vec![low];
    if let Curve::Spline(spline) = curve {
        ends.extend(spline.knots.iter().filter(|&&k| k > low && k < high));
    }
    ends.push(high);
    let steps = if let Curve::Line { .. } = curve { 1 } else { 64 };
    for pair in ends.windows(2) {
        let half = (pair[1] - pair[0]) / (2 * steps) as f64;
        for i in 0..steps {
            for (place, weight) in [(-0.6f64.sqrt(), 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.6f64.sqrt(), 5.0 / 9.0)] {
                let [p, way, _] = curve.derivatives(pair[0] + half * (2 * i + 1) as f64 + half * place);
                value(Vec2::new(p.x, p.y), Vec2::new(way.x, way.y), weight * half * (to - from).signum());
            }
        }
    }
}

/// The length of a piece of a curve, in millimetres.
pub fn length_of(piece: &Segment) -> f64 {
    let way = (piece.end - piece.start).abs();
    match piece.curve {
        Curve::Line { .. } => way,
        Curve::Circle { radius, .. } => way * radius,
        _ => {
            let mut sum = 0.0;
            along(&piece.curve, piece.start, piece.end, |_, way, share| sum += way.length() * share.abs());
            sum
        }
    }
}

/// The area between a piece of a curve and `about`, and the area times its centre, counted from `about`.
pub fn beside(piece: &Segment, about: Vec2) -> (f64, Vec2) {
    let (mut size, mut first) = (0.0, Vec2::ZERO);
    along(&piece.curve, piece.start, piece.end, |p, way, share| {
        let arm = p - about;
        size += arm.cross(way) * share / 2.0;
        first = first + arm * (arm.cross(way) * share / 3.0);
    });
    (size, first)
}
