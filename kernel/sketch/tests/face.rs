// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A flat face of a body as an area, and exact curves drawn again. Bodies and results are worked out by hand.

use body::{Edge, Face, Loop, Shapes, Topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Fault, Vec3};
use sketch::{Area, CurveKind, Drawing, area_of_face, areas};
use std::f64::consts::{PI, TAU};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

const SIZE: f64 = 800.0 - 9.0 * PI;

/// The upper side of a plate of 40 x 20 with a round hole of radius 3 around (10, 10), and its lower side. `lift` puts
/// a point of the plate, counted from its corner, into space.
fn plate(lift: impl Fn(Vec3) -> Vec3, out: Vec3, x: Vec3) -> (Shapes, Topology) {
    let mut topology = Topology::default();
    let mut shapes = Shapes::default();
    // The centre of the rest: (800 x 20 - 9 pi x 10) / size along x, and 10 along y, as for plate and hole.
    let centre = p((16000.0 - 90.0 * PI) / SIZE, 10.0, 0.0);
    for (number, height) in [(0, 5.0), (1, 0.0)] {
        let at = |x: f64, y: f64| lift(p(x, y, height));
        // The surface's own origin is somewhere on it, and both surfaces have the normal of the upper side.
        shapes.surfaces.push(Surface::Plane { frame: Frame::new(at(7.0, 3.0), out, x).unwrap() });
        let corners = [at(0.0, 0.0), at(40.0, 0.0), at(40.0, 20.0), at(0.0, 20.0)];
        let first = topology.edges.len() as u32;
        let ring = Curve::Circle { frame: Frame::new(at(10.0, 10.0), out, x).unwrap(), radius: 3.0 };
        let mut curves: Vec<Segment> = (0..4).map(|i| line(corners[i], corners[(i + 1) % 4])).collect();
        curves.push(Segment { curve: ring, start: 0.0, end: TAU });
        for curve in curves {
            let length = curve.length();
            topology.edges.push(Edge { curve, faces: vec![number], corners: None, length });
        }
        // Seen from outside the material lies on the left. Below, that is the other way round.
        let up = number == 0;
        let mut outer: Vec<(u32, bool)> = (first..first + 4).map(|edge| (edge, !up)).collect();
        if !up {
            outer.reverse();
        }
        topology.faces.push(Face {
            surface: number,
            reversed: !up,
            triangles: Vec::new(),
            loops: vec![Loop { outer: true, edges: outer }, Loop { outer: false, edges: vec![(first + 4, up)] }],
            area: SIZE,
            centre: lift(centre + p(0.0, 0.0, height)),
        });
    }
    (shapes, topology)
}

fn near(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-12, "{a:?}, by hand {b:?}");
}

/// Where each piece of the borders starts.
fn starts(area: &Area) -> Vec<Vec<Vec3>> {
    area.borders.iter().map(|border| border.iter().map(|(_, piece)| piece.start_point()).collect()).collect()
}

/// Twice the area to the left of a border, by many of its points.
fn turning(border: &sketch::Border) -> f64 {
    let along = |piece: &Segment, i: i32| piece.start + (piece.end - piece.start) * f64::from(i) / 64.0;
    let points: Vec<Vec3> =
        border.iter().flat_map(|(_, piece)| (0..64).map(|i| piece.curve.point(along(piece, i)))).collect();
    (0..points.len()).map(|i| points[i].cross(points[(i + 1) % points.len()]).z).sum()
}

#[test]
fn a_face_is_seen_from_outside_the_body() {
    let (shapes, topology) = plate(|p| p, Vec3::Z, Vec3::X);
    let (place, upper) = area_of_face(&shapes, &topology, 0).unwrap();
    // The place's origin is the point of the plane next to that of space, wherever the surface has its own.
    near(place.origin, p(0.0, 0.0, 5.0));
    near(place.z, Vec3::Z);
    near(place.x, Vec3::X);
    assert_eq!(upper.size, SIZE);
    near(upper.centre, p((16000.0 - 90.0 * PI) / SIZE, 10.0, 0.0));
    let numbers: Vec<Vec<u32>> =
        upper.borders.iter().map(|border| border.iter().map(|&(number, _)| number).collect()).collect();
    assert_eq!(numbers, [vec![0, 1, 2, 3], vec![4]]);
    let expected = [p(0.0, 0.0, 0.0), p(40.0, 0.0, 0.0), p(40.0, 20.0, 0.0), p(0.0, 20.0, 0.0)];
    starts(&upper)[0].iter().zip(expected).for_each(|(&start, by_hand)| near(start, by_hand));

    // Below, z points down and y stays, so x runs the other way.
    let (place, lower) = area_of_face(&shapes, &topology, 1).unwrap();
    near(place.origin, Vec3::ZERO);
    near(place.z, -Vec3::Z);
    near(place.x, -Vec3::X);
    near(place.y, Vec3::Y);
    let expected = [p(0.0, 0.0, 0.0), p(0.0, 20.0, 0.0), p(-40.0, 20.0, 0.0), p(-40.0, 0.0, 0.0)];
    starts(&lower)[0].iter().zip(expected).for_each(|(&start, by_hand)| near(start, by_hand));
    near(lower.centre, p((90.0 * PI - 16000.0) / SIZE, 10.0, 0.0));

    // Outer borders run counter-clockwise, holes clockwise.
    for area in [upper, lower] {
        assert!((turning(&area.borders[0]) - 1600.0).abs() < 1e-9);
        assert!((turning(&area.borders[1]) + 18.0 * PI).abs() < 0.1);
    }
}

#[test]
fn a_slanted_face_gets_a_level_x_axis() {
    // The plate turned around the x axis by the angle with the cosine 0.8 and the sine 0.6: its upper side looks
    // to -y.
    let lift = |q: Vec3| p(q.x, 0.8 * q.y - 0.6 * q.z, 0.6 * q.y + 0.8 * q.z);
    let (shapes, topology) = plate(lift, p(0.0, -0.6, 0.8), Vec3::X);
    let (place, area) = area_of_face(&shapes, &topology, 0).unwrap();
    near(place.origin, p(0.0, -3.0, 4.0));
    near(place.x, Vec3::X);
    near(place.y, p(0.0, 0.8, 0.6));
    near(area.centre, p((16000.0 - 90.0 * PI) / SIZE, 10.0, 0.0));
    assert!(area.borders.iter().flatten().all(|(_, piece)| piece.start_point().z == 0.0));
}

#[test]
fn the_borders_of_a_face_enclose_the_face() {
    let (shapes, topology) = plate(|p| p, Vec3::Z, Vec3::X);
    for face in 0..2 {
        let (_, area) = area_of_face(&shapes, &topology, face).unwrap();
        let mut drawing = Drawing::default();
        drawing.trace(&area.borders);
        // Four corners, and one point on the circle that is the hole.
        assert_eq!((drawing.points.len(), drawing.curves.len()), (5, 5));
        assert!(drawing.curves.iter().all(|curve| curve.reference && !curve.construction));
        for (curve, (_, piece)) in drawing.curves.iter().zip(area.borders.iter().flatten()) {
            let CurveKind::Exact { start, end, .. } = curve.kind else { panic!("{curve:?}") };
            near(drawing.points[start as usize], piece.start_point());
            near(drawing.points[end as usize], piece.end_point());
        }
        let found = areas(&drawing).unwrap();
        // The hole is an area too.
        assert_eq!(found.iter().map(|area| area.borders.len()).collect::<Vec<_>>(), [1, 2]);
        assert!((found[0].size - 9.0 * PI).abs() < 1e-9 && (found[1].size - SIZE).abs() < 1e-9);
        assert!((found[1].centre - area.centre).length() < 1e-9);
    }
}

#[test]
fn only_a_flat_face_is_an_area() {
    let (mut shapes, mut topology) = plate(|p| p, Vec3::Z, Vec3::X);
    let fault = |shapes: &Shapes, topology: &Topology, face| area_of_face(shapes, topology, face).unwrap_err().fault;
    assert_eq!(fault(&shapes, &topology, 2), Fault::Broken);
    // An edge that ends a hundredth of a millimetre above the face does not border it.
    topology.edges[0].curve = line(p(0.0, 0.0, 5.0), p(40.0, 0.0, 5.01));
    assert_eq!(fault(&shapes, &topology, 0), Fault::Broken);
    shapes.surfaces[0] = Surface::Sphere { frame: Frame::WORLD, radius: 5.0 };
    assert_eq!(fault(&shapes, &topology, 0), Fault::Refused);
}

/// The error of a cubic spline through evenly spaced points of a smooth closed curve is at most 5/384 h^4 times its
/// largest fourth derivative (Hall and Meyer, Optimal error bounds for cubic spline interpolation, 1976). The curve of a
/// sketch has a higher degree and stays below that bound too.
#[test]
fn a_closed_spline_through_points_of_a_circle_is_nearly_the_circle() {
    let (count, radius) = (24, 7.0);
    let mut drawing = Drawing::default();
    let step = TAU / f64::from(count);
    for i in 0..count {
        let (sin, cos) = (step * f64::from(i)).sin_cos();
        drawing.point(p(radius * cos, radius * sin, 0.0));
    }
    let kind = CurveKind::Fitted { points: (0..count as u32).collect(), closed: true, directions: [None, None] };
    drawing.curves.push(sketch::Curve { kind, construction: false, reference: false });
    let ring = drawing.segment(0).unwrap();
    let limit = 5.0 / 384.0 * step.powi(4) * radius;
    let mut worst = 0.0f64;
    for i in 0..1000 {
        let point = ring.curve.point(ring.start + (ring.end - ring.start) * f64::from(i) / 1000.0);
        worst = worst.max((point.length() - radius).abs());
    }
    assert!(worst > 0.0 && worst < limit, "{worst} mm off, at most {limit}");
    // Where it begins and ends it is as smooth as everywhere: the same direction and the same bend.
    let [start, end] = [ring.start, ring.end].map(|t| ring.curve.derivatives(t));
    assert!((start[0] - end[0]).length() < 1e-9, "{start:?} {end:?}");
    assert!((start[1] - end[1]).length() < 1e-9 && (start[2] - end[2]).length() < 1e-9, "{start:?} {end:?}");
}
