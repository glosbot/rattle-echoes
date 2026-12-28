// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Facets stay close to the true shape, have no gaps or folds, and surfaces that share an edge share its points.

mod patch;

use geom::{Curve, DISTANCE, Frame, Patch, Segment, Surface};
use num::{Fault, Vec3};
use patch::{Piece, check, free_edges};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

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
        if self.chance(0.4) {
            return Frame { origin: self.vector(50.0), ..Frame::WORLD };
        }
        Frame::new(self.vector(50.0), self.vector(1.0), self.vector(1.0)).unwrap()
    }

    /// Small radii are as frequent as large ones.
    fn radius(&mut self) -> f64 {
        10f64.powf(self.between(-1.5, 1.7))
    }

    /// Part of a turn or all of it; sometimes with ends on regular places.
    fn turn(&mut self) -> (f64, f64) {
        let start = self.between(-7.0, 7.0);
        match self.between(0.0, 4.0) as u32 {
            0 => (start, start + TAU),
            1 => (0.0, FRAC_PI_2),
            2 => (start, start + self.between(0.0001, 0.3)),
            _ => (start, start + self.between(0.1, 6.2)),
        }
    }

    fn extra(&mut self, range: (f64, f64)) -> Vec<f64> {
        let count = self.between(-3.0, 3.0).max(0.0) as usize;
        (0..count).map(|_| self.between(range.0, range.1)).collect()
    }

    fn piece(&mut self, number: usize) -> (Surface, (f64, f64), (f64, f64)) {
        let (frame, radius) = (self.frame(), self.radius());
        let from = self.between(-20.0, 20.0);
        let height = (from, from + self.between(0.001, 30.0));
        match number % 5 {
            0 => (Surface::Plane { frame }, (from, from + 3.0), height),
            1 => (Surface::Cylinder { frame, radius }, self.turn(), height),
            2 => {
                let half_angle = self.between(0.02, 1.4) * if self.chance(0.5) { -1.0 } else { 1.0 };
                let tip = -radius / half_angle.tan();
                let near = if self.chance(0.3) { 0.0 } else { self.radius() };
                let (near, far) = (near, near + self.radius());
                let v = if half_angle > 0.0 { (tip + near, tip + far) } else { (tip - far, tip - near) };
                (Surface::Cone { frame, radius, half_angle }, self.turn(), v)
            }
            3 => {
                let radius = radius.min(10.0);
                let low = if self.chance(0.3) { -FRAC_PI_2 } else { self.between(-FRAC_PI_2, 0.5) };
                let high = if self.chance(0.3) { FRAC_PI_2 } else { self.between(low, FRAC_PI_2) };
                (Surface::Sphere { frame, radius }, self.turn(), (low, high))
            }
            _ => {
                let minor = radius.min(5.0);
                (Surface::Torus { frame, major: minor * self.between(1.01, 5.0), minor }, self.turn(), self.turn())
            }
        }
    }
}

#[test]
fn edges_depend_on_the_curve_alone() {
    let mut random = Random(1);
    for number in 0..2000 {
        let (frame, radius) = (random.frame(), random.radius());
        let (start, end) = random.turn();
        let extra = random.extra((start, end));
        let distance = if number % 2 == 0 { DISTANCE } else { 0.0003 };
        let piece = Segment { curve: Curve::Circle { frame, radius }, start, end };
        let stops = piece.facets(distance, &extra).unwrap();
        let whole = end - start == TAU;
        if !whole {
            assert_eq!((stops[0], stops[stops.len() - 1]), (start, end));
        }
        for pair in stops.windows(2) {
            assert!(pair[0] < pair[1]);
            let middle = (piece.curve.point(pair[0]) + piece.curve.point(pair[1])) * 0.5;
            assert!(radius - (middle - frame.origin).length() <= distance / 2.0 + 1e-13);
        }
        // Every extra line is there, or a place that is the same to 1e-6 mm.
        for t in &extra {
            let near = stops.iter().map(|s| (s - t + PI).rem_euclid(TAU) - PI).fold(9.0, |a: f64, b| a.min(b.abs()));
            assert!(near * radius <= 1.001e-6 || near <= 0.05 && radius < 1e-4, "{near}");
        }
        // The same piece in another frame, turned and with the axis the other way, and walked backwards.
        let turn = random.between(-9.0, 9.0);
        let x = frame.x * turn.cos() + frame.y * turn.sin();
        let other = Frame { origin: frame.origin, x, y: x.cross(frame.z), z: -frame.z };
        let mirror = |t: f64| turn - t;
        let same = Segment { curve: Curve::Circle { frame: other, radius }, start: mirror(start), end: mirror(end) };
        let again = same.facets(distance, &extra.iter().map(|t| mirror(*t)).collect::<Vec<_>>()).unwrap();
        assert_eq!(again.len(), stops.len(), "{piece:?}");
        let points: Vec<Vec3> = stops.iter().map(|t| piece.curve.point(*t)).collect();
        let others: Vec<Vec3> = again.iter().map(|t| same.curve.point(*t)).collect();
        for (i, p) in points.iter().enumerate() {
            // The order of a full turn is reversed too, because it begins at the same place.
            let away = |q: &Vec3| (*q - *p).length();
            let off = if whole { others.iter().map(away).fold(9.0, f64::min) } else { away(&others[i]) };
            assert!(off < 1e-11, "{off:e} {piece:?}");
        }
        let mut backwards = piece.reversed().facets(distance, &extra).unwrap();
        backwards.reverse();
        assert_eq!(backwards, stops);
    }
}

#[test]
fn finer_edges_contain_the_coarser_ones() {
    let frame = Frame { origin: Vec3::X, ..Frame::WORLD };
    let piece = Segment { curve: Curve::Circle { frame, radius: 12.0 }, start: 0.2, end: 5.0 };
    let (coarse, fine) = (piece.facets(DISTANCE, &[]).unwrap(), piece.facets(DISTANCE / 10.0, &[]).unwrap());
    assert!(coarse.len() > 100 && fine.len() > 2 * coarse.len());
    assert!(coarse.iter().all(|t| fine.contains(t)));
    for degrees in [15.0f64, 30.0, 45.0, 60.0, 90.0, 120.0, 135.0, 180.0, 270.0] {
        assert!(coarse.iter().any(|t| (t - degrees.to_radians()).abs() < 1e-14), "{degrees}°");
    }
}

#[test]
fn no_radius_with_three_decimals_lies_where_the_number_of_steps_changes() {
    // Two surfaces compute the radius of a shared edge in different ways. The last digit must not decide.
    for thousandths in 1..300_000 {
        let radius = thousandths as f64 / 1000.0;
        if thousandths % 1000 < 20 || radius < 20.0 {
            let count = |radius: f64| {
                let curve = Curve::Circle { frame: Frame::WORLD, radius };
                Segment { curve, start: 0.0, end: 0.27 }.facets(DISTANCE, &[]).unwrap().len()
            };
            assert_eq!(count(radius * (1.0 - 1e-9)), count(radius * (1.0 + 1e-9)), "{radius}");
        }
    }
}

#[test]
fn pieces_have_no_gaps_and_stay_close() {
    check_pieces(2, 400, false, |_| true);
    check_pieces(2, 400, true, |_| true);
}

#[test]
fn pieces_with_a_line_near_a_side_do_not_fold() {
    // The first one did not, it is a sphere next to its pole. The other ones did once.
    check_pieces(5, 20_000, false, |number| [9883, 14294, 16814].contains(&number));
}

#[test]
#[ignore = "takes minutes unless it is compiled with --release"]
fn many_pieces_have_no_gaps_and_stay_close() {
    check_pieces(5, 20_000, true, |_| true);
}

#[test]
#[ignore = "takes minutes unless it is compiled with --release"]
fn many_coarse_pieces_have_no_gaps_and_stay_close() {
    check_pieces(5, 20_000, false, |_| true);
}

/// Checks those of the first `count` random pieces that `is_wanted` names. `fine`: the distance is at most a tenth of
/// the thinnest place, as `Surface::facets` asks for.
fn check_pieces(seed: u64, count: usize, fine: bool, is_wanted: impl Fn(usize) -> bool) {
    let mut random = Random(seed);
    let (mut worst, mut triangles, mut upright) = (0.0f64, 0, 0);
    for number in 0..count {
        let (surface, u, v) = random.piece(number);
        let extra = (random.extra(u), random.extra(v));
        if !is_wanted(number) {
            continue;
        }
        let width = [v.0, v.1].map(|v| surface.line_at_v(v, u).map_or(f64::INFINITY, |line| line.length()));
        let thinnest = width[0].min(width[1]).min(surface.line_at_u(u.0, v).length()) / 10.0;
        let coarse = if number % 3 == 0 { DISTANCE } else { 0.02 };
        let distance = if fine { thinnest.clamp(1e-5, coarse) } else { coarse };
        let what = || format!("{number}: {surface:?} {u:?} {v:?} {extra:?} {distance}");
        let patch =
            surface.facets(u, v, distance, (&extra.0, &extra.1)).unwrap_or_else(|why| panic!("{why}: {}", what()));
        let closed = (
            !matches!(surface, Surface::Plane { .. }) && u.1 - u.0 == TAU,
            matches!(surface, Surface::Torus { .. }) && v.1 - v.0 == TAU,
        );
        let samples = if number % 10 == 0 { 6 } else { 2 };
        let piece = Piece { surface: &surface, u, v, closed, extra: (&extra.0, &extra.1), distance, samples };
        let found = check(&piece, &patch, &|p| surface.nearest(p), &what);
        triangles += patch.triangles.len();
        worst = worst.max(found.worst);
        upright += found.upright;
    }
    println!("{triangles} triangles, at most {worst} of the distance away, {upright} samples on upright triangles");
}

#[test]
fn pieces_of_one_surface_have_the_same_facets_where_they_overlap() {
    let frame = Frame { origin: Vec3::new(1.0, 2.0, 3.0), ..Frame::WORLD };
    let surfaces = [
        (Surface::Cylinder { frame, radius: 3.0 }, (0.0, 5.0), (0.0, 5.0)),
        (Surface::Sphere { frame, radius: 3.0 }, (-1.0, 1.3), (-0.4, 0.9)),
        (Surface::Torus { frame, major: 5.0, minor: 2.0 }, (0.5, 4.0), (1.0, 2.0)),
    ];
    for (surface, v, other_v) in surfaces {
        // An arc with an end at 1.0, a full turn and an arc that ends elsewhere; all know the lines of the others.
        let lines = [1.0, 2.5, 0.2, 2.0];
        let heights = [v.0, v.1, other_v.0, other_v.1];
        let faces = |u: (f64, f64), v: (f64, f64)| {
            let patch = surface.facets(u, v, DISTANCE, (&lines, &heights)).unwrap();
            let place = |i: u32| {
                let p = patch.points[i as usize];
                [p.x, p.y, p.z].map(|c| (c * 1e9).round() as i64)
            };
            let mut result = BTreeSet::new();
            for t in &patch.triangles {
                let mut corners = t.map(place);
                corners.sort();
                let middle = t.iter().fold(Vec3::ZERO, |sum, i| sum + patch.points[*i as usize]) / 3.0;
                let foot = surface.nearest(middle);
                let inside = |t: f64, range: (f64, f64)| range.0 < t && t < range.1;
                if inside(foot.u, (1.0, 2.0)) && inside(foot.v, (v.0.max(other_v.0), v.1.min(other_v.1))) {
                    result.insert(corners);
                }
            }
            result
        };
        let one = faces((1.0, 2.5), v);
        assert!(one.len() > 30, "{}", one.len());
        assert_eq!(one, faces((0.0, TAU), v));
        if !matches!(surface, Surface::Cylinder { .. }) {
            assert_eq!(one, faces((0.2, 2.0), other_v));
        }
    }
}

/// Joins pieces at their common points and checks that nothing is open. Gives the volume.
fn volume(patches: &[Patch]) -> f64 {
    let mut numbers: BTreeMap<[i64; 3], u32> = BTreeMap::new();
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    for patch in patches {
        let own: Vec<u32> = patch
            .points
            .iter()
            .map(|p| {
                // Shared points agree to 1e-11 mm; the cells are larger and all neighbours of a cell are asked.
                let cell = [p.x, p.y, p.z].map(|c| (c * 1e8).round() as i64);
                for i in 0..27 {
                    let near = [cell[0] + i % 3 - 1, cell[1] + i / 3 % 3 - 1, cell[2] + i / 9 - 1];
                    if let Some(number) = numbers.get(&near) {
                        return *number;
                    }
                }
                points.push(*p);
                numbers.insert(cell, points.len() as u32 - 1);
                points.len() as u32 - 1
            })
            .collect();
        triangles.extend(patch.triangles.iter().map(|t| t.map(|i| own[i as usize])));
    }
    let free = free_edges(&triangles);
    let first = free.first().map(|edge| points[edge.0 as usize]);
    assert!(free.is_empty(), "{} open edges, the first at {first:?}", free.len());
    let start: Vec3 = points[0];
    let corner = |i: u32| points[i as usize] - start;
    triangles.iter().map(|[a, b, c]| corner(*a).dot(corner(*b).cross(corner(*c))) / 6.0).sum()
}

fn whole(surface: Surface, u: (f64, f64), v: (f64, f64)) -> Patch {
    surface.facets(u, v, DISTANCE, (&[], &[])).unwrap()
}

/// A flat disc whose edge is this circle, facing along its axis or against it.
fn disc(frame: Frame, radius: f64, along: bool) -> Patch {
    let circle = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU };
    let stops = circle.facets(DISTANCE, &[]).unwrap();
    let mut points: Vec<Vec3> = stops[1..].iter().map(|t| circle.curve.point(*t)).collect();
    points.push(frame.origin);
    let count = points.len() as u32 - 1;
    let step = |i: u32| if along { [i, (i + 1) % count, count] } else { [(i + 1) % count, i, count] };
    Patch { points, triangles: (0..count).map(step).collect() }
}

#[test]
fn a_pin_with_fillet_and_chamfer_is_closed() {
    let mut random = Random(3);
    for number in 0..30 {
        let frame = random.frame();
        let at = |height: f64| Frame { origin: frame.origin + frame.z * height, ..frame };
        // The pin of 8 mm: a chamfer at the bottom, a fillet of 2 mm at the top.
        let (radius, height, fillet) = (random.between(3.0, 30.0), 12.0, random.between(0.2, 2.0));
        let chamfer = random.between(0.1, 2.0);
        // The surfaces need not agree on where x points or which way z runs.
        let turn = random.between(0.0, 6.0);
        let x = frame.x * turn.cos() + frame.y * turn.sin();
        let other = Frame { origin: frame.origin + frame.z * (height - fillet), x, y: x.cross(frame.z), z: -frame.z };
        let (inner, major) = (radius - chamfer, radius - fillet);
        let patches = [
            disc(at(0.0), inner, false),
            whole(Surface::Cone { frame, radius: inner, half_angle: FRAC_PI_4 }, (1.0, 1.0 + TAU), (0.0, chamfer)),
            whole(Surface::Cylinder { frame, radius }, (0.0, TAU), (chamfer, height - fillet)),
            whole(Surface::Torus { frame: other, major, minor: fillet }, (0.0, TAU), (-FRAC_PI_2, 0.0)),
            disc(at(height), major, true),
        ];
        let found = volume(&patches);
        let exact = PI
            * (chamfer * (inner * inner + inner * radius + radius * radius) / 3.0
                + radius * radius * (height - fillet - chamfer)
                + fillet * (major * major + FRAC_PI_2 * major * fillet + fillet * fillet * 2.0 / 3.0));
        let skin = 2.0 * PI * radius * (height + radius);
        assert!(found < exact && exact - found < skin * DISTANCE, "{number}: {found}, exact {exact}");
    }
}

#[test]
fn a_rounded_block_is_closed_however_it_lies() {
    let mut random = Random(4);
    for number in 0..30 {
        let frame = random.frame();
        let axes = [frame.x, frame.y, frame.z];
        let radius = random.between(0.1, 5.0);
        // From middle to middle of the round corners.
        let half = [random.between(1.0, 20.0), random.between(1.0, 20.0), random.between(1.0, 20.0)];
        let mut patches = Vec::new();
        for axis in 0..3 {
            let (a, b, c) = (axis, (axis + 1) % 3, (axis + 2) % 3);
            for side in [-1.0, 1.0] {
                // A flat side, and four rounds along this axis.
                let origin = frame.origin + axes[a] * (side * (half[a] + radius));
                let plane = Frame { origin, x: axes[b] * side, y: axes[c], z: axes[a] * side };
                patches.push(whole(Surface::Plane { frame: plane }, (-half[b], half[b]), (-half[c], half[c])));
                for other in [-1.0, 1.0] {
                    let origin = frame.origin + axes[b] * (side * half[b]) + axes[c] * (other * half[c]);
                    let z = if side == other { axes[a] } else { -axes[a] };
                    let round = Frame { origin, x: axes[b] * side, y: axes[c] * other, z };
                    let surface = Surface::Cylinder { frame: round, radius };
                    patches.push(whole(surface, (0.0, FRAC_PI_2), (-half[a], half[a])));
                }
            }
        }
        for i in 0..8 {
            let [x, y, z] = [1, 2, 4].map(|bit| if i & bit == 0 { -1.0 } else { 1.0 });
            let origin = frame.origin + axes[0] * (x * half[0]) + axes[1] * (y * half[1]) + axes[2] * (z * half[2]);
            let (first, second) = (axes[0] * x, axes[1] * y);
            let (first, second) = if x * y * z > 0.0 { (first, second) } else { (second, first) };
            let round = Frame { origin, x: first, y: second, z: axes[2] * z };
            patches.push(whole(Surface::Sphere { frame: round, radius }, (0.0, FRAC_PI_2), (0.0, FRAC_PI_2)));
        }
        let found = volume(&patches);
        let [x, y, z] = half.map(|h| 2.0 * h);
        let skin = 2.0 * radius * (x * y + y * z + z * x);
        let exact = x * y * z + skin + PI * radius * radius * (x + y + z) + 4.0 / 3.0 * PI * radius.powi(3);
        let round = 2.0 * PI * radius * (x + y + z) + 4.0 * PI * radius * radius;
        assert!(found < exact && exact - found < round * DISTANCE, "{number}: {found}, exact {exact}");
    }
}

#[test]
fn impossible_pieces_are_refused() {
    let frame = Frame::WORLD;
    let none = |surface: Surface, u: (f64, f64), v: (f64, f64)| {
        let why = surface.facets(u, v, DISTANCE, (&[], &[])).unwrap_err();
        assert_eq!(why.fault, Fault::Refused, "{why}");
    };
    let turn = (0.0, TAU);
    none(Surface::Cylinder { frame, radius: 1.0 }, turn, (1.0, 1.0));
    none(Surface::Cylinder { frame, radius: 1.0 }, (0.0, 6.3), (0.0, 1.0));
    none(Surface::Cone { frame, radius: 1.0, half_angle: FRAC_PI_4 }, turn, (-1.5, 1.0));
    none(Surface::Sphere { frame, radius: 1.0 }, turn, (0.0, 1.6));
    none(Surface::Torus { frame, major: 1.0, minor: 1.0 }, turn, (3.0, 3.3));
    none(Surface::Torus { frame, major: 1.0, minor: 2.0 }, turn, turn);
    // The order of the ends does not matter.
    let sphere = Surface::Sphere { frame, radius: 1.0 };
    assert_eq!(whole(sphere.clone(), (0.0, 1.0), (0.3, 1.0)), whole(sphere, (1.0, 0.0), (1.0, 0.3)));
}

#[test]
fn distances_and_radii_without_an_answer_are_refused() {
    let frame = Frame::WORLD;
    let circle = |radius| Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: 1.0 };
    let line = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: 1.0 };
    let fault = |piece: &Segment, distance: f64| piece.facets(distance, &[]).err().map(|why| why.fault);
    let refused = |piece: &Segment, distance: f64| fault(piece, distance) == Some(Fault::Refused);
    for distance in [9e-7, 0.0, -1.0, f64::NAN] {
        assert!(refused(&circle(1.0), distance) && refused(&line, distance), "{distance}");
    }
    assert!(fault(&circle(1.0), 1e-6).is_none() && fault(&circle(9e8), 1.0).is_none());
    for (radius, kind) in [(1e9, Fault::Limit), (f64::INFINITY, Fault::Limit), (f64::NAN, Fault::Refused)] {
        assert_eq!(fault(&circle(radius), 1.0), Some(kind), "{radius}");
        let sphere = Surface::Sphere { frame, radius };
        assert!(sphere.facets((0.0, 1.0), (0.0, 1.0), 1.0, (&[], &[])).is_err(), "{radius}");
    }
}

/// The same surface, described from the other end of its axis: u and v run the other way.
fn from_the_other_end(surface: &Surface, by: f64) -> Surface {
    let turned =
        |frame: &Frame, up: f64| Frame { origin: frame.origin + frame.z * up, x: frame.x, y: -frame.y, z: -frame.z };
    match surface {
        Surface::Cylinder { frame, radius } => Surface::Cylinder { frame: turned(frame, by), radius: *radius },
        Surface::Cone { frame, radius, half_angle } => {
            Surface::Cone { frame: turned(frame, by), radius: radius + by * half_angle.tan(), half_angle: -half_angle }
        }
        Surface::Sphere { frame, radius } => Surface::Sphere { frame: turned(frame, 0.0), radius: *radius },
        Surface::Torus { frame, major, minor } => {
            Surface::Torus { frame: turned(frame, 0.0), major: *major, minor: *minor }
        }
        _ => surface.clone(),
    }
}

/// The triangles of `other` with the numbers of the points of `one`, and those of `one`; both in the same order.
fn with_the_same_numbers(one: &Patch, other: &Patch) -> [BTreeSet<[u32; 3]>; 2] {
    let along = |p: &Vec3| p.dot(Vec3::new(0.5377, 0.6821, 0.4957));
    let mut order: Vec<u32> = (0..one.points.len() as u32).collect();
    order.sort_by(|a, b| along(&one.points[*a as usize]).total_cmp(&along(&one.points[*b as usize])));
    let find = |p: &Vec3| {
        let first = order.partition_point(|i| along(&one.points[*i as usize]) < along(p) - 1e-9);
        let near = order[first..].iter().take_while(|i| along(&one.points[**i as usize]) < along(p) + 1e-9);
        near.copied().find(|i| (one.points[*i as usize] - *p).length() < 1e-9).unwrap_or(u32::MAX)
    };
    let numbers: Vec<u32> = other.points.iter().map(find).collect();
    let sorted = |t: [u32; 3]| {
        let first = (0..3).min_by_key(|i| t[*i]).unwrap();
        [0, 1, 2].map(|i| t[(first + i) % 3])
    };
    let of_other = other.triangles.iter().map(|t| sorted(t.map(|i| numbers[i as usize]))).collect();
    [one.triangles.iter().map(|t| sorted(*t)).collect(), of_other]
}

#[test]
fn a_surface_described_from_its_other_end_has_the_same_facets() {
    let mut random = Random(11);
    let mut different = 0;
    for number in 0..2000 {
        let (surface, u, v) = random.piece(number);
        if matches!(surface, Surface::Plane { .. }) {
            continue;
        }
        let by =
            if matches!(surface, Surface::Cylinder { .. } | Surface::Cone { .. }) { (v.0 + v.1) / 2.0 } else { 0.0 };
        let there = from_the_other_end(&surface, by);
        let one = surface.facets(u, v, 0.02, (&[], &[])).unwrap();
        let other = there.facets((-u.1, -u.0), (by - v.1, by - v.0), 0.02, (&[], &[])).unwrap();
        let triangles = with_the_same_numbers(&one, &other);
        if triangles[0] != triangles[1] {
            different += 1;
            let shared = triangles[0].intersection(&triangles[1]).count();
            println!("{number}: {shared} of {} triangles agree: {surface:?} {u:?} {v:?}", triangles[0].len());
        }
    }
    assert_eq!(different, 0);
}
