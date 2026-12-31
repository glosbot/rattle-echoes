// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines of constant parameter through a point of a face, against lengths that are worked out by hand.

use body::{Body, Shapes, Topology, cut, topology};
use feature::{Axis, End, Extrude, cone, cuboid, extrude, face_lines, face_lines_at, face_place, sphere, torus};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Result, Vec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The number of the face that a point lies on.
fn face_at(shapes: &Shapes, body: &Body, topology: &Topology, p: Vec3) -> u32 {
    let on = |&face: &u32| face_place(shapes, body, topology, face, p).is_ok();
    (0..topology.faces.len() as u32).find(on).expect("a face at the point")
}

fn lines(shapes: &Shapes, body: &Body, p: Vec3) -> Result<[Vec<Segment>; 2]> {
    let topology = topology(shapes, body)?;
    face_lines(shapes, body, &topology, face_at(shapes, body, &topology, p), p)
}

fn lengths(lines: &[Vec<Segment>; 2]) -> [Vec<f64>; 2] {
    [0, 1].map(|way| lines[way].iter().map(Segment::length).collect())
}

fn same(found: &[f64], expected: &[f64]) {
    assert_eq!(found.len(), expected.len(), "{found:?} instead of {expected:?}");
    for (a, b) in found.iter().zip(expected) {
        assert!((a - b).abs() < 1e-6, "{found:?} instead of {expected:?}");
    }
}

fn pin(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

#[test]
fn on_a_plate_with_a_hole() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, at(40.0, 30.0, 4.0)).unwrap();
    let low = topology(&shapes, &plate)
        .unwrap()
        .corners
        .iter()
        .fold(at(1e9, 1e9, 1e9), |a, b| at(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)));
    // The hole has its middle 10 mm and 12 mm from the corner; the point lies 3 mm beside the middle along y
    let centre = low + at(10.0, 12.0, 0.0);
    let drill = pin(&mut shapes, centre - Vec3::Z, centre + Vec3::Z * 5.0, 5.0);
    let plate = cut(&shapes, &plate, &[&drill]).unwrap();
    let found = lines(&shapes, &plate, centre + at(20.0, 3.0, 4.0)).unwrap();
    let mut all = lengths(&found);
    all.iter_mut().for_each(|own| own.sort_by(f64::total_cmp));
    // One line meets the hole 4 mm before and behind its middle, the other one passes it
    let whole = all.iter().position(|own| own.len() == 1).unwrap();
    same(&all[whole], &[30.0]);
    same(&all[1 - whole], &[6.0, 26.0]);
}

#[test]
fn around_a_pin_with_a_cross_hole() {
    let mut shapes = Shapes::default();
    let body = pin(&mut shapes, Vec3::ZERO, at(0.0, 0.0, 40.0), 10.0);
    let drill = pin(&mut shapes, at(-20.0, 0.0, 20.0), at(20.0, 0.0, 20.0), 6.0);
    let body = cut(&shapes, &body, &[&drill]).unwrap();
    let p = at(10.0 * 1.2_f64.cos(), 10.0 * 1.2_f64.sin(), 20.0);
    let found = lines(&shapes, &body, p).unwrap();
    same(&lengths(&found)[0], &[40.0]);
    // Both mouths of the hole reach from -asin(0.6) to asin(0.6) around the pin
    let left = 10.0 * (PI - 2.0 * 0.6_f64.asin());
    same(&lengths(&found)[1], &[left, left]);
    assert!(found[1].iter().all(|piece| matches!(piece.curve, Curve::Circle { .. })));
    // Through the hole the straight line is divided
    let place = [0.0, 1.0];
    let topology = topology(&shapes, &body).unwrap();
    let face = face_at(&shapes, &body, &topology, p);
    let Surface::Cylinder { frame, .. } = &shapes.surfaces[topology.faces[face as usize].surface as usize] else {
        panic!("no round wall");
    };
    let turn = frame.x.x.atan2(frame.x.y) - PI / 2.0;
    let [along, _] = face_lines_at(&shapes, &body, &topology, face, [place[0] + turn, place[1]]).unwrap();
    same(&along.iter().map(Segment::length).collect::<Vec<_>>(), &[14.0, 14.0]);
}

#[test]
fn on_a_ball_a_ring_and_a_cone() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, at(5.0, 0.0, 0.0), 8.0).unwrap();
    let found = lengths(&lines(&shapes, &ball, at(5.0 + 4.8, 0.0, 6.4)).unwrap());
    same(&found[0], &[8.0 * PI]);
    same(&found[1], &[2.0 * PI * 4.8]);
    let pole = lengths(&lines(&shapes, &ball, at(5.0, 0.0, 8.0)).unwrap());
    same(&pole[0], &[8.0 * PI]);
    same(&pole[1], &[]);

    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 20.0, 5.0).unwrap();
    let found = lengths(&lines(&shapes, &ring, at(0.0, 23.0, 4.0)).unwrap());
    same(&found[0], &[10.0 * PI]);
    same(&found[1], &[46.0 * PI]);

    let tip = cone(&mut shapes, End { centre: Vec3::ZERO, radius: 6.0 }, End { centre: Vec3::Z * 8.0, radius: 0.0 });
    let tip = tip.unwrap();
    let found = lengths(&lines(&shapes, &tip, at(3.0, 0.0, 4.0)).unwrap());
    same(&found[0], &[10.0]);
    same(&found[1], &[6.0 * PI]);
    let top = lengths(&lines(&shapes, &tip, at(0.0, 0.0, 8.0)).unwrap());
    same(&top[0], &[10.0]);
    same(&top[1], &[]);
}

#[test]
fn the_line_follows_a_face_that_changes() {
    let mut shapes = Shapes::default();
    let make = |shapes: &mut Shapes, height: f64, radius: f64| pin(shapes, Vec3::ZERO, Vec3::Z * height, radius);
    let first = make(&mut shapes, 20.0, 5.0);
    let faces = topology(&shapes, &first).unwrap();
    let p = at(3.0, 4.0, 7.0);
    let face = face_at(&shapes, &first, &faces, p);
    let place = face_place(&shapes, &first, &faces, face, p).unwrap();
    let second = make(&mut shapes, 35.0, 10.0);
    let faces = topology(&shapes, &second).unwrap();
    let found = face_lines_at(&shapes, &second, &faces, face, place).unwrap();
    same(&lengths(&found)[0], &[35.0]);
    let middle = found[0][0].curve.point((found[0][0].start + found[0][0].end) / 2.0);
    assert!((middle - at(6.0, 8.0, 17.5)).length() < 1e-9);
    same(&lengths(&found)[1], &[20.0 * PI]);
}

#[test]
fn what_is_refused() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 8.0).unwrap();
    let faces = topology(&shapes, &ball).unwrap();
    let fault = |face: u32, p: Vec3| face_lines(&shapes, &ball, &faces, face, p).unwrap_err().fault;
    assert_eq!(fault(0, at(0.0, 0.0, 9.0)), Fault::Refused);
    assert_eq!(fault(7, at(0.0, 0.0, 8.0)), Fault::Argument);
    assert_eq!(fault(0, at(f64::NAN, 0.0, 8.0)), Fault::Argument);
    assert_eq!(face_lines_at(&shapes, &ball, &faces, 0, [0.0, 2.0]).unwrap_err().fault, Fault::Refused);
    assert_eq!(face_lines_at(&shapes, &ball, &faces, 0, [f64::INFINITY, 0.0]).unwrap_err().fault, Fault::Argument);
}

/// A closed smooth outline pushed up 20 mm: a wall that is one spline surface, closed around u, with its seam at +x.
fn drum(shapes: &mut Shapes) -> Body {
    let points = [(20.0, 0.0), (20.0, 10.0), (10.0, 18.0), (-12.0, 16.0), (-20.0, 0.0), (-12.0, -15.0)];
    let more = [(10.0, -17.0), (20.0, -10.0), (20.0, 0.0)];
    let points = points.into_iter().chain(more).map(|(x, y)| at(x, y, 0.0)).collect();
    let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 6.0, 6.0, 6.0].to_vec();
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    let borders = [vec![(0, Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 6.0 })]];
    let step = Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: 20.0, taper: [0.0; 2], solid: true };
    extrude(shapes, &step).unwrap()
}

/// 200 points on each line lie on the surface of the face and keep the parameter that names the line.
fn keep(shapes: &Shapes, body: &Body, p: Vec3) {
    let topology = topology(shapes, body).unwrap();
    let face = face_at(shapes, body, &topology, p);
    let surface = &shapes.surfaces[topology.faces[face as usize].surface as usize];
    let place = face_place(shapes, body, &topology, face, p).unwrap();
    let found = face_lines(shapes, body, &topology, face, p).unwrap();
    assert!(found.iter().all(|pieces| !pieces.is_empty()), "no line through {p:?}");
    let angles = match surface {
        Surface::Plane { .. } => [false; 2],
        Surface::Torus { .. } => [true; 2],
        Surface::Spline(_) => [false; 2],
        _ => [true, false],
    };
    let period = match surface {
        Surface::Spline(spline) if spline.is_closed_u() => Some(spline.domain_u().1 - spline.domain_u().0),
        _ => None,
    };
    for (way, pieces) in found.iter().enumerate() {
        for piece in pieces {
            for i in 0..200 {
                let t = piece.start + (piece.end - piece.start) * f64::from(i) / 199.0;
                let q = piece.curve.point(t);
                let foot = surface.nearest(q);
                assert!(foot.distance.abs() < 1e-6, "{q:?} lies {} beside the surface", foot.distance);
                // At a pole and in a tip every u gives the same point
                if way == 0 && angles[0] && (surface.point(foot.u + 1.0, foot.v) - q).length() < 1e-6 {
                    continue;
                }
                let mut apart = [foot.u, foot.v][way] - place[way];
                if angles[way] {
                    apart = apart.sin().atan2(apart.cos());
                } else if let (0, Some(period)) = (way, period) {
                    apart -= period * (apart / period).round();
                }
                assert!(apart.abs() < 1e-6, "parameter {way} of {q:?} is {apart} off");
            }
        }
    }
}

#[test]
fn the_points_keep_their_parameter() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, at(40.0, 30.0, 4.0)).unwrap();
    keep(&shapes, &plate, at(3.0, 4.0, 2.0));
    let round = pin(&mut shapes, at(1.0, 2.0, 3.0), at(1.0, 2.0, 33.0), 7.0);
    keep(&shapes, &round, at(1.0, 9.0, 10.0));
    let tip = cone(&mut shapes, End { centre: Vec3::ZERO, radius: 6.0 }, End { centre: Vec3::Z * 8.0, radius: 0.0 });
    keep(&shapes, &tip.unwrap(), at(0.0, 3.0, 4.0));
    let ball = sphere(&mut shapes, Vec3::ZERO, 8.0).unwrap();
    keep(&shapes, &ball, at(0.0, 4.8, 6.4));
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 20.0, 5.0).unwrap();
    keep(&shapes, &ring, at(0.0, 23.0, 4.0));
    let wall = drum(&mut shapes);
    let Surface::Spline(skin) = shapes.surfaces.iter().find(|s| matches!(s, Surface::Spline(_))).unwrap() else {
        panic!("no spline wall");
    };
    let p = skin.point(0.7, 0.3);
    keep(&shapes, &wall, p);
}

#[test]
fn over_the_seam_of_a_spline_and_the_start_of_a_circle() {
    let mut shapes = Shapes::default();
    let wall = drum(&mut shapes);
    let drill = pin(&mut shapes, at(0.0, -40.0, 10.0), at(0.0, 40.0, 10.0), 4.0);
    let holed = cut(&shapes, &wall, &[&drill]).unwrap();
    let faces = topology(&shapes, &holed).unwrap();
    let p = at(20.0, 0.0, 10.0);
    let face = face_at(&shapes, &holed, &faces, p);
    let found = face_lines(&shapes, &holed, &faces, face, p).unwrap();
    // Two holes leave two pieces, and the one through the seam is not divided there
    assert_eq!(found[1].len(), 2, "{:?}", lengths(&found));
    let through_seam = |piece: &&Segment| {
        (0..=2000).any(|i| {
            let t = piece.start + (piece.end - piece.start) * f64::from(i) / 2000.0;
            (piece.curve.point(t) - p).length() < 0.05
        })
    };
    assert_eq!(found[1].iter().filter(through_seam).count(), 1);
    let below = face_lines(&shapes, &holed, &faces, face, at(20.0, 0.0, 2.0)).unwrap();
    assert_eq!(below[1].len(), 1);
    assert!((below[1][0].curve.point(below[1][0].start) - below[1][0].curve.point(below[1][0].end)).length() < 1e-6);

    // Mouths at 90 and 270 degrees: the arc over the start of the circle is one piece
    let round = pin(&mut shapes, Vec3::ZERO, at(0.0, 0.0, 40.0), 10.0);
    let drill = pin(&mut shapes, at(0.0, -20.0, 20.0), at(0.0, 20.0, 20.0), 6.0);
    let round = cut(&shapes, &round, &[&drill]).unwrap();
    let found = lines(&shapes, &round, at(10.0, 0.0, 20.0)).unwrap();
    let arc = 10.0 * (PI - 2.0 * 0.6_f64.asin());
    same(&lengths(&found)[1], &[arc, arc]);
    assert!(found[1].iter().any(|piece| piece.start < 0.0 || piece.end > TAU));
}

/// A line that only touches a hole stays one piece, and a place in the hole still has its lines.
#[test]
fn beside_and_inside_a_hole() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, at(40.0, 30.0, 4.0)).unwrap();
    let drill = pin(&mut shapes, at(0.0, 0.0, -5.0), at(0.0, 0.0, 5.0), 5.0);
    let plate = cut(&shapes, &plate, &[&drill]).unwrap();
    let found = lines(&shapes, &plate, at(5.0, 9.0, 2.0)).unwrap();
    same(&lengths(&found)[0], &[30.0]);
    same(&lengths(&found)[1], &[40.0]);
    let faces = topology(&shapes, &plate).unwrap();
    let face = face_at(&shapes, &plate, &faces, at(10.0, 10.0, 2.0));
    let Surface::Plane { frame } = &shapes.surfaces[faces.faces[face as usize].surface as usize] else {
        panic!("no flat top");
    };
    let place = [-frame.origin.dot(frame.x), -frame.origin.dot(frame.y)];
    let found = face_lines_at(&shapes, &plate, &faces, face, place).unwrap();
    same(&lengths(&found)[0], &[10.0, 10.0]);
    same(&lengths(&found)[1], &[15.0, 15.0]);
}
