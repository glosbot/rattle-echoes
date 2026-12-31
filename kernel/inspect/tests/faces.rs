// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Slants, reach, depth, borders between faces, stripes and distances, against numbers worked out by hand.

use body::measure::Tree;
use body::{Body, Shapes, cut, join, topology};
use feature::{End, Radius, Rounding, cone, cuboid, fillet, sphere};
use geom::Frame;
use inspect::{Hull, Level, Smooth, Stripes, Subject};
use num::{Fault, Matrix, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low)
}

/// A block of 40 x 30 x 20 with a slot of 10 mm along y that is 14 mm deep and 18 mm wide in its lower 6 mm.
fn slotted(shapes: &mut Shapes) -> Result<Body> {
    let whole = block(shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0))?;
    let neck = block(shapes, Vec3::new(15.0, -1.0, 6.0), Vec3::new(25.0, 31.0, 21.0))?;
    let foot = block(shapes, Vec3::new(11.0, -1.0, 6.0), Vec3::new(29.0, 31.0, 12.0))?;
    cut(shapes, &whole, &[&neck, &foot])
}

#[test]
fn a_slot_with_a_foot() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = slotted(&mut shapes)?;
    let faces = topology(&shapes, &body)?;
    let subject = Subject::new(&shapes, &body, &faces)?;
    let hull = subject.hull()?;
    let up = Vec3::Z;
    let mut hidden = 0.0;
    for spot in subject.spots(1.0, None)? {
        let p = spot.point;
        // The hull is the whole block.
        let deep = p.x.min(40.0 - p.x).min(p.y).min(30.0 - p.y).min(p.z).min(20.0 - p.z);
        assert!((hull.depth(p) - deep).abs() < 1e-12, "{p:?}");
        assert!((hull.depth_along(p, up * 3.0)? - (20.0 - p.z)).abs() < 1e-12);
        if !subject.is_seen(&spot, up)? {
            hidden += spot.area;
        }
        let ceiling = p.z == 12.0;
        assert_eq!(spot.overhang(up)?, if ceiling || p.z == 0.0 { FRAC_PI_2 } else { 0.0 });
        let drop = if ceiling { 6.0 } else { 0.0 };
        assert!((subject.drop(&spot, up)? - drop).abs() < 1e-12);
        // A ball of 4 mm radius goes down the neck of 10 mm, but not one of 6 mm; none gets into the corners below
        if (p.z - 6.0).abs() < 1e-9 && p.x > 19.5 && p.x < 20.5 {
            assert!(subject.is_reached(&spot, up, 4.0)? && !subject.is_reached(&spot, up, 6.0)?, "{p:?}");
        }
    }
    // The bottom, the ceilings of the foot, its floor beside the neck and its upright walls; the ends of the block and the
    // sides are walls along the look.
    let expected = 40.0 * 30.0 + 2.0 * 4.0 * 30.0 + 2.0 * 4.0 * 30.0 + 2.0 * 6.0 * 30.0;
    // Places a millimetre apart count areas to about a part in a hundred.
    assert!((hidden - expected).abs() < 0.01 * expected, "{hidden} {expected}");
    Ok(())
}

#[test]
fn borders_of_a_rounded_step() -> Result<()> {
    let mut shapes = Shapes::default();
    let foot = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 10.0))?;
    let step = block(&mut shapes, Vec3::ZERO, Vec3::new(20.0, 30.0, 25.0))?;
    let sharp = join(&shapes, &[&foot, &step])?;
    let faces = topology(&shapes, &sharp)?;
    let top = |edge: &body::Edge| {
        let (a, b) = (edge.curve.start_point(), edge.curve.end_point());
        a.x == 20.0 && b.x == 20.0 && a.z == 25.0 && b.z == 25.0
    };
    let edge = faces.edges.iter().position(top).unwrap() as u32;
    {
        let subject = Subject::new(&shapes, &sharp, &faces)?;
        let mut hollow = 0;
        for seam in subject.seams()? {
            assert!((seam.kink.kink - FRAC_PI_2).abs() < 1e-12 && seam.gap.gap < 1e-12);
            assert_eq!(seam.level(&Smooth::default()), Level::Meets);
            hollow += usize::from(seam.kink.fold < 0.0);
        }
        assert_eq!(hollow, 1);
    }
    let radius = Radius::Constant(4.0);
    let rounding = Rounding { edges: vec![edge], radius, smooth: false };
    let body = fillet(&mut shapes, &sharp, &faces, &[rounding], false)?;
    let faces = topology(&shapes, &body)?;
    let subject = Subject::new(&shapes, &body, &faces)?;
    let smooth: Vec<_> = subject.seams()?.into_iter().filter(|seam| seam.kink.kink < 0.01).collect();
    assert_eq!(smooth.len(), 2);
    for seam in smooth {
        let jump = seam.jump.unwrap();
        assert!((jump.jump().unwrap() - 0.25).abs() < 1e-9, "{jump:?}");
        assert_eq!(seam.level(&Smooth::default()), Level::Tangent);
        assert_eq!(seam.level(&Smooth { jump: 0.26, ..Smooth::default() }), Level::Bends);
        // The stripes go on without a jump where the faces do
        let stripes = Stripes { eye: Vec3::new(1.0, 2.0, 3.0), axis: Vec3::Y, count: 40.0 };
        let [a, b] = seam.kink.sides.map(|spot| stripes.at(&spot));
        assert!((a? - b?).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn stripes_on_a_ball() -> Result<()> {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 10.0)?;
    let faces = topology(&shapes, &ball)?;
    let subject = Subject::new(&shapes, &ball, &faces)?;
    let stripes = Stripes { eye: Vec3::Z * 2.0, axis: Vec3::X, count: 18.0 };
    for turn in [0.0f64, 0.2, 0.5, -0.7] {
        // A mirror that turns by an angle turns the look by twice as much
        let spot = subject.spot(0, Vec3::new(10.0 * turn.sin(), 0.0, 10.0 * turn.cos()))?;
        let expected = 18.0 * (FRAC_PI_2 + 2.0 * turn) / PI;
        assert!((stripes.at(&spot)? - expected).abs() < 1e-9, "{turn}");
        assert_eq!(stripes.is_bright(&spot)?, (expected.floor() as i64) % 2 == 1);
    }
    let bad = Stripes { count: 0.0, ..stripes };
    let spot = subject.spot(0, Vec3::Z * 10.0)?;
    assert_eq!(bad.at(&spot).unwrap_err().fault, Fault::Argument);
    Ok(())
}

#[test]
fn a_ball_in_a_larger_one_and_a_mesh() -> Result<()> {
    let mut shapes = Shapes::default();
    let large = sphere(&mut shapes, Vec3::ZERO, 10.0)?;
    let small = sphere(&mut shapes, Vec3::ZERO, 6.0)?;
    let (outer, inner) = (topology(&shapes, &large)?, topology(&shapes, &small)?);
    let (outer, inner) = (Subject::new(&shapes, &large, &outer)?, Subject::new(&shapes, &small, &inner)?);
    // 2 mm beside the middle: from 2 to 6 mm of room
    let place = Matrix { origin: Vec3::X * 2.0, ..Matrix::IDENTITY };
    let map = inner.away_from(&outer, &place, 0.5)?;
    assert!((map.least().unwrap().value + 6.0).abs() < 0.01 && (map.most().unwrap().value + 2.0).abs() < 0.01);
    for reading in &map.readings {
        let expected = place.point(reading.spot.point).length() - 10.0;
        assert!((reading.value - expected).abs() < 1e-9);
    }
    let tree = Tree::new(&large.mesh)?;
    let rough = inner.away_from_mesh(&tree, &place, 0.5)?;
    for (a, b) in map.readings.iter().zip(&rough.readings) {
        assert!((a.value - b.value).abs() < 0.003);
    }
    let twice = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: Vec3::ZERO };
    assert_eq!(inner.away_from(&outer, &twice, 0.5).unwrap_err().fault, Fault::Refused);
    Ok(())
}

#[test]
fn hulls_with_many_points_in_one_plane() -> Result<()> {
    // A grid of 5 x 5 x 5 points: most lie on edges and sides of the cube
    let mut points = Vec::new();
    for i in 0..125 {
        points.push(Vec3::new((i % 5) as f64, (i / 5 % 5) as f64, (i / 25) as f64) * 0.1);
    }
    let hull = Hull::of(&points)?;
    let volume: f64 = hull.triangles.iter().map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0).sum();
    assert!((volume - 0.064).abs() < 1e-15, "{volume}");
    assert!((hull.depth(Vec3::new(0.2, 0.2, 0.1)) - 0.1).abs() < 1e-15);
    assert!((hull.depth(Vec3::new(0.2, 0.2, -0.3)) + 0.3).abs() < 1e-15);
    assert_eq!(Hull::of(&points[..25]).unwrap_err().fault, Fault::Refused);
    // A cone: its tip and its base
    let mut shapes = Shapes::default();
    let end = |z, radius| End { centre: Vec3::Z * z, radius };
    let body = cone(&mut shapes, end(0.0, 5.0), end(12.0, 0.0))?;
    let hull = Hull::of(&body.mesh.points)?;
    // From the middle of the base to the wall: 5 * 12 / 13
    assert!((hull.depth(Vec3::Z * 0.0)).abs() < 1e-12);
    let high = hull.depth_along(Vec3::ZERO, Vec3::Z)?;
    assert!((high - 12.0).abs() < 1e-9, "{high} {}", body.mesh.points.iter().map(|p| p.z).fold(0.0, f64::max));
    Ok(())
}
