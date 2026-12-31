// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The skin of a body in bands of one value: areas against formulas, and pieces that the other functions take.

use body::{Body, Shapes, cut, examine, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use inspect::{Subject, Walls};
use num::{Fault, Result, Vec3};
use std::f64::consts::PI;

fn area(shapes: &Shapes, body: &Body) -> Result<f64> {
    if body.mesh.triangles.is_empty() {
        return Ok(0.0);
    }
    Ok(examine(shapes, body)?.1?.area)
}

#[test]
fn zones_of_a_ball() -> Result<()> {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 10.0)?;
    let faces = topology(&shapes, &ball)?;
    let subject = Subject::new(&shapes, &ball, &faces)?;
    // A slant of a to z lies at the height 10 sin a; the zone between two heights has the area 2 π r h
    let limits = [-30.0f64, 0.0, 10.0, 45.0].map(f64::to_radians);
    let bands = subject.bands(0.5, &limits, |spot| Ok(Some(spot.slant(Vec3::Z)?)))?;
    let mut heights = vec![-10.0];
    heights.extend(limits.iter().map(|limit| 10.0 * limit.sin()));
    heights.push(10.0);
    for (body, pair) in bands.bodies.iter().zip(heights.windows(2)) {
        let expected = 2.0 * PI * 10.0 * (pair[1] - pair[0]);
        let found = area(&shapes, body)?;
        assert!((found - expected).abs() < 1e-3 * expected, "{found} {expected}");
    }
    assert!(bands.without.mesh.triangles.is_empty());
    let wrong = subject.bands(0.5, &[1.0, 1.0], |_| Ok(None)).unwrap_err();
    assert_eq!(wrong.fault, Fault::Argument);
    Ok(())
}

#[test]
fn a_ring_and_a_drilled_block() -> Result<()> {
    let mut shapes = Shapes::default();
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Y }, 10.0, 3.0)?;
    let faces = topology(&shapes, &ring)?;
    let subject = Subject::new(&shapes, &ring, &faces)?;
    let bands = subject.bands(1.0, &[0.0], |spot| Ok(subject.bend(spot)?.map(|bend| bend.gauss())))?;
    // Inside and outside of the circle on which a ring bends one way only: 2 π r (π R ∓ 2 r)
    for (body, side) in bands.bodies.iter().zip([-1.0, 1.0]) {
        let expected = 2.0 * PI * 3.0 * (PI * 10.0 + side * 2.0 * 3.0);
        let found = area(&shapes, body)?;
        assert!((found - expected).abs() < 2e-3 * expected, "{found} {expected}");
    }
    let size = Vec3::new(40.0, 30.0, 10.0);
    let plate = cuboid(&mut shapes, &Frame { origin: size / 2.0, ..Frame::WORLD }, size)?;
    let end = |z| End { centre: Vec3::new(20.0, 18.0, z), radius: 8.0 };
    let bar = cone(&mut shapes, end(-1.0), end(11.0))?;
    let drilled = cut(&shapes, &plate, &[&bar])?;
    let faces = topology(&shapes, &drilled)?;
    let subject = Subject::new(&shapes, &drilled, &faces)?;
    let wall = |spot: &inspect::Spot| Ok(subject.wall(spot, Walls::Ray)?.map(|wall| wall.thickness));
    let bands = subject.bands(1.0, &[5.0, 8.0, 12.0], wall)?;
    let whole: f64 =
        bands.bodies.iter().chain([&bands.without]).map(|body| area(&shapes, body)).sum::<Result<f64>>()?;
    let expected = 2.0 * (40.0 * 30.0 + 30.0 * 10.0 + 40.0 * 10.0 - PI * 64.0) + 2.0 * PI * 8.0 * 10.0;
    assert!((whole - expected).abs() < 1e-3 * expected, "{whole} {expected}");
    Ok(())
}

#[test]
fn kinds_of_places() -> Result<()> {
    let mut shapes = Shapes::default();
    let bar = cone(&mut shapes, End { centre: Vec3::ZERO, radius: 5.0 }, End { centre: Vec3::Z * 20.0, radius: 5.0 })?;
    let faces = topology(&shapes, &bar)?;
    let subject = Subject::new(&shapes, &bar, &faces)?;
    let kinds = subject
        .sorted(0.5, 3, |spot| Ok(if spot.normal.z.abs() > 0.5 { 0 } else { 1 + usize::from(spot.normal.x > 0.0) }))?;
    // Both ends, and half of the wall each
    for (body, expected) in kinds.iter().zip([50.0 * PI, 100.0 * PI, 100.0 * PI]) {
        let found = area(&shapes, body)?;
        assert!((found - expected).abs() < 0.02 * expected, "{found} {expected}");
    }
    assert_eq!(subject.sorted(0.5, 1, |_| Ok(1)).unwrap_err().fault, Fault::Argument);
    Ok(())
}

#[test]
fn a_border_between_kinds_is_fine_also_with_a_wide_spacing() -> Result<()> {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 10.0)?;
    let faces = topology(&shapes, &ball)?;
    let subject = Subject::new(&shapes, &ball, &faces)?;
    let asked = std::cell::Cell::new(0);
    // A cap that is lower than the spacing is wide: 2 π r h with h = 3
    let kinds = subject.sorted(4.0, 2, |spot| {
        asked.set(asked.get() + 1);
        Ok(usize::from(spot.point.dot(Vec3::new(0.6, 0.0, 0.8)) > 7.0))
    })?;
    // A border of 45 mm that is 0.25 mm wide on each side
    for (body, expected) in kinds.iter().zip([340.0 * PI, 60.0 * PI]) {
        let found = area(&shapes, body)?;
        assert!((found - expected).abs() < 3.0, "{found} {expected}");
    }
    // Far from every facet was asked, or a wide spacing would be of no use.
    assert!(3 * asked.get() < ball.mesh.triangles.len(), "{} {}", asked.get(), ball.mesh.triangles.len());
    Ok(())
}
