// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Axes of round things, centres, corners, and places where edges and planes meet.

use crate::{circle, close, line, plane, v};
use body::{Shapes, topology};
use feature::helpers::{
    axis_of, axis_of_curve, axis_square_to, axis_through, centre_of, centre_of_curve, corner_near, tip_of,
    where_edge_meets, where_edges_meet, where_planes_meet, where_two_planes_meet,
};
use feature::{cuboid, sphere};
use geom::{Curve, Frame, Segment, Surface};
use num::{Fault, Vec3};
use std::f64::consts::PI;

#[test]
fn axes() {
    let frame = Frame::new(v(1.0, 2.0, 3.0), v(1.0, 1.0, 1.0), Vec3::X).unwrap();
    let ring = Surface::Torus { frame, major: 5.0, minor: 1.0 };
    for surface in
        [Surface::Cylinder { frame, radius: 2.0 }, Surface::Cone { frame, radius: 2.0, half_angle: 0.2 }, ring]
    {
        let axis = axis_of(&surface).unwrap();
        assert_eq!((axis.origin, axis.direction), (frame.origin, frame.z));
    }
    for surface in [Surface::Plane { frame }, Surface::Sphere { frame, radius: 1.0 }] {
        assert_eq!(axis_of(&surface).unwrap_err().fault, Fault::Refused);
    }
    let axis = axis_of_curve(&circle(v(1.0, 2.0, 3.0), Vec3::Y, 4.0).curve).unwrap();
    assert_eq!((axis.origin, axis.direction), (v(1.0, 2.0, 3.0), Vec3::Y));
    let axis = axis_through(v(1.0, 0.0, 0.0), v(1.0, 0.0, -9.0)).unwrap();
    assert_eq!((axis.origin, axis.direction), (v(1.0, 0.0, 0.0), -Vec3::Z));
    assert_eq!(axis_through(Vec3::X, v(1.0, 0.0, 1e-6)).unwrap_err().fault, Fault::Refused);
    let up = axis_square_to(&Surface::Sphere { frame: Frame::WORLD, radius: 3.0 }, v(0.0, 8.0, 0.0)).unwrap();
    close(up.origin, v(0.0, 3.0, 0.0), 1e-12);
    close(up.direction, Vec3::Y, 1e-12);
}

#[test]
fn centres_tips_and_corners() {
    let frame = plane(v(1.0, 2.0, 3.0), Vec3::X);
    assert_eq!(centre_of(&Surface::Sphere { frame, radius: 1.0 }).unwrap(), frame.origin);
    assert_eq!(centre_of(&Surface::Torus { frame, major: 4.0, minor: 1.0 }).unwrap(), frame.origin);
    assert_eq!(centre_of(&Surface::Cylinder { frame, radius: 1.0 }).unwrap_err().fault, Fault::Refused);
    assert_eq!(centre_of_curve(&Curve::Ellipse { frame, major: 4.0, minor: 1.0 }).unwrap(), frame.origin);
    assert_eq!(centre_of_curve(&line(Vec3::ZERO, Vec3::X).curve).unwrap_err().fault, Fault::Refused);
    // 45 degrees: the tip lies one radius below
    let tip = tip_of(&Surface::Cone { frame, radius: 7.0, half_angle: PI / 4.0 }).unwrap();
    close(tip, v(-6.0, 2.0, 3.0), 1e-12);
    assert_eq!(tip_of(&Surface::Plane { frame }).unwrap_err().fault, Fault::Refused);
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &Frame::WORLD, v(2.0, 4.0, 6.0)).unwrap();
    let parts = topology(&shapes, &block).unwrap();
    close(corner_near(&parts, v(9.0, -9.0, 1.0)).unwrap(), v(1.0, -2.0, 3.0), 1e-12);
    let ball = sphere(&mut shapes, Vec3::ZERO, 3.0).unwrap();
    let parts = topology(&shapes, &ball).unwrap();
    assert_eq!(corner_near(&parts, Vec3::ZERO).unwrap_err().fault, Fault::Refused);
}

#[test]
fn where_edges_cross() {
    let one = line(Vec3::ZERO, v(10.0, 0.0, 0.0));
    close(where_edges_meet(&one, &line(v(4.0, -3.0, 0.0), v(4.0, 3.0, 0.0))).unwrap(), v(4.0, 0.0, 0.0), 1e-12);
    // Beyond the ends of both
    close(where_edges_meet(&one, &line(v(20.0, 5.0, 0.0), v(21.0, 6.0, 0.0))).unwrap(), v(15.0, 0.0, 0.0), 1e-12);
    for gap in [1e-4, 1.0] {
        let missed = where_edges_meet(&one, &line(v(4.0, -3.0, gap), v(4.0, 3.0, gap))).unwrap_err();
        assert_eq!(missed.fault, Fault::Refused);
        assert!(missed.to_string().contains(&format!("by {gap} mm")), "{missed}");
    }
    let beside = where_edges_meet(&one, &line(v(0.0, 2.0, 0.0), v(5.0, 2.0, 0.0))).unwrap_err();
    assert!(beside.to_string().contains("parallel, 2 mm apart"), "{beside}");
    // A line and a circle meet twice, and once where the edge has only one of the two places
    let round = circle(v(5.0, 0.0, 0.0), Vec3::Z, 3.0);
    assert_eq!(where_edges_meet(&one, &round).unwrap_err().fault, Fault::Refused);
    let half = line(v(5.0, 0.0, 0.0), v(9.0, 0.0, 0.0));
    close(where_edges_meet(&half, &round).unwrap(), v(8.0, 0.0, 0.0), 1e-9);
    let touching = line(v(0.0, 3.0, 0.0), v(1.0, 3.0, 0.0));
    close(where_edges_meet(&touching, &round).unwrap(), v(5.0, 3.0, 0.0), 1e-5);
    let above = where_edges_meet(&circle(v(5.0, 0.0, 2.0), Vec3::Z, 3.0), &round).unwrap_err();
    assert!(above.to_string().contains("by 2 mm"), "{above}");
    assert_eq!(where_edges_meet(&round, &round).unwrap_err().fault, Fault::Refused);
}

#[test]
fn where_planes_cross() {
    let far = v(3000.0, -4000.0, 2000.0);
    let all =
        [plane(far + Vec3::X, Vec3::X), plane(far, v(0.0, 1.0, 0.1)), plane(far + Vec3::Z * 2.0, v(0.3, 0.0, 1.0))];
    let found = where_planes_meet([&all[0], &all[1], &all[2]]).unwrap();
    for plane in &all {
        assert!((found - plane.origin).dot(plane.z).abs() < 1e-10);
    }
    let line = where_two_planes_meet(&all[0], &all[1]).unwrap();
    for along in [0.0, 100.0] {
        let p = line.origin + line.direction * along;
        assert!(all[..2].iter().all(|plane| (p - plane.origin).dot(plane.z).abs() < 1e-10));
    }
    // Three planes around one line, three that make a prism, and two parallel ones
    let around = [0.0f64, 1.0, 2.0].map(|angle| plane(Vec3::ZERO, v(angle.cos(), angle.sin(), 0.0)));
    let shared = where_planes_meet([&around[0], &around[1], &around[2]]).unwrap_err();
    assert!(shared.to_string().contains("share a whole line"), "{shared}");
    let beside = Frame { origin: around[2].z * 3.0, ..around[2] };
    let prism = where_planes_meet([&around[0], &around[1], &beside]).unwrap_err();
    // The steepest pair is the first and the last one; their line lies 3 / sin 2 * sin 1 mm beside the second plane
    let gap = 3.0 / 2f64.sin() * 1f64.sin();
    assert!(prism.fault == Fault::Refused && prism.to_string().contains(&format!("{gap:.11}")), "{prism}");
    let level = Frame { origin: around[0].z * 4.0, ..around[0] };
    let parallel = where_planes_meet([&around[0], &around[1], &level]).unwrap_err();
    assert!(parallel.to_string().contains("4 mm apart"), "{parallel}");
}

#[test]
fn an_edge_and_a_plane() {
    let level = plane(v(0.0, 0.0, 3.0), Vec3::Z);
    let steep = line(Vec3::ZERO, v(1.0, 0.0, 1.0));
    close(where_edge_meets(&steep, &level).unwrap()[0], v(3.0, 0.0, 3.0), 1e-12);
    let beside = where_edge_meets(&line(Vec3::ZERO, Vec3::X), &level).unwrap_err();
    assert!(beside.to_string().contains("3 mm away"), "{beside}");
    assert_eq!(where_edge_meets(&line(Vec3::Z * 3.0, v(1.0, 0.0, 3.0)), &level).unwrap_err().fault, Fault::Refused);
    // A circle that stands upright has two places at its height, one at its top, and none above
    let round = |height: f64| circle(v(0.0, 0.0, 3.0 - height), Vec3::Y, 5.0);
    let two = where_edge_meets(&round(3.0), &level).unwrap();
    assert_eq!(two.len(), 2);
    for p in &two {
        assert!((p.z - 3.0).abs() < 1e-9 && (p.x.abs() - 4.0).abs() < 1e-9, "{p:?}");
    }
    let one = where_edge_meets(&round(5.0), &level).unwrap();
    assert_eq!(one.len(), 1);
    close(one[0], v(0.0, 0.0, 3.0), 1e-4);
    let none = where_edge_meets(&round(7.0), &level).unwrap_err();
    assert!(
        none.fault == Fault::Refused && none.to_string().contains(" 2 mm") || none.to_string().contains("1.99999"),
        "{none}"
    );
    // Walking the other way turns the order around
    let round = round(3.0);
    let back = Segment { start: round.end, end: round.start, ..round };
    let other = where_edge_meets(&back, &level).unwrap();
    close(other[0], two[1], 1e-9);
}
