// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Circles and ellipses that touch a border in single points: exactly, off by less than the limit, and off by more. The
//! expected sizes follow from radii and widths. Each drawing is turned, moved, and cut into arcs in other places.

mod common;

use area2d::{Border, common as shared, cut, enclosed, join};
use common::Random;
use geom::{Curve, Frame, Segment};
use num::{Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Points up to this far apart count as one, in millimetres.
const TOUCH: f64 = 1e-5;

/// Where a drawing lies: turned by an angle, then moved.
struct Place {
    x: Vec2,
    at: Vec2,
}

impl Place {
    fn point(&self, x: f64, y: f64) -> Vec3 {
        let p = self.at + self.x * x + Vec2::new(-self.x.y, self.x.x) * y;
        Vec3::new(p.x, p.y, 0.0)
    }

    fn line(&self, a: (f64, f64), b: (f64, f64)) -> Segment {
        let start = self.point(a.0, a.1);
        let way = self.point(b.0, b.1) - start;
        Segment { curve: Curve::Line { origin: start, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
    }

    fn frame(&self, x: f64, y: f64) -> Frame {
        let along = Vec3::new(self.x.x, self.x.y, 0.0);
        Frame { origin: self.point(x, y), x: along, y: Vec3::new(-along.y, along.x, 0.0), z: Vec3::new(0.0, 0.0, 1.0) }
    }

    fn arc(&self, (x, y): (f64, f64), radius: f64, start: f64, end: f64) -> Segment {
        Segment { curve: Curve::Circle { frame: self.frame(x, y), radius }, start, end }
    }

    /// Through these points and back to the first one. The first line is cut at the distance `at` from its start.
    fn outline(&self, points: &[(f64, f64)], at: Option<f64>) -> Vec<Segment> {
        let mut points = points.to_vec();
        if let Some(at) = at {
            let ((a, b), (c, d)) = (points[0], points[1]);
            let part = at / (c - a).hypot(d - b);
            points.insert(1, (a + (c - a) * part, b + (d - b) * part));
        }
        let next = points.iter().cycle().skip(1);
        points.iter().zip(next).map(|(&a, &b)| self.line(a, b)).collect()
    }
}

/// An outline, something round that touches it, and the sizes of all areas.
struct Drawing {
    outline: Vec<Segment>,
    round: Vec<Segment>,
    /// The size of the outline without the round thing, that of the round thing, and whether this lies inside.
    whole: f64,
    disk: f64,
    is_inside: bool,
    /// While they touch, while they are apart, and while the round thing reaches beyond the border.
    touching: Vec<f64>,
    apart: Vec<f64>,
    beyond: Vec<f64>,
    /// By how much the sizes that hold up to four slivers may be off, as `sliver` leaves out what is smaller still.
    rough: f64,
    /// Does a curve end beside the place where they touch or cross, and still within the limit of the other one? Then it
    /// meets the other one in its end as well, and what lies between the two places counts as shared by both.
    is_near: bool,
}

/// What two curves that touch have between them when one is pushed over the other by `depth`; `bend` is the
/// difference of their curvatures.
fn sliver(depth: f64, bend: f64) -> f64 {
    let depth = depth.max(0.0);
    4.0 / 3.0 * depth * (2.0 * depth / bend).sqrt()
}

const KINDS: usize = 9;

/// `depth`: how far the round thing reaches beyond the border, negative when it does not reach it.
fn drawing(kind: usize, depth: f64, random: &mut Random) -> Drawing {
    let (sin, cos) = (random.unit() * TAU).sin_cos();
    let away = [0.0, 10.0, 300.0][random.below(3)];
    let place = Place { x: Vec2::new(cos, sin), at: random.point(away) };
    let scale = [0.3, 1.0, 10.0, 60.0][random.below(4)];
    let r = scale * (0.5 + 0.5 * random.unit());
    let large = r * (1.1 + 3.0 * random.unit());
    let (width, height) = (2.0 * large + scale, 2.0 * large + scale * random.unit());
    let x = large + scale * random.unit();
    let (radius, half) = (r + depth, FRAC_PI_2);
    let split = (random.below(3) == 0).then_some(x);
    let first = random.unit() * TAU;
    let mut ellipse = None;
    // The outline, the round thing's centre, the angle at which it touches, the size of the outline.
    let (outline, centre, contact, whole, is_inside) = match kind {
        // In or beside a circle.
        0 => (vec![place.arc((0.0, 0.0), large, first, first + TAU)], (large - r, 0.0), 0.0, PI * large * large, true),
        1 => (vec![place.arc((0.0, 0.0), large, first, first + TAU)], (large + r, 0.0), PI, PI * large * large, false),
        // In or beside a rectangle.
        2 | 3 => {
            let outline = place.outline(&[(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)], split);
            let (y, contact) = if kind == 2 { (r, -half) } else { (-r, half) };
            (outline, (x, y), contact, width * height, kind == 2)
        }
        // Between two sides, and between four.
        4 | 5 => {
            let (width, x) = if kind == 4 { (width, x) } else { (2.0 * r, r) };
            let points = [(0.0, 0.0), (width, 0.0), (width, 2.0 * r), (0.0, 2.0 * r)];
            (place.outline(&points, split.map(|_| x)), (x, r), -half, width * 2.0 * r, true)
        }
        // Where a side ends and a rounded corner begins.
        6 => {
            let mut points = vec![(0.0, height), (0.0, large), (large, 0.0), (width, 0.0), (width, height)];
            let mut outline = place.outline(&points, None);
            outline[1] = place.arc((large, large), large, PI, 1.5 * PI);
            points.clear();
            (outline, (r, large), PI, width * height - (1.0 - PI / 4.0) * large * large, true)
        }
        // In the round end of a slot, as large as this end.
        7 => {
            let mut outline = place.outline(&[(0.0, -r), (width, -r), (width, r), (0.0, r)], None);
            outline[1] = place.arc((width, 0.0), r, -half, half);
            outline[3] = place.arc((0.0, 0.0), r, half, 3.0 * half);
            (outline, (0.0, 0.0), -half, 2.0 * r * width + PI * r * r, true)
        }
        // An ellipse in a circle: it touches this with both ends.
        _ => {
            ellipse = Some(r * (0.3 + 0.6 * random.unit()));
            (vec![place.arc((0.0, 0.0), r, first, first + TAU)], (0.0, 0.0), 0.0, PI * r * r, true)
        }
    };
    // The curves lie closer than the limit to each other up to this far from where they touch.
    let bend = match kind {
        0 | 6 => 1.0 / r - 1.0 / large,
        1 => 1.0 / r + 1.0 / large,
        8 => r / ellipse.unwrap_or(r).powi(2) - 1.0 / r,
        _ => 1.0 / r,
    };
    let near = (2.0 * TOUCH / bend).sqrt();
    // The round thing in one, two or three pieces. It may begin where it touches, or right beside.
    let start = match random.below(4) {
        0 | 1 => contact,
        2 => contact + 3.0 * near / ellipse.unwrap_or(r) * (random.unit() - 0.5),
        _ => random.unit() * TAU,
    };
    let mut ends = vec![start, start + TAU];
    ends.extend((0..random.below(3)).map(|_| start + 0.3 + 5.6 * random.unit()));
    ends.sort_by(f64::total_cmp);
    let curve = match ellipse {
        Some(minor) => Curve::Ellipse { frame: place.frame(centre.0, centre.1), major: radius, minor },
        None => Curve::Circle { frame: place.frame(centre.0, centre.1), radius },
    };
    let round: Vec<Segment> =
        ends.windows(2).map(|pair| Segment { curve: curve.clone(), start: pair[0], end: pair[1] }).collect();

    let disk = PI * radius * ellipse.unwrap_or(radius);
    let rest = whole - disk;
    let one = match kind {
        6 => (sliver(depth, bend) + sliver(depth, 1.0 / r)) / 2.0,
        7 => sliver(depth, bend) + FRAC_PI_2 * depth * (radius + r),
        _ => sliver(depth, bend),
    };
    let contacts: &[f64] = match kind {
        4 => &[-half, half],
        5 => &[0.0, half, PI, -half],
        7 => &[-half, half],
        8 => &[0.0, PI],
        _ => &[contact],
    };
    let contacts: Vec<Vec3> = contacts.iter().map(|&t| curve.point(t)).collect();
    let is_near = outline.iter().chain(&round).flat_map(|curve| [curve.start_point(), curve.end_point()]).any(|end| {
        let least = contacts.iter().map(|&at| (end - at).length()).fold(f64::INFINITY, f64::min);
        least > 2.0 * depth.abs() + 1e-9 && least < 2.0 * (2.0 * (TOUCH + depth.max(0.0)) / bend).sqrt()
    });
    let left = x * 2.0 * r - disk / 2.0;
    let (touching, beyond) = match kind {
        1 | 3 => (vec![disk, whole], vec![one, disk - one, whole - one]),
        4 => (vec![disk, left, rest - left], vec![one, one, disk - 2.0 * one, left + one, rest - left + one]),
        5 => {
            let (corner, all) = (rest / 4.0, 4.0 * one);
            (vec![corner, corner, corner, corner, disk], {
                let corner = corner + one;
                vec![one, one, one, one, corner, corner, corner, corner, disk - all]
            })
        }
        8 => {
            let moon = rest / 2.0;
            (vec![moon, moon, disk], vec![one, one, moon + one, moon + one, disk - 2.0 * one])
        }
        _ => (vec![disk, rest], vec![one, disk - one, rest + one]),
    };
    let apart = if is_inside { vec![disk, rest] } else { vec![disk, whole] };
    Drawing {
        outline,
        round,
        whole,
        disk,
        is_inside,
        touching,
        apart,
        beyond,
        rough: 4.0 * one * depth.max(0.0) * 5.0 / r,
        is_near,
    }
}

/// Compares sizes in any order.
#[track_caller]
fn same(mut found: Vec<f64>, wanted: &[f64], fault: f64, what: &str) {
    let mut wanted = wanted.to_vec();
    found.sort_by(f64::total_cmp);
    wanted.sort_by(f64::total_cmp);
    let fits = found.len() == wanted.len() && found.iter().zip(&wanted).all(|(a, b)| (a - b).abs() <= fault);
    assert!(fits, "{what}: {found:?} instead of {wanted:?}");
}

/// All areas of one drawing, with its curves in any order and direction.
fn sizes(drawing: &Drawing, random: &mut Random) -> Vec<f64> {
    let mut curves: Vec<Segment> = drawing.outline.iter().chain(&drawing.round).cloned().collect();
    for i in (1..curves.len()).rev() {
        curves.swap(i, random.below(i + 1));
    }
    let curves: Vec<(u32, Segment)> =
        (0..).zip(curves).map(|(i, curve)| (i, if random.below(2) == 0 { curve } else { curve.reversed() })).collect();
    enclosed(&curves).unwrap().iter().map(|area| area.size).collect()
}

fn around(drawing: &Drawing) -> f64 {
    let way = |segment: &Segment| match &segment.curve {
        Curve::Circle { radius, .. } | Curve::Ellipse { major: radius, .. } => (segment.end - segment.start) * radius,
        _ => segment.end - segment.start,
    };
    drawing.outline.iter().chain(&drawing.round).map(way).sum()
}

#[test]
fn round_things_that_touch_a_border() {
    let mut random = Random::new(77);
    for round in 0..300 {
        for kind in 0..KINDS {
            let off = [0.0, 0.0, 1e-13, 1e-10, 1e-7, 3e-6, 9e-6][random.below(7)];
            let depth = if random.below(2) == 0 { off } else { -off };
            let drawing = drawing(kind, depth, &mut random);
            let what = format!("round {round}, kind {kind}, {depth} mm beyond");
            let fault = (off + 1e-12 + if drawing.is_near { TOUCH } else { 0.0 }) * around(&drawing);
            same(sizes(&drawing, &mut random), &drawing.touching, fault, &what);

            // The same areas joined, cut and shared.
            let border = |curves: &[Segment]| -> Vec<Border> { vec![(0..).zip(curves.iter().cloned()).collect()] };
            let (outline, round) = (border(&drawing.outline), border(&drawing.round));
            let listed = |areas: num::Result<Vec<area2d::Area>>| -> Vec<f64> {
                areas.unwrap().iter().map(|area| area.size).collect()
            };
            let both = [outline.clone(), round.clone()].concat();
            let Drawing { whole, disk, .. } = drawing;
            let mut left = drawing.touching.clone();
            left.remove(left.iter().position(|&size| size == disk).unwrap());
            let (all, common) = if drawing.is_inside { (vec![whole], vec![disk]) } else { (vec![disk, whole], vec![]) };
            // Outside of each other they stay apart when they share a point, and not when they share a piece.
            let joined = listed(join(&both));
            if !(drawing.is_near && !drawing.is_inside && joined.len() == 1) {
                same(joined, &all, fault, &format!("{what}, joined"));
            }
            same(listed(cut(&outline, &round)), &left, fault, &format!("{what}, cut"));
            same(listed(shared(&outline, &round)), &common, fault, &format!("{what}, shared"));
        }
    }
}

#[test]
fn round_things_that_nearly_touch_a_border() {
    let mut random = Random::new(78);
    for round in 0..300 {
        for kind in 0..KINDS {
            // From the limit of what is wide enough for an area on.
            let off = TOUCH * [2.1, 3.0, 10.0, 100.0][random.below(4)];
            let apart = drawing(kind, -off, &mut random);
            let what = format!("round {round}, kind {kind}, {off} mm");
            same(sizes(&apart, &mut random), &apart.apart, 1e-12 * around(&apart), &format!("{what} apart"));
            let beyond = drawing(kind, off, &mut random);
            let fault = (1e-12 + if beyond.is_near { TOUCH } else { 0.0 }) * around(&beyond) + beyond.rough;
            same(sizes(&beyond, &mut random), &beyond.beyond, fault, &format!("{what} beyond"));
        }
    }
}
