// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Distances from a body and between two bodies, and the nearest places, against formulas.

mod help;

use body::measure::Tree;
use body::{Shapes, topology};
use feature::{Axis, End, cone, sphere, torus};
use help::*;
use inspect::Subject;
use num::{Fault, Matrix, Result, Vec3};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// How far a point is from a box of half the size `half` around the origin, below 0 inside.
fn from_box(p: Vec3, half: Vec3) -> f64 {
    let q = [p.x.abs() - half.x, p.y.abs() - half.y, p.z.abs() - half.z];
    let out = q.map(|x| x.max(0.0));
    let outside = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt();
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// A turn about the axis (1, 2, 2) / 3 by `angle`, and then a move.
fn turned(angle: f64, move_: Vec3) -> Matrix {
    let axis = v(1.0, 2.0, 2.0) / 3.0;
    let turn = |a: Vec3| a * angle.cos() + axis.cross(a) * angle.sin() + axis * (axis.dot(a) * (1.0 - angle.cos()));
    Matrix { x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z), origin: move_ }
}

#[test]
fn points_around_a_box_inside_and_outside() -> Result<()> {
    let half = v(5.0, 3.0, 2.0);
    let part = made(|s| block(s, -half, half))?;
    let subject = part.subject()?;
    let steps = [-7.0, -5.001, -5.0, -4.999, -3.0, -0.1, 0.0, 1.999, 2.001, 3.0, 3.5, 5.0, 5.5];
    for x in steps {
        for y in [-3.001, -3.0, -2.999, 0.0, 1.0, 4.0] {
            for z in [-2.0001, -1.0, 0.0, 1.9999, 2.0, 2.5] {
                let p = v(x, y, z);
                let away = subject.away(p)?;
                let expected = from_box(p, half);
                assert!((away.distance - expected).abs() < 1e-9, "{p:?} {away:?} {expected}");
                assert!(((away.nearest - p).length() - expected.abs()).abs() < 1e-9, "{p:?}");
            }
        }
    }
    Ok(())
}

#[test]
fn signs_beside_a_sharp_edge() -> Result<()> {
    // A blade with an angle of 4 degrees: a point just inside or outside of the edge is told apart.
    let angle: f64 = 4f64.to_radians();
    let blade = made(|s| prism(s, &[polygon(&[[0.0, 0.0], [30.0, 0.0], [30.0, 30.0 * angle.tan()]])], 0.0, 10.0))?;
    let subject = blade.subject()?;
    for s in [0.01f64, 0.1, 1.0, 5.0] {
        // On the middle line at the distance s from the edge: half the wall is s sin(a / 2) away.
        let inside = v(s * (angle / 2.0).cos(), s * (angle / 2.0).sin(), 5.0);
        let away = subject.away(inside)?;
        assert!((away.distance + s * (angle / 2.0).sin()).abs() < 1e-9, "{s} {away:?}");
        // Behind the tip, outside: the edge itself is nearest.
        let outside = v(-s, 0.0, 5.0);
        assert!((subject.away(outside)?.distance - s).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn spheres_rings_and_cones() -> Result<()> {
    let ball = made(|s| sphere(s, v(1.0, 2.0, 3.0), 10.0))?;
    let subject = ball.subject()?;
    for r in [0.0f64, 3.0, 9.999, 10.0, 10.001, 100.0] {
        let p = v(1.0, 2.0, 3.0) + v(2.0, 3.0, 6.0) / 7.0 * r;
        assert!((subject.away(p)?.distance - (r - 10.0)).abs() < 1e-9, "{r}");
    }
    let ring = made(|s| torus(s, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0))?;
    let subject = ring.subject()?;
    for p in [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(9.0, 1.0, 2.0), v(20.0, -5.0, 4.0), v(0.0, 0.0, 9.0)] {
        let tube = ((p.x.hypot(p.y) - 10.0).powi(2) + p.z * p.z).sqrt() - 3.0;
        assert!((subject.away(p)?.distance - tube).abs() < 1e-9, "{p:?}");
    }
    // A cone from r = 6 at z = 0 to the tip at z = 8: above the tip the tip is nearest.
    let tip =
        made(|s| cone(s, End { centre: Vec3::ZERO, radius: 6.0 }, End { centre: v(0.0, 0.0, 8.0), radius: 0.0 }))?;
    let subject = tip.subject()?;
    assert!((subject.away(v(0.0, 0.0, 11.0))?.distance - 3.0).abs() < 1e-9);
    // On the axis inside: the wall is (8 - z) * 0.6 away, the base z.
    for z in [0.5f64, 2.0, 3.0, 5.0, 7.0] {
        let expected = -((8.0 - z) * 0.6).min(z);
        assert!((subject.away(v(0.0, 0.0, z))?.distance - expected).abs() < 1e-9, "{z}");
    }
    Ok(())
}

#[test]
fn a_ball_in_a_tube_off_its_axis() -> Result<()> {
    let tube = made(|s| prism(s, &[circle([0.0, 0.0], 10.0, false), circle([0.0, 0.0], 8.0, true)], -5.0, 5.0))?;
    let ball = made(|s| sphere(s, Vec3::ZERO, 2.0))?;
    let (tube, ball) = (tube.subject()?, ball.subject()?);
    // The ball's middle at 4 from the axis: its places are 8 - rho from the hole.
    let place = Matrix { origin: Vec3::X * 4.0, ..Matrix::IDENTITY };
    let map = ball.away_from(&tube, &place, 0.25)?;
    for reading in &map.readings {
        let p = place.point(reading.spot.point);
        let rho = p.x.hypot(p.y);
        assert!((reading.value - (8.0 - rho)).abs() < 1e-9, "{p:?}");
    }
    let (least, most) = (map.least().expect("a place").value, map.most().expect("a place").value);
    assert!((least - 2.0).abs() < 0.01 && (most - 6.0).abs() < 0.01, "{least} {most}");
    Ok(())
}

#[test]
fn bodies_that_touch_and_overlap() -> Result<()> {
    let low = made(|s| block(s, Vec3::ZERO, v(10.0, 10.0, 10.0)))?;
    let other = made(|s| block(s, Vec3::ZERO, v(10.0, 10.0, 10.0)))?;
    let (low, other) = (low.subject()?, other.subject()?);
    // Set on top: the face that touches lies at 0, the top at 10.
    let map = other.away_from(&low, &Matrix { origin: v(0.0, 0.0, 10.0), ..Matrix::IDENTITY }, 2.0)?;
    let (least, most) = (map.least().expect("a place").value, map.most().expect("a place").value);
    assert!(least.abs() < 1e-9 && (most - 10.0).abs() < 1e-9, "{least} {most}");
    // Moved into it by 2 mm along x: places inside are below 0 down to -min of the margins.
    let place = Matrix { origin: v(8.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let map = other.away_from(&low, &place, 1.0)?;
    for reading in &map.readings {
        let p = place.point(reading.spot.point) - v(5.0, 5.0, 5.0);
        let expected = from_box(p, v(5.0, 5.0, 5.0));
        assert!((reading.value - expected).abs() < 1e-9, "{p:?} {} {expected}", reading.value);
    }
    assert!(map.least().expect("a place").value < -1.0);
    Ok(())
}

#[test]
fn a_turned_and_moved_body_and_what_is_refused() -> Result<()> {
    let big = made(|s| block(s, v(-20.0, -20.0, -20.0), v(20.0, 20.0, 20.0)))?;
    let small = made(|s| block(s, v(-1.0, -1.0, -1.0), v(1.0, 1.0, 1.0)))?;
    let (big, small) = (big.subject()?, small.subject()?);
    for angle in [0.3, 1.7, 3.0] {
        let place = turned(angle, v(3.0, -4.0, 5.0));
        let map = small.away_from(&big, &place, 0.5)?;
        for reading in &map.readings {
            let expected = from_box(place.point(reading.spot.point), v(20.0, 20.0, 20.0));
            assert!((reading.value - expected).abs() < 1e-9, "{angle} {}", reading.value);
        }
    }
    let mirror = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
    let twice = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: Vec3::ZERO };
    let sheared = Matrix { y: v(0.5, 1.0, 0.0), ..Matrix::IDENTITY };
    for place in [mirror, twice, sheared] {
        assert_eq!(small.away_from(&big, &place, 0.5).unwrap_err().fault, Fault::Refused);
        assert_eq!(small.away_of(&[Vec3::ZERO], &place).unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(small.away_from(&big, &Matrix::IDENTITY, 0.0).unwrap_err().fault, Fault::Argument);
    assert_eq!(small.away(v(f64::NAN, 0.0, 0.0)).unwrap_err().fault, Fault::Argument);
    Ok(())
}

#[test]
fn points_as_of_a_scan() -> Result<()> {
    let part = made(|s| sphere(s, Vec3::ZERO, 10.0))?;
    let subject = part.subject()?;
    let points = [v(0.0, 0.0, 11.0), v(6.0, 8.0, 0.0), v(3.0, 0.0, 4.0)];
    let place = turned(1.0, Vec3::ZERO);
    let found = subject.away_of(&points, &place)?;
    let expected = [1.0, 0.0, -5.0];
    for (away, expected) in found.iter().zip(expected) {
        assert!((away.distance - expected).abs() < 1e-9, "{away:?}");
    }
    assert!(subject.away_of(&[], &place)?.is_empty());
    Ok(())
}

#[test]
fn from_a_mesh_and_from_an_open_one() -> Result<()> {
    let big = made(|s| sphere(s, Vec3::ZERO, 10.0))?;
    let small = made(|s| sphere(s, Vec3::ZERO, 6.0))?;
    let small = small.subject()?;
    let tree = Tree::new(&big.body.mesh)?;
    let map = small.away_from_mesh(&tree, &Matrix::IDENTITY, 1.0)?;
    for reading in &map.readings {
        // The facets lie up to 0.002 mm inside the ball.
        assert!(reading.value <= -4.0 + 0.0021 && reading.value >= -4.0 - 0.0021, "{}", reading.value);
    }
    // A flat open mesh has no inside: nothing is below 0.
    let mut shapes = Shapes::default();
    let sheet = feature::extrude(
        &mut shapes,
        &feature::Extrude {
            place: geom::Frame::WORLD,
            borders: &[vec![(0, line(v(-20.0, 0.0, 0.0), v(20.0, 0.0, 0.0)))]],
            start: -20.0,
            end: 20.0,
            taper: [0.0; 2],
            solid: false,
        },
    )?;
    let flat = Tree::new(&sheet.mesh)?;
    let map = small.away_from_mesh(&flat, &Matrix::IDENTITY, 1.0)?;
    for reading in &map.readings {
        assert!((reading.value - reading.spot.point.y.abs()).abs() < 1e-9, "{}", reading.value);
    }
    // And beside a surface body the distance is never below 0.
    let faces = topology(&shapes, &sheet)?;
    let subject = Subject::new(&shapes, &sheet, &faces)?;
    for y in [-3.0, -0.5, 0.0, 2.0] {
        assert!((subject.away(v(1.0, y, 1.0))?.distance - y.abs()).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn the_nearest_place_on_a_spline_wall_and_in_a_hole() -> Result<()> {
    let rod = made(|s| prism(s, &[ellipse(10.0, 4.0)], 0.0, 30.0))?;
    let subject = rod.subject()?;
    // Straight out from the ends of the axes.
    for (p, expected) in [(v(13.0, 0.0, 15.0), 3.0), (v(0.0, -7.0, 15.0), 3.0), (v(0.0, 0.0, 15.0), 4.0)] {
        let near = subject.nearest(p)?;
        assert!((near.distance - expected).abs() < 1e-9, "{p:?} {near:?}");
    }
    // Along the normal of the ellipse at any parameter.
    for t in [0.3f64, 0.9, 2.5, 4.0] {
        let foot = v(10.0 * t.cos(), 4.0 * t.sin(), 10.0);
        let out = v(t.cos() / 10.0, t.sin() / 4.0, 0.0).unit().expect("a normal");
        let near = subject.nearest(foot + out * 2.0)?;
        assert!((near.distance - 2.0).abs() < 1e-9 && (near.point - foot).length() < 1e-6, "{t} {near:?}");
    }
    Ok(())
}

#[test]
fn the_nearest_place_is_on_the_face_and_not_on_its_surface() -> Result<()> {
    // A quarter of a plate with a rounded corner: the circle of the corner goes on where there is no face.
    let part = made(|s| {
        let plate = block(s, Vec3::ZERO, v(20.0, 20.0, 4.0))?;
        let drill = prism(s, &[circle([20.0, 20.0], 8.0, false)], -1.0, 5.0)?;
        without(s, &plate, &[&drill])
    })?;
    let subject = part.subject()?;
    // Outside the corner of the plate: the circle would be nearer than the face, the corners of the cut are.
    let p = v(24.0, 16.0, 2.0);
    let near = subject.nearest(p)?;
    assert!((near.point - v(20.0, 12.0, 2.0)).length() < 1e-6, "{near:?}");
    assert!((near.distance - (16.0f64 + 16.0).sqrt()).abs() < 1e-9);
    Ok(())
}

#[test]
fn far_from_the_origin() -> Result<()> {
    let shift = v(1e5, 1e5, -1e5);
    let part = made(|s| block(s, shift, shift + v(10.0, 10.0, 10.0)))?;
    let subject = part.subject()?;
    for p in [v(5.0, 5.0, 12.0), v(5.0, 5.0, 9.0), v(-3.0, -4.0, 5.0)] {
        let expected = from_box(p - v(5.0, 5.0, 5.0), v(5.0, 5.0, 5.0));
        assert!((subject.away(shift + p)?.distance - expected).abs() < 1e-9, "{p:?}");
    }
    Ok(())
}

#[test]
fn a_body_within_a_body_both_ways() -> Result<()> {
    let outer = made(|s| block(s, Vec3::ZERO, v(20.0, 20.0, 20.0)))?;
    let inner = made(|s| block(s, v(5.0, 5.0, 5.0), v(15.0, 15.0, 15.0)))?;
    let (outer, inner) = (outer.subject()?, inner.subject()?);
    let within = inner.away_from(&outer, &Matrix::IDENTITY, 1.0)?;
    assert!(within.readings.iter().all(|r| (r.value + 5.0).abs() < 1e-9));
    let around = outer.away_from(&inner, &Matrix::IDENTITY, 1.0)?;
    let least = around.least().expect("a place").value;
    let most = around.most().expect("a place").value;
    assert!((least - 5.0).abs() < 1e-9, "{least}");
    // A place about 1 mm from a corner of the outer block is about sqrt(3) * 5 from the inner one.
    assert!(most > 7.0 && most < 75f64.sqrt() + 1e-9, "{most}");
    Ok(())
}

#[test]
fn nearest_places_agree_with_the_facets_everywhere() -> Result<()> {
    // Rounded and hollow bodies, points all around them: the exact distance and that to the facets differ by no more
    // than the facets lie beside the surfaces.
    let part = made(|s| {
        let body = prism(s, &[ellipse(12.0, 5.0), circle([3.0, 0.0], 2.0, true)], 0.0, 8.0)?;
        let faces = topology(s, &body)?;
        let rims: Vec<u32> =
            (0..faces.edges.len() as u32).filter(|&e| faces.edges[e as usize].curve.start_point().z > 7.0).collect();
        let rounding = feature::Rounding { edges: rims, radius: feature::Radius::Constant(1.0), smooth: false };
        feature::fillet(s, &body, &faces, &[rounding], false)
    })?;
    let subject = part.subject()?;
    let tree = Tree::new(&part.body.mesh)?;
    let mut seed = 12345u64;
    let mut random = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    for i in 0..1500 {
        let p = v(30.0 * random() - 15.0, 16.0 * random() - 8.0, 14.0 * random() - 3.0);
        let exact = subject.nearest(p)?.distance;
        let rough = tree.nearest(p).distance;
        assert!((exact - rough).abs() <= 0.0025, "{i} {p:?} {exact} {rough}");
    }
    Ok(())
}
