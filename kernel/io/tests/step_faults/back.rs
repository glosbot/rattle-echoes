// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Files that our own reader could not build again, each with the smallest body that showed it. A volume or an area is held
//! against a formula where there is one, and otherwise against the body before it was written.

use crate::make::{arc, block, line, outline, rod, rounded, v, whole};
use crate::seen::written;
use body::{Body, Shapes, cut, join};
use feature::{Axis, End, PathCorners, Pipe, PipeSection, Revolve};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use io::exact::{self, Face, Loop};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn comes_back(shapes: &Shapes, body: &Body) {
    written(shapes, body).unwrap().comes_back().unwrap();
}

/// An arc of radius r whose centre is `centre` from the axis, turned: its volume and its area. Every small piece of the arc
/// at the angle a from the plane of the centre is centre + r cos a from the axis.
fn turned_arc(centre: f64, r: f64) -> [f64; 2] {
    let (end, c) = ((-centre / r).acos(), centre);
    let (sin, cos) = end.sin_cos();
    let volume = TAU * r * (c * c * sin + c * r * (end + sin * cos) + r * r * (sin - sin.powi(3) / 3.0));
    [volume, 2.0 * TAU * r * (c * end + r * sin)]
}

/// The arc from tip to tip, turned from 0 to `wide`.
fn fruit(shapes: &mut Shapes, centre: f64, r: f64, wide: f64) -> Body {
    let end = (-centre / r).acos();
    let curve = arc(centre, 0.0, r, -end, end);
    let borders = [outline(vec![curve.clone(), line(curve.end_point(), curve.start_point())])];
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let step = Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end: wide, solid: true };
    feature::revolve(shapes, &step).unwrap()
}

#[test]
fn a_ring_that_crosses_its_axis() {
    for (centre, r) in [(-17.0, 45.0), (-5.0, 10.0), (14.0, 27.0), (10.0, 24.0), (-0.5, 10.0)] {
        for part in [1.0, 0.25, 0.2, 0.6] {
            let mut shapes = Shapes::default();
            let body = fruit(&mut shapes, centre, r, part * TAU);
            let file = written(&shapes, &body).unwrap();
            assert!(file.notes.is_empty(), "{centre} {r} {part}: {:?}", file.notes);
            let [volume, round] = turned_arc(centre, r);
            // Beside the round face two flat ones, each a circle's part beside the axis
            let end = (-centre / r).acos();
            let flat = r * r * end + centre * r * end.sin();
            let area = part * round + if part < 1.0 { 2.0 * flat } else { 0.0 };
            let near = |own: f64, right: f64| (own - right).abs() < 1e-6 * right;
            assert!(near(file.volume, part * volume) && near(file.area, area), "{centre} {r} {part}: {}", file.volume);
            file.comes_back().unwrap_or_else(|why| panic!("{centre} {r} {part}: {why}"));
        }
    }
}

/// Half of an ellipse turned around its long axis, y, from 0 to `wide`: a spline surface that shrinks to a point twice.
fn egg(shapes: &mut Shapes, long: f64, thick: f64, wide: f64) -> Body {
    let frame = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::Y).unwrap();
    let (start, end) = (-PI, 0.0);
    let curve = Segment { curve: Curve::Ellipse { frame, major: long, minor: thick }, start, end };
    let borders = [outline(vec![curve.clone(), line(curve.end_point(), curve.start_point())])];
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let step = Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end: wide, solid: true };
    feature::revolve(shapes, &step).unwrap()
}

#[test]
fn an_egg_from_tip_to_tip() {
    for (long, thick) in [(4.0, 2.0), (2.0, 1.0), (10.0, 9.0), (30.0, 3.0)] {
        for wide in [0.3, FRAC_PI_2, PI, 6.0, TAU] {
            let mut shapes = Shapes::default();
            let body = egg(&mut shapes, long, thick, wide);
            let file = written(&shapes, &body).unwrap();
            assert!(file.notes.is_empty(), "{long} {thick} {wide}: {:?}", file.notes);
            let volume = 2.0 / 3.0 * wide * long * thick * thick;
            assert!((file.volume - volume).abs() < 1e-6 * volume, "{long} {thick} {wide}: {}", file.volume);
            file.comes_back().unwrap_or_else(|why| panic!("{long} {thick} {wide}: {why}"));
        }
    }
}

#[test]
fn a_whole_egg_that_is_cut() {
    // Through both tips: away from the seam, along it, and what is left beside a corner between the tips
    let rooms = [
        (v(0.0, -9.0, -9.0), v(9.0, 9.0, 9.0), 0.5),
        (v(-9.0, -9.0, 0.0), v(9.0, 9.0, 9.0), 0.5),
        (v(0.0, -9.0, 0.0), v(9.0, 9.0, 9.0), 0.75),
        (v(-9.0, -9.0, -9.0), v(0.0, 9.0, 0.0), 0.75),
        // One tip stays in the border or inside, and the other one is cut away
        (v(-9.0, 0.0, -9.0), v(9.0, 9.0, 9.0), 0.5),
        (v(0.0, 0.0, -9.0), v(9.0, 9.0, 9.0), 0.75),
    ];
    for (low, high, part) in rooms {
        let mut shapes = Shapes::default();
        let (whole, room) = (egg(&mut shapes, 4.0, 2.0, TAU), block(&mut shapes, low, high));
        let body = cut(&mut shapes, &whole, &[&room]).unwrap();
        let file = written(&shapes, &body).unwrap();
        assert!(file.notes.is_empty(), "{low:?} {high:?}: {:?}", file.notes);
        let volume = part * 4.0 / 3.0 * PI * 16.0;
        assert!((file.volume - volume).abs() < 1e-6 * volume, "{low:?} {high:?}: {}", file.volume);
        file.comes_back().unwrap_or_else(|why| panic!("{low:?} {high:?}: {why}"));
    }
}

#[test]
fn a_ring_with_arms_that_cross_its_beginning() {
    let mut shapes = Shapes::default();
    let axis = Axis { origin: v(0.0, 0.0, 4.0), direction: Vec3::Z };
    let ring = feature::torus(&mut shapes, &axis, 32.0, 4.0).unwrap();
    let arms = [
        block(&mut shapes, v(-31.0, -2.5, 2.0), v(31.0, 2.5, 6.0)),
        block(&mut shapes, v(-2.5, -31.0, 2.0), v(2.5, 31.0, 6.0)),
    ];
    let wheel = join(&shapes, &[&ring, &arms[0], &arms[1]]).unwrap();
    comes_back(&shapes, &wheel);
}

#[test]
fn a_dish_with_a_round_edge_wider_than_its_corner() {
    // The rounding of the pocket's corner is a ring whose tube crosses its axis
    let mut shapes = Shapes::default();
    let dish = block(&mut shapes, v(-30.0, -20.0, 0.0), v(30.0, 20.0, 12.0));
    let bar = rod(&mut shapes, v(0.0, 0.0, 6.0), v(0.0, 0.0, 20.0), 9.0);
    let cut_out = cut(&shapes, &dish, &[&bar]).unwrap();
    let dish = rounded(&mut shapes, &cut_out, 5.0, |p| (p.z - 6.0).abs() < 1e-6 && p.x.hypot(p.y) < 9.1).unwrap();
    comes_back(&shapes, &dish);
}

#[test]
fn a_head_whose_corner_lies_in_the_pole() {
    // Three quarters of the space between two half ellipsoids. A line of the surface meets the faces in their pole only.
    let mut shapes = Shapes::default();
    let head = crate::notes_a::elliptic_head(&mut shapes);
    let file = written(&shapes, &head).unwrap();
    let right = 0.75 * 2.0 / 3.0 * PI * (49.0 * 49.0 * 26.5 - 45.0 * 45.0 * 22.5);
    assert!((file.volume - right).abs() < 1e-6 * right, "{} instead of {right}", file.volume);
    file.comes_back().unwrap();
}

#[test]
fn long_roundings_with_mitred_ends() {
    // A frame of 248 x 198 mm whose upper edges are rounded: each rounding is a long strip between two ellipses
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-124.0, -99.0, 0.0), v(124.0, 99.0, 26.0));
    let window = block(&mut shapes, v(-90.0, -65.0, -5.0), v(90.0, 65.0, 40.0));
    let frame = cut(&shapes, &plate, &[&window]).unwrap();
    let frame = rounded(&mut shapes, &frame, 10.0, |p| (p.z - 26.0).abs() < 1e-9).unwrap();
    comes_back(&shapes, &frame);
}

#[test]
fn leaves_whose_roots_cross_almost_along_each_other() {
    let mut shapes = Shapes::default();
    let mut leaves = Vec::new();
    for (count, lean, long, start) in [(7, 1.15, 30.0, 0.0), (5, 0.65, 34.0, 0.45), (3, 0.25f64, 30.0, 0.9)] {
        for k in 0..count {
            let angle = TAU * (f64::from(k) / f64::from(count)) + start;
            let (sin, cos) = f64::sin_cos(lean);
            let way = v(angle.cos() * sin, angle.sin() * sin, cos);
            let root = v(angle.cos() * 6.0, angle.sin() * 6.0, 1.0 + (PI / 2.0 - lean) * 3.0);
            let middle = root + way * (long * 0.45);
            let end = |centre: Vec3, radius: f64| End { centre, radius };
            leaves.push(feature::cone(&mut shapes, end(root, 2.5), end(middle, 5.5)).unwrap());
            leaves.push(feature::cone(&mut shapes, end(middle + way * 0.1, 5.5), end(root + way * long, 0.0)).unwrap());
        }
    }
    let plant = join(&shapes, &leaves.iter().collect::<Vec<_>>()).unwrap();
    comes_back(&shapes, &plant);
}

/// A tube around a circle, closed in both ways, whose last row of points lies `apart` beside its first one.
fn open_ring(apart: f64) -> exact::Body {
    let ring: Vec<Spline> = (0..12)
        .map(|k| {
            let (sin, cos) = (TAU * f64::from(k) / 12.0).sin_cos();
            let out = v(cos, sin, 0.0);
            let frame = Frame { origin: out * 10.0, x: out, y: Vec3::Z, z: out.cross(Vec3::Z) };
            let circle = whole(Curve::Circle { frame, radius: 1.0 });
            let (_, Segment { curve, start, end }) = &circle[0];
            Segment { curve: curve.clone(), start: *start, end: *end }.to_spline()
        })
        .collect();
    let mut surface = SplineSurface::through_closed(&ring).unwrap();
    let last = surface.count_v() - 1;
    for row in surface.points.chunks_mut(last + 1) {
        row[last] = row[last] + v(0.0, 0.0, apart);
    }
    let corner = surface.point(0.0, 0.0);
    let surface = Surface::Spline(Arc::new(surface));
    let face = Face { name: String::new(), color: None, surface, flipped: false, loops: vec![Loop::Corner(0)] };
    let shells = vec![exact::Shell { faces: vec![0], closed: true }];
    exact::Body { corners: vec![corner], faces: vec![face], solid: true, shells, ..exact::Body::default() }
}

#[test]
fn a_tube_whose_ends_almost_meet() {
    let size = |apart: f64| {
        let mut exact = open_ring(apart);
        let mut shapes = Shapes::default();
        let made = body::faces::body(&mut shapes, &exact).or_else(|_| {
            exact.faces[0].flipped = true;
            body::faces::body(&mut shapes, &exact)
        });
        made.and_then(|body| body::measure(&shapes, &body)).map(|size| size.volume)
    };
    let whole = size(0.0).unwrap();
    // The ring of a round tube, 2 π² R r², but for the little that the spline differs from it
    assert!((whole - 2.0 * PI * PI * 10.0).abs() < 1e-3 * whole, "{whole}");
    for apart in [1.15e-7, 9e-7] {
        let found = size(apart).unwrap();
        assert!((found - whole).abs() < 1e-6 * whole, "{apart}: {found} instead of {whole}");
    }
    assert!(size(1e-3).is_err());
}

/// A round rod of radius 0.5 along a curve.
fn along(shapes: &mut Shapes, path: Segment) -> Body {
    let step = Pipe {
        path: &[path],
        section: PipeSection::Round,
        size: 1.0,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    feature::pipe(shapes, &step).unwrap()
}

#[test]
fn long_rods_along_curves() {
    // Eight turns of a coil: the first triangles would go from one end to the other through all of them
    let turns = |count: u32| {
        let places = (0..=12 * count).map(|i| TAU * f64::from(i) / 12.0);
        let points: Vec<Vec3> = places.map(|at| v(6.0 * at.cos(), 6.0 * at.sin(), 0.3 * at)).collect();
        let spline = Spline::through_with(&points, false, &vec![None; points.len()]).unwrap();
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
    };
    for count in [1, 8] {
        let mut shapes = Shapes::default();
        let path = turns(count);
        let long = path.length();
        let coil = along(&mut shapes, path);
        let file = written(&shapes, &coil).unwrap();
        // Pappus: the section times the way of its middle
        let right = PI * 0.25 * long;
        assert!((file.volume - right).abs() < 1e-5 * right, "{} instead of {right}", file.volume);
        let begun = std::time::Instant::now();
        file.comes_back().unwrap();
        println!("{count} turns read back in {:.1} s", begun.elapsed().as_secs_f64());
    }
}

#[test]
fn a_wire_that_meets_itself_in_a_corner() {
    // It begins and ends in the plane of the corner of its path, and both ends share the whole ring there
    let mut shapes = Shapes::default();
    let wire = crate::across::wing_wire(&mut shapes);
    let file = written(&shapes, &wire).unwrap();
    assert!(file.notes.is_empty(), "{:?}", file.notes);
    // The way of 340.023 mm times the section. Next to the corner it bends, so that is not quite exact
    let right = PI * 0.75 * 0.75 * 340.023;
    assert!((file.volume - right).abs() < 1e-4 * right, "{} instead of {right}", file.volume);
    let topology = body::topology(&shapes, &wire).unwrap();
    // The path leaves the corner along (-50, 14) and comes back along (50, 3). The wire is cut between both, so the ring is
    // an ellipse as wide as the wire and as long as the slant makes it, but for the bend of the wire beside the corner
    let arms = [v(-50.0, 14.0, 0.0), v(-50.0, -3.0, 0.0)].map(|arm| arm.unit().unwrap());
    let across = (arms[0] - arms[1]).unit().unwrap();
    let there = |edge: &&body::Edge| {
        let Segment { curve, start, end } = &edge.curve;
        [0.0, 0.3, 0.5, 1.0].iter().all(|part| {
            let off = curve.point(start + (end - start) * part) - v(90.0, 0.0, 0.0);
            off.length() < 5.0 && off.dot(across).abs() < 0.05
        })
    };
    let ring: f64 = topology.edges.iter().filter(there).map(|edge| edge.length).sum();
    let (minor, major) = (0.75, 0.75 / arms[0].dot(across));
    let steps = 100_000;
    let speed = |i: u32| {
        let (sin, cos) = (TAU * f64::from(i) / f64::from(steps)).sin_cos();
        (major * sin).hypot(minor * cos)
    };
    let right = (0..steps).map(speed).sum::<f64>() * TAU / f64::from(steps);
    assert!((ring - right).abs() < 1e-2 * right, "{ring} instead of {right}");
    file.comes_back().unwrap();
}
