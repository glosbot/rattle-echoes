// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of spline curves and surfaces: box, length, area, nearest points, moving and facets.

mod patch;

use geom::{Curve, DISTANCE, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Fault, Matrix, Vec3};
use patch::{Piece, check};
use std::cell::Cell;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

struct Random(u64);

impl Random {
    fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn chance(&mut self, share: f64) -> bool {
        self.between(0.0, 1.0) < share
    }

    fn vector(&mut self, size: f64) -> Vec3 {
        Vec3::new(self.between(-size, size), self.between(-size, size), self.between(-size, size))
    }

    fn frame(&mut self) -> Frame {
        Frame::new(self.vector(50.0), self.vector(1.0), self.vector(1.0)).unwrap()
    }

    /// Moves and turns; every other one is a mirror. With the factor by which lengths grow.
    fn matrix(&mut self, number: usize) -> (Matrix, f64) {
        let (frame, scale) = (self.frame(), if number % 3 == 0 { 1.0 } else { self.between(0.2, 3.0) });
        let side = if number % 2 == 0 { 1.0 } else { -1.0 };
        let [x, y, z] = [frame.x, frame.y, frame.z * side].map(|axis| axis * scale);
        (Matrix { x, y, z, origin: frame.origin }, scale)
    }

    /// A wavy line along x with steps of about `size`, in the plane z = 0.
    fn wave(&mut self, size: f64) -> Spline {
        let count = self.between(2.0, 7.0) as usize;
        let points: Vec<Vec3> =
            (0..count).map(|i| Vec3::new(size * i as f64, self.between(-0.3, 0.3) * size, 0.0)).collect();
        Spline::through(&points, None, None).unwrap()
    }

    /// A closed line around the origin, about `size` away.
    fn ring(&mut self, size: f64) -> Spline {
        let points = [0, 1, 2, 3, 4, 5].map(|i| {
            let (sin, cos) = (i as f64 * TAU / 6.0).sin_cos();
            Vec3::new(cos, sin, 0.0) * (size * self.between(0.8, 1.2))
        });
        Spline::through_closed(&points).unwrap()
    }

    /// A part of a range, or all of it.
    fn window(&mut self, (first, last): (f64, f64)) -> (f64, f64) {
        if self.chance(0.4) {
            return (first, last);
        }
        let from = self.between(0.0, 0.9);
        let to = if self.chance(0.3) { 1.0 } else { self.between(from + 0.05, 1.0) };
        (first + (last - first) * from, first + (last - first) * to)
    }

    fn extra(&mut self, range: (f64, f64)) -> Vec<f64> {
        let count = self.between(-3.0, 3.0).max(0.0) as usize;
        (0..count).map(|_| self.between(range.0, range.1)).collect()
    }

    fn surface(&mut self, number: usize) -> SplineSurface {
        let size = 10f64.powf(self.between(-0.7, 1.3));
        let shifted = |curve: &Spline, way: Vec3, scale: f64| {
            let points = curve.points.iter().map(|p| *p * scale + way).collect();
            Spline { points, ..curve.clone() }
        };
        let surface = match number % 8 {
            0 => {
                let curve = if self.chance(0.5) { self.wave(size) } else { self.ring(size) };
                SplineSurface::extruded(&curve, Vec3::Z * self.between(0.05, 30.0) + Vec3::X)
            }
            // Between two or more waves, straight or smooth.
            1 | 2 => {
                let count = self.between(2.0, 5.0) as usize;
                let curves: Vec<Spline> = (0..count)
                    .map(|i| {
                        let wave = self.wave(size);
                        shifted(&wave, Vec3::Z * (i as f64 * 2.0 * size) + self.vector(0.2 * size), 1.0)
                    })
                    .collect();
                SplineSurface::through(&curves, number % 8 == 1, None, None).unwrap()
            }
            // A tube, sometimes one that comes back to its beginning.
            3 | 4 => {
                let ring = self.ring(size);
                let count = 4;
                let curves: Vec<Spline> = (0..count)
                    .map(|i| {
                        let scale = self.between(0.7, 1.3);
                        if number % 8 == 3 {
                            return shifted(&ring, Vec3::Z * (i as f64 * 2.0 * size), scale);
                        }
                        let (sin, cos) = (i as f64 * TAU / count as f64).sin_cos();
                        let stand = |p: &Vec3| {
                            let out = 4.0 * size + p.x * scale;
                            Vec3::new(out * cos, out * sin, p.y * scale)
                        };
                        Spline { points: ring.points.iter().map(stand).collect(), ..ring.clone() }
                    })
                    .collect();
                if number % 8 == 3 {
                    SplineSurface::through(&curves, false, None, None).unwrap()
                } else {
                    SplineSurface::through_closed(&curves).unwrap()
                }
            }
            // Something turned around z; it can begin on the axis.
            5 | 6 => {
                let wave = self.wave(size);
                let begin = if number % 8 == 5 { 0.0 } else { size * self.between(0.5, 3.0) };
                let points = wave.points.iter().map(|p| Vec3::new(p.x + begin, 0.0, p.y - wave.points[0].y)).collect();
                let to = if self.chance(0.4) { TAU } else { self.between(0.3, 6.0) };
                SplineSurface::revolved(&Spline { points, ..wave }, &Frame::WORLD, 0.0, to)
            }
            _ => {
                let mut corner = |x: f64, y: f64| Vec3::new(x * size, y * size, 0.0) + self.vector(0.3 * size);
                SplineSurface {
                    degree_u: 1,
                    degree_v: 1,
                    knots_u: vec![0.0, 0.0, 1.0, 1.0],
                    knots_v: vec![0.0, 0.0, 1.0, 1.0],
                    points: vec![corner(0.0, 0.0), corner(0.0, 1.0), corner(1.0, 0.0), corner(1.0, 1.0)],
                    weights: Vec::new(),
                }
            }
        };
        let frame = self.frame();
        let surface = surface.moved(&Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin });
        match self.between(0.0, 4.0) as u32 {
            0 => surface,
            1 => surface.swapped(),
            2 => surface.reversed_u(),
            _ => surface.swapped().reversed_v(),
        }
    }
}

fn spline(surface: &SplineSurface) -> Surface {
    Surface::Spline(Arc::new(surface.clone()))
}

fn grid(count: usize) -> impl Iterator<Item = (f64, f64)> {
    (0..=count).flat_map(move |i| (0..=count).map(move |j| (i as f64 / count as f64, j as f64 / count as f64)))
}

fn at(range: (f64, f64), share: f64) -> f64 {
    range.0 + (range.1 - range.0) * share
}

/// Circles, and a surface of each kind that they and lines make when they turn, as the simple thing and as a spline.
#[test]
fn round_things_measure_the_same_as_splines() {
    let mut random = Random(1);
    for number in 0..200 {
        let (frame, radius) = (random.frame(), 10f64.powf(random.between(-1.0, 1.5)));
        // A whole quarter begins and ends at a knot, where both have the same parameter.
        let arc =
            Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: FRAC_PI_2 * (1 + number % 4) as f64 };
        let whole = arc.to_spline();
        let (first, last) = whole.domain();
        let curve = Curve::Spline(Arc::new(whole));
        let part =
            Segment { curve: curve.clone(), start: random.between(first, last), end: random.between(first, last) };
        let angle = |t: f64| arc.nearest(part.curve.point(t));
        let exact = Segment { start: angle(part.start), end: angle(part.end), ..arc.clone() };
        assert!((part.length() - exact.length()).abs() < 1e-9 * radius, "{} {}", part.length(), exact.length());
        let (ours, theirs) = (part.bounds(), exact.bounds());
        assert!((ours.0 - theirs.0).length() + (ours.1 - theirs.1).length() < 1e-7);
        let p = frame.origin + random.vector(2.0 * radius);
        let away = |segment: &Segment| (segment.curve.point(segment.nearest(p)) - p).length();
        assert!((away(&part) - away(&exact)).abs() < 1e-9 * radius);

        let axis = random.frame();
        let turn = (0.0, FRAC_PI_2 * (1 + number % 4) as f64);
        let (major, minor) = (random.between(3.0, 9.0), random.between(0.2, 2.9));
        let (surface, v) = match number % 4 {
            0 => (Surface::Cylinder { frame: axis, radius: minor }, (-1.0, 5.0)),
            1 => (Surface::Cone { frame: axis, radius: major, half_angle: 0.4 }, (-2.0, 5.0)),
            2 => (Surface::Sphere { frame: axis, radius: minor }, (-FRAC_PI_2, 0.0)),
            _ => (Surface::Torus { frame: axis, major, minor }, (0.0, PI)),
        };
        let line = surface.line_at_u(0.0, v).to_spline();
        let turned = spline(&SplineSurface::revolved(&line, &axis, turn.0, turn.1));
        let Surface::Spline(net) = &turned else { unreachable!() };
        let (u, w) = (net.domain_u(), net.domain_v());
        let (area, exact) = (turned.area(u, w), surface.area(turn, v));
        assert!((area - exact).abs() < 1e-9 * exact, "{area} {exact}");
        let (ours, theirs) = (turned.bounds(u, w), surface.bounds(turn, v));
        assert!((ours.0 - theirs.0).length() + (ours.1 - theirs.1).length() < 5e-6, "{ours:?} {theirs:?}");
        assert!(turned.normal(at(u, 0.3), at(w, 0.4)).is_some());
        assert_eq!(surface.line_at_v(v.0, turn).is_none(), turned.line_at_v(w.0, u).is_none());
    }
}

#[test]
fn boxes_lengths_and_lines_of_pieces() {
    let mut random = Random(2);
    for number in 0..300 {
        let net = random.surface(number);
        let surface = spline(&net);
        let (mut u, v) = (random.window(net.domain_u()), random.window(net.domain_v()));
        if number % 5 == 0 {
            u = (u.1, u.0);
        }
        let (low, high) = surface.bounds(u, v);
        let (mut least, mut most) = (surface.point(u.0, v.0), surface.point(u.0, v.0));
        for (s, t) in grid(40) {
            let p = surface.point(at(u, s), at(v, t));
            least = Vec3::new(least.x.min(p.x), least.y.min(p.y), least.z.min(p.z));
            most = Vec3::new(most.x.max(p.x), most.y.max(p.y), most.z.max(p.z));
        }
        // The samples lie inside, and with this many of them the box is not much larger.
        let size = (most - least).length();
        for (a, b) in [(low.x, least.x), (low.y, least.y), (low.z, least.z)] {
            assert!(a <= b + 1e-6 && a > b - 0.01 * size, "{number}: {a} {b}");
        }
        for (a, b) in [(high.x, most.x), (high.y, most.y), (high.z, most.z)] {
            assert!(a >= b - 1e-6 && a < b + 0.01 * size, "{number}: {a} {b}");
        }
        for share in [0.0, 0.37, 1.0] {
            let (one, two) = (surface.line_at_u(at(u, share), v), surface.line_at_v(at(v, share), u));
            for line in [Some(one.clone()), two.clone()].into_iter().flatten() {
                // With the knots, because there can be kinks.
                let Curve::Spline(curve) = &line.curve else { unreachable!() };
                let (from, to) = (line.start.min(line.end), line.start.max(line.end));
                let mut places: Vec<f64> = (0..=2000).map(|i| at((from, to), i as f64 / 2000.0)).collect();
                places.extend(curve.knots.iter().filter(|knot| from < **knot && **knot < to));
                places.sort_by(f64::total_cmp);
                let points: Vec<Vec3> = places.iter().map(|t| curve.point(*t)).collect();
                let length: f64 = points.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum();
                assert!(line.length() >= length - 1e-9 && line.length() < length * 1.0001 + 1e-9, "{number}");
                let p = points[700] + random.vector(0.2 * size);
                let nearest = line.nearest(p);
                assert!((from..=to).contains(&nearest));
                let away = (line.curve.point(nearest) - p).length();
                let sampled = points.iter().map(|q| (*q - p).length()).fold(f64::INFINITY, f64::min);
                assert!(away <= sampled + 1e-9 && away > sampled - 1e-3 * size, "{number}: {away} {sampled}");
            }
            for part in [0.0, 0.2, 1.0] {
                let on = |line: &Segment| line.curve.point(at((line.start, line.end), part));
                assert!((on(&one) - surface.point(at(u, share), at(v, part))).length() < 1e-10);
                let expected = surface.point(at(u, part), at(v, share));
                let found = two.as_ref().map_or(surface.point(u.0, at(v, share)), on);
                assert!((found - expected).length() < 1e-6);
            }
        }
        let point = Segment { end: 0.2, start: 0.2, ..surface.line_at_u(u.0, net.domain_v()) };
        assert_eq!((point.length(), point.nearest(Vec3::ZERO)), (0.0, 0.2));
        assert_eq!(point.bounds().0, point.start_point());
        let line = surface.line_at_u(u.0, v).bounds();
        let flat = surface.bounds((u.0, u.0), v);
        assert!((line.0 - flat.0).length() + (line.1 - flat.1).length() < 1e-12);
    }
}

#[test]
fn moved_splines_have_moved_points_and_normals() {
    let mut random = Random(3);
    for number in 0..400 {
        let net = random.surface(number / 2);
        let (surface, (matrix, scale)) = (spline(&net), random.matrix(number));
        let moved = surface.moved(&matrix).unwrap();
        let (u, v) = (net.domain_u(), net.domain_v());
        for (s, t) in grid(6) {
            let (a, b) = (at(u, s), at(v, t));
            // In a mirror u runs the other way.
            let there = if number % 2 == 0 { a } else { u.0 + u.1 - a };
            assert!((moved.point(there, b) - matrix.point(surface.point(a, b))).length() < 1e-9);
            // Not on a border or a kink, where the piece on one side of it answers.
            let (a, b) = (at(u, 0.05 + 0.87 * s), at(v, 0.05 + 0.87 * t));
            let there = if number % 2 == 0 { a } else { u.0 + u.1 - a };
            let normal = matrix.vector(surface.normal(a, b).unwrap()) / scale;
            assert!((moved.normal(there, b).unwrap() - normal).length() < 1e-6, "{number}");
        }
        assert!((moved.area(u, v) / surface.area(u, v) / (scale * scale) - 1.0).abs() < 1e-8);
        let line = surface.line_at_u(at(u, 0.3), random.window(v));
        let other = line.moved(&matrix).unwrap();
        assert!((other.start_point() - matrix.point(line.start_point())).length() < 1e-9);
        assert!((other.end_point() - matrix.point(line.end_point())).length() < 1e-9);
        assert!((other.length() / line.length() / scale - 1.0).abs() < 1e-8);
        let stretched = Matrix { x: matrix.x * 1.1, ..matrix };
        assert!(surface.moved(&stretched).is_none() && line.moved(&stretched).is_none());
    }
}

#[test]
fn edges_of_splines_depend_on_the_curve_alone() {
    let mut random = Random(4);
    for number in 0..500 {
        let size = 10f64.powf(random.between(-1.0, 1.5));
        let curve = if number % 3 == 0 { random.ring(size) } else { random.wave(size) };
        let (start, end) = random.window(curve.domain());
        let extra = random.extra((start, end));
        let piece = Segment { curve: Curve::Spline(Arc::new(curve.clone())), start, end };
        let stops = piece.facets(DISTANCE, &extra).unwrap();
        assert_eq!((stops[0], stops[stops.len() - 1]), (start, end));
        for pair in stops.windows(2) {
            assert!(pair[0] < pair[1]);
            let step = Segment { start: pair[0], end: pair[1], ..piece.clone() };
            let (from, to) = (step.start_point(), step.end_point());
            for i in 1..8 {
                let p = step.curve.point(at((pair[0], pair[1]), i as f64 / 8.0));
                let share = (p - from).dot(to - from) / (to - from).dot(to - from);
                assert!((from + (to - from) * share - p).length() <= DISTANCE / 2.0, "{number}");
            }
        }
        assert!(extra.iter().all(|t| stops.iter().any(|stop| (stop - t).abs() < 1e-5)), "{number}");
        let mut backwards = piece.reversed().facets(DISTANCE, &extra).unwrap();
        backwards.reverse();
        assert_eq!(backwards, stops);
        // Inside, a piece has the points of the whole curve, and finer ones contain them.
        let whole =
            Segment { start: curve.domain().0, end: curve.domain().1, ..piece.clone() }.facets(DISTANCE, &[]).unwrap();
        let fine = piece.facets(DISTANCE / 9.0, &[]).unwrap();
        for t in whole.iter().filter(|t| start < **t && **t < end) {
            let beside = |stop: &f64| (stop - t).abs() < 1e-5;
            assert!(stops.contains(t) || stops.iter().any(beside), "{number}");
            assert!(fine.contains(t) || (t - start).abs().min((t - end).abs()) < 1e-5, "{number}");
        }
        assert!(stops.iter().all(|t| whole.contains(t) || extra.contains(t) || *t == start || *t == end));
    }
}

#[test]
fn spline_pieces_have_no_gaps_and_stay_close() {
    check_pieces(5, 48, |_| true);
}

#[test]
#[ignore = "takes minutes unless it is compiled with --release"]
fn many_spline_pieces_have_no_gaps_and_stay_close() {
    check_pieces(6, 4000, |_| true);
}

#[test]
fn spline_pieces_with_a_line_near_a_side_or_a_twist_do_not_fold() {
    // All of them did once.
    let numbers = [1174, 1225, 1374, 1772, 2058, 2074, 2324, 2401, 2457, 2656, 2961, 3106, 3417, 3638, 3678];
    check_pieces(6, 4000, |number| numbers.contains(&number));
}

#[test]
fn a_side_where_the_surface_turns_by_more_than_a_right_angle_has_no_fold() {
    // The surface of this piece turns by 102° between two points of one side.
    check_pieces(6, 4000, |number| number == 1394);
}

#[test]
fn a_triangle_that_only_a_point_inside_brings_near_enough() {
    // One triangle lay 3 % farther away than allowed: neither another diagonal nor the middle of a side helped.
    check_pieces(8, 4000, |number| number == 3793);
}

#[test]
fn a_point_beside_a_side_that_turns_by_more_than_a_right_angle_moves() {
    // Between two points of one side the surface turns by 118°, and the triangle on them stood at 90.5° to it. A new
    // point does not help: the one that stands badly has to move.
    check_pieces(9, 4000, |number| number == 282);
}

#[test]
fn a_piece_that_another_part_of_the_surface_goes_through_is_judged_by_itself() {
    // The surface goes through itself: the nearest place to one triangle, 0.02 mm away, lies outside of the piece.
    check_pieces(10, 4000, |number| number == 722);
}

#[test]
fn a_twisted_strip_has_no_fold_in_the_net() {
    // Along straight lines one step of the net is close enough, but the surface turns there by more than a right angle.
    // The second piece has the same in its corner, on lines that run from side to side.
    check_pieces(10, 4000, |number| [3289, 3738].contains(&number));
}

/// Checks those of the first `count` random pieces that `is_wanted` names.
fn check_pieces(seed: u64, count: usize, is_wanted: impl Fn(usize) -> bool) {
    let mut random = Random(seed);
    let (mut worst, mut triangles, mut upright) = (0.0f64, [0; 8], 0);
    for number in 0..count {
        let net = random.surface(number);
        let surface = spline(&net);
        let (u, v) = (random.window(net.domain_u()), random.window(net.domain_v()));
        let extra = (random.extra(u), random.extra(v));
        if !is_wanted(number) {
            continue;
        }
        // Lines without length lie at a pole.
        let shares = [0.0, 0.25, 0.5, 0.75, 1.0];
        let across = shares.map(|share| surface.line_at_u(at(u, share), v).length());
        let along = shares.map(|share| surface.line_at_v(at(v, share), u).map_or(f64::INFINITY, |line| line.length()));
        let sizes = || across.iter().chain(&along).copied().filter(|size| *size > 1e-6 && size.is_finite());
        let (thinnest, longest) = (sizes().fold(f64::INFINITY, f64::min), sizes().fold(0.0, f64::max));
        let distance = (longest * if number % 5 == 0 { 3e-4 } else { 3e-3 }).min(thinnest / 10.0).max(1e-5);
        let what = || format!("{number}: {u:?} {v:?} {extra:?} {distance} {net:?}");
        let patch =
            surface.facets(u, v, distance, (&extra.0, &extra.1)).unwrap_or_else(|why| panic!("{why}: {}", what()));
        let closed = (u == net.domain_u() && net.is_closed_u(), v == net.domain_v() && net.is_closed_v());
        let samples = if number % 10 == 0 { 6 } else { 2 };
        let piece = Piece { surface: &surface, u, v, closed, extra: (&extra.0, &extra.1), distance, samples };
        // Samples lie beside one another, so a short walk is enough. Only when it ends too far away the search has to
        // tell whether there is a nearer place.
        let finder = net.finder();
        let last = Cell::new((u.0, v.0));
        let nearest = |p: Vec3| {
            let walked = net.nearest_from(p, last.get().0, last.get().1);
            let foot = if walked.distance.abs() <= distance { walked } else { finder.nearest(p) };
            last.set((foot.u, foot.v));
            foot
        };
        let found = check(&piece, &patch, &nearest, &what);
        triangles[number % 8] += patch.triangles.len();
        worst = worst.max(found.worst);
        upright += found.upright;
    }
    println!("{triangles:?} triangles, at most {worst} of the distance away, {upright} samples on upright triangles");
}

#[test]
fn a_straight_wall_has_no_lines_across() {
    let mut random = Random(7);
    let curve = random.wave(8.0);
    let surface = spline(&SplineSurface::extruded(&curve, Vec3::Z * 20.0));
    let (first, last) = curve.domain();
    let edge =
        Segment { curve: Curve::Spline(Arc::new(curve)), start: first, end: last }.facets(DISTANCE, &[]).unwrap();
    for (surface, u, v) in [
        (surface.clone(), (first, last), (0.0, 1.0)),
        (Surface::Spline(Arc::new(as_spline(&surface).swapped())), (0.0, 1.0), (first, last)),
    ] {
        let patch = surface.facets(u, v, DISTANCE, (&[], &[])).unwrap();
        assert_eq!((patch.points.len(), patch.triangles.len()), (2 * edge.len(), 2 * edge.len() - 2));
    }
}

fn as_spline(surface: &Surface) -> &SplineSurface {
    match surface {
        Surface::Spline(net) => net,
        _ => panic!("{surface:?} is no spline"),
    }
}

#[test]
fn impossible_spline_pieces_are_refused() {
    let surface = spline(&Random(8).surface(7));
    let facets = |u, v| surface.facets(u, v, DISTANCE, (&[], &[]));
    let refused = |u, v| facets(u, v).is_err_and(|why| why.fault == Fault::Refused);
    assert!(facets((0.0, 1.0), (0.0, 1.0)).is_ok());
    assert!(refused((0.5, 0.5), (0.0, 1.0)) && refused((0.0, 1.0), (0.2, 0.2)));
    assert!(refused((-0.1, 1.0), (0.0, 1.0)) && refused((0.0, 1.0), (0.0, 1.1)));
    let within = |distance| surface.facets((0.0, 0.1), (0.0, 0.1), distance, (&[], &[]));
    assert!(within(1e-7).is_err() && within(f64::NAN).is_err());
}
