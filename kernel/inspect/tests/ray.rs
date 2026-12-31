// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rays, curves and the first place met, on bodies whose numbers are worked out by hand.

use body::{Body, Shapes, cut, join, measure, topology};
use feature::{Axis, End, Extrude, Radius, Rounding, cone, cuboid, extrude, fillet, moved, sphere, torus, turn};
use geom::{Curve, Frame, Segment, Spline};
use inspect::{Meet, Passes, Subject};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::{PI, TAU};

const IN: Passes = Passes::In;
const OUT: Passes = Passes::Out;
const TOUCH: Passes = Passes::Touches;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low)
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// Runs `check` on a subject of the body.
fn with<T>(shapes: &Shapes, body: &Body, check: impl FnOnce(&Subject) -> Result<T>) -> Result<T> {
    let faces = topology(shapes, body)?;
    check(&Subject::new(shapes, body, &faces)?)
}

/// The places and what happens there, to `tolerance`.
#[track_caller]
fn expect(meets: &[Meet], expected: &[(f64, Passes)], tolerance: f64) {
    let found: Vec<(f64, Passes)> = meets.iter().map(|m| (m.t, m.passes)).collect();
    assert_eq!(found.len(), expected.len(), "{meets:?}");
    for ((t, passes), (want, how)) in found.iter().zip(expected) {
        assert!((t - want).abs() <= tolerance && passes == how, "{found:?} instead of {expected:?}");
    }
}

#[test]
fn through_the_faces_of_a_block() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(40.0, 30.0, 10.0))?;
    with(&shapes, &body, |subject| {
        let meets = subject.ray(v(-5.0, 4.0, 3.0), Vec3::X)?;
        expect(&meets, &[(5.0, IN), (45.0, OUT)], 1e-12);
        assert_eq!(meets[0].faces.len(), 1);
        assert!((meets[0].faces[0].normal + Vec3::X).length() < 1e-12);
        assert!((meets[1].point - v(40.0, 4.0, 3.0)).length() < 1e-12);
        // Slanted: the direction (3, 4, 0) enters at y = 0 and leaves at y = 30.
        let meets = subject.ray(v(-6.0, -8.0, 5.0), v(3.0, 4.0, 0.0))?;
        expect(&meets, &[(10.0, IN), (47.5, OUT)], 1e-12);
        Ok(())
    })
}

#[test]
fn through_a_cylinder_at_every_angle_also_its_seam() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 20.0), 5.0)?;
    with(&shapes, &body, |subject| {
        for degree in (0..360).step_by(15) {
            let way = v(f64::from(degree).to_radians().cos(), f64::from(degree).to_radians().sin(), 0.0);
            let meets = subject.ray(way * -12.0 + v(0.0, 0.0, 7.0), way)?;
            expect(&meets, &[(7.0, IN), (17.0, OUT)], 1e-9);
            let first = subject.first(way * -12.0 + v(0.0, 0.0, 7.0), way)?;
            assert!((first.expect("a hit").0 - 7.0).abs() < 1e-9);
        }
        // Along the axis: the two ends.
        expect(&subject.ray(v(0.0, 0.0, 30.0), -Vec3::Z)?, &[(10.0, IN), (30.0, OUT)], 1e-9);
        // Along the wall, at x = 5: it runs in the face and touches.
        let meets = subject.ray(v(5.0, 0.0, -3.0), Vec3::Z)?;
        assert_eq!(meets.len(), 1, "{meets:?}");
        assert!((meets[0].t - 3.0).abs() < 2e-6 && (meets[0].until.expect("a way") - 23.0).abs() < 2e-6, "{meets:?}");
        assert_eq!(meets[0].passes, TOUCH);
        Ok(())
    })
}

#[test]
fn touching_and_nearly_touching_a_cylinder_outside() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 20.0), 5.0)?;
    with(&shapes, &body, |subject| {
        for degree in [0.0_f64, 17.0, 90.0, 200.0] {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let turn = turn(&axis, degree.to_radians())?;
            let at = |x, y| turn.vector(v(x, y, 7.0));
            let way = turn.vector(Vec3::X);
            expect(&subject.ray(at(-12.0, 5.0), way)?, &[(12.0, TOUCH)], 1e-5);
            assert!(subject.ray(at(-12.0, 5.001), way)?.is_empty(), "{degree}");
            assert!(subject.ray(at(-12.0, 5.00001), way)?.is_empty(), "{degree}");
            assert_eq!(subject.first(at(-12.0, 5.001), way)?, None);
            // Inside by d: the chord of a circle of radius 5 has the half length sqrt(10 d - d²).
            for d in [1e-3, 1e-5] {
                let half = f64::sqrt(10.0 * d - d * d);
                let meets = subject.ray(at(-12.0, 5.0 - d), way)?;
                expect(&meets, &[(12.0 - half, IN), (12.0 + half, OUT)], 1e-7);
                let first = subject.first(at(-12.0, 5.0 - d), way)?.expect("a grazing ray hits");
                assert!((first.0 - (12.0 - half)).abs() < 1e-7, "{degree} {d} {}", first.0);
            }
        }
        Ok(())
    })
}

#[test]
fn inside_a_hole_touching_and_crossing_its_wall() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-20.0, -20.0, 0.0), v(20.0, 20.0, 10.0))?;
    let bar = rod(&mut shapes, v(0.0, 0.0, -2.0), v(0.0, 0.0, 12.0), 5.0)?;
    let body = cut(&shapes, &plate, &[&bar])?;
    with(&shapes, &body, |subject| {
        // Tangent to the hole from inside the material: in, touch, out.
        expect(&subject.ray(v(-30.0, 5.0, 4.0), Vec3::X)?, &[(10.0, IN), (30.0, TOUCH), (50.0, OUT)], 1e-5);
        // Just beside the wall of the hole, in the material: two faces only.
        expect(&subject.ray(v(-30.0, 5.001, 4.0), Vec3::X)?, &[(10.0, IN), (50.0, OUT)], 1e-9);
        // Just inside the hole: four.
        let half = (10.0 * 1e-4 - 1e-8_f64).sqrt();
        let want = [(10.0, IN), (30.0 - half, OUT), (30.0 + half, IN), (50.0, OUT)];
        expect(&subject.ray(v(-30.0, 4.9999, 4.0), Vec3::X)?, &want, 1e-7);
        // From the axis of the hole outwards.
        let meets = subject.ray(v(0.0, 0.0, 4.0), Vec3::Y)?;
        expect(&meets, &[(5.0, IN), (20.0, OUT)], 1e-9);
        let first = subject.first(v(0.0, 0.0, 4.0), Vec3::Y)?.expect("a hit");
        assert!((first.0 - 5.0).abs() < 1e-9 && (first.1.normal + Vec3::Y).length() < 1e-6);
        Ok(())
    })
}

#[test]
fn a_ball_its_poles_and_touching_it() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = sphere(&mut shapes, v(1.0, 2.0, 3.0), 7.0)?;
    with(&shapes, &body, |subject| {
        // Along every axis through the middle, so also through both poles.
        for way in [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::Z, v(1.0, 1.0, 1.0)] {
            let unit = way.unit().ok_or_else(|| Error::broken("no way"))?;
            let origin = v(1.0, 2.0, 3.0) - unit * 20.0;
            expect(&subject.ray(origin, way)?, &[(13.0, IN), (27.0, OUT)], 1e-9);
        }
        expect(&subject.ray(v(-20.0, 2.0, 10.0), Vec3::X)?, &[(21.0, TOUCH)], 1e-5);
        assert!(subject.ray(v(-20.0, 2.0, 10.001), Vec3::X)?.is_empty());
        // The pole is where the z axis leaves: a ray that touches there.
        expect(&subject.ray(v(-20.0, 2.0, -4.0), Vec3::X)?, &[(21.0, TOUCH)], 1e-5);
        for d in [1e-3, 1e-5] {
            let half = f64::sqrt(14.0 * d - d * d);
            let meets = subject.ray(v(-20.0, 2.0, 10.0 - d), Vec3::X)?;
            expect(&meets, &[(21.0 - half, IN), (21.0 + half, OUT)], 1e-7);
            let first = subject.first(v(-20.0, 2.0, 10.0 - d), Vec3::X)?.expect("a grazing ray hits");
            assert!((first.0 - (21.0 - half)).abs() < 1e-7, "{d} {}", first.0);
        }
        Ok(())
    })
}

#[test]
fn a_cone_through_its_wall_and_its_tip() -> Result<()> {
    let mut shapes = Shapes::default();
    // Radius 10 at the bottom, the tip 20 mm up: at height h the radius is 10 - h/2.
    let body =
        cone(&mut shapes, End { centre: Vec3::ZERO, radius: 10.0 }, End { centre: v(0.0, 0.0, 20.0), radius: 0.0 })?;
    with(&shapes, &body, |subject| {
        expect(&subject.ray(v(-30.0, 0.0, 10.0), Vec3::X)?, &[(25.0, IN), (35.0, OUT)], 1e-9);
        // Through the tip, level: it only touches.
        expect(&subject.ray(v(-30.0, 0.0, 20.0), Vec3::X)?, &[(30.0, TOUCH)], 1e-5);
        // Down through the tip to the base: 20 mm of material.
        expect(&subject.ray(v(0.0, 0.0, 30.0), -Vec3::Z)?, &[(10.0, IN), (30.0, OUT)], 1e-5);
        expect(&subject.ray(v(0.0, 0.0, -5.0), Vec3::Z)?, &[(5.0, IN), (25.0, OUT)], 1e-5);
        Ok(())
    })
}

#[test]
fn four_places_through_a_ring() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0)?;
    with(&shapes, &body, |subject| {
        let want = [(17.0, IN), (23.0, OUT), (37.0, IN), (43.0, OUT)];
        for way in [Vec3::X, -Vec3::Y, v(0.6, 0.8, 0.0)] {
            expect(&subject.ray(way * -30.0, way)?, &want, 1e-9);
        }
        // Above the middle plane by 1.5: the tube has the half width sqrt(9 - 2.25).
        let half = 6.75_f64.sqrt();
        let want = [(20.0 - half, IN), (20.0 + half, OUT), (40.0 - half, IN), (40.0 + half, OUT)];
        expect(&subject.ray(v(-30.0, 0.0, 1.5), Vec3::X)?, &want, 1e-9);
        // Touching the top of the tube on both sides.
        expect(&subject.ray(v(-30.0, 0.0, 3.0), Vec3::X)?, &[(20.0, TOUCH), (40.0, TOUCH)], 1e-4);
        // Along the axis, through the middle of the ring: nothing.
        assert!(subject.ray(v(0.0, 0.0, -30.0), Vec3::Z)?.is_empty());
        Ok(())
    })
}

/// A block with a bent top: from (20, 10) over (10, 13) to (0, 10), 8 mm high.
fn bent_block(shapes: &mut Shapes) -> Result<Body> {
    let top = Spline::through(&[v(20.0, 10.0, 0.0), v(10.0, 13.0, 0.0), v(0.0, 10.0, 0.0)], None, None)
        .map_err(Error::limit)?;
    let (start, end) = top.domain();
    let line = |a: Vec3, b: Vec3| {
        let way = (b - a).unit().expect("a side");
        Segment { curve: Curve::Line { origin: a, direction: way }, start: 0.0, end: (b - a).length() }
    };
    let border = vec![
        (0, line(Vec3::ZERO, v(20.0, 0.0, 0.0))),
        (1, line(v(20.0, 0.0, 0.0), v(20.0, 10.0, 0.0))),
        (2, Segment { curve: Curve::Spline(std::sync::Arc::new(top)), start, end }),
        (3, line(v(0.0, 10.0, 0.0), Vec3::ZERO)),
    ];
    let step = Extrude { place: Frame::WORLD, borders: &[border], start: 0.0, end: 8.0, taper: [0.0; 2], solid: true };
    extrude(shapes, &step)
}

#[test]
fn a_spline_face() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = bent_block(&mut shapes)?;
    with(&shapes, &body, |subject| {
        // Down the middle: the spline goes through (10, 13) there.
        expect(&subject.ray(v(10.0, 30.0, 4.0), -Vec3::Y)?, &[(17.0, IN), (30.0, OUT)], 1e-9);
        let first = subject.first(v(10.0, 30.0, 4.0), -Vec3::Y)?.expect("a hit");
        assert!((first.0 - 17.0).abs() < 1e-9 && (first.1.normal - Vec3::Y).length() < 1e-6, "{first:?}");
        // Over the sides, across the spline at its middle point, tangent there: it touches.
        expect(&subject.ray(v(-10.0, 13.0, 4.0), Vec3::X)?, &[(20.0, TOUCH)], 1e-4);
        Ok(())
    })
}

#[test]
fn edges_and_corners() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0))?;
    with(&shapes, &body, |subject| {
        // Through the edge x = 0, z = 10 and the edge x = 10, z = 0, at 45 degrees.
        let meets = subject.ray(v(-5.0, 5.0, 15.0), v(1.0, 0.0, -1.0))?;
        let root = 2.0_f64.sqrt();
        expect(&meets, &[(5.0 * root, IN), (15.0 * root, OUT)], 2e-6);
        assert_eq!((meets[0].faces.len(), meets[1].faces.len()), (2, 2));
        // Corner to opposite corner.
        let meets = subject.ray(v(-2.0, -2.0, -2.0), v(1.0, 1.0, 1.0))?;
        let root = 3.0_f64.sqrt();
        expect(&meets, &[(2.0 * root, IN), (12.0 * root, OUT)], 2e-6);
        assert_eq!((meets[0].faces.len(), meets[1].faces.len()), (3, 3));
        // Touching an edge from outside.
        let meets = subject.ray(v(-5.0, 5.0, 5.0), v(1.0, 0.0, 1.0))?;
        expect(&meets, &[(5.0 * 2.0_f64.sqrt(), TOUCH)], 2e-6);
        // Along an edge: one meet with a way, on both faces.
        let meets = subject.ray(v(-5.0, 0.0, 0.0), Vec3::X)?;
        assert_eq!(meets.len(), 1, "{meets:?}");
        assert!((meets[0].t - 5.0).abs() < 2e-6 && (meets[0].until.expect("a way") - 15.0).abs() < 2e-6);
        assert!(meets[0].passes == TOUCH && meets[0].faces.len() >= 2, "{meets:?}");
        // Along a face.
        let meets = subject.ray(v(-5.0, 5.0, 10.0), Vec3::X)?;
        assert!((meets[0].t - 5.0).abs() < 2e-6 && (meets[0].until.expect("a way") - 15.0).abs() < 2e-6, "{meets:?}");
        // The diagonal of a face.
        let meets = subject.ray(v(-5.0, -5.0, 10.0), v(1.0, 1.0, 0.0))?;
        let root = 2.0_f64.sqrt();
        assert_eq!(meets.len(), 1, "{meets:?}");
        assert!((meets[0].t - 5.0 * root).abs() < 2e-6 && (meets[0].until.expect("a way") - 15.0 * root).abs() < 2e-6);
        Ok(())
    })
}

#[test]
fn a_slit_of_a_thousandth() -> Result<()> {
    let mut shapes = Shapes::default();
    let whole = block(&mut shapes, Vec3::ZERO, v(20.0, 10.0, 10.0))?;
    let slit = block(&mut shapes, v(10.0, -1.0, 2.0), v(10.001, 11.0, 11.0))?;
    let body = cut(&shapes, &whole, &[&slit])?;
    with(&shapes, &body, |subject| {
        let want = [(5.0, IN), (15.0, OUT), (15.001, IN), (25.0, OUT)];
        expect(&subject.ray(v(-5.0, 5.0, 5.0), Vec3::X)?, &want, 1e-9);
        // Below the floor of the slit, the block is whole.
        expect(&subject.ray(v(-5.0, 5.0, 1.0), Vec3::X)?, &[(5.0, IN), (25.0, OUT)], 1e-9);
        // Down the slit: it is open at the top and ends at the floor.
        expect(&subject.ray(v(10.0005, 5.0, 20.0), -Vec3::Z)?, &[(18.0, IN), (20.0, OUT)], 1e-9);
        let first = subject.first(v(10.0005, 5.0, 5.0), Vec3::X)?.expect("a hit");
        assert!((first.0 - 0.0005).abs() < 1e-9, "{first:?}");
        Ok(())
    })
}

#[test]
fn from_inside_on_the_skin_and_on_an_edge() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0))?;
    with(&shapes, &body, |subject| {
        expect(&subject.ray(v(5.0, 5.0, 5.0), Vec3::X)?, &[(5.0, OUT)], 1e-9);
        // Beginning on the skin, going in: in at 0 and out at 10.
        expect(&subject.ray(v(0.0, 5.0, 5.0), Vec3::X)?, &[(0.0, IN), (10.0, OUT)], 1e-9);
        // Going out from the skin.
        expect(&subject.ray(v(0.0, 5.0, 5.0), -Vec3::X)?, &[(0.0, OUT)], 1e-9);
        // On an edge, going in.
        let meets = subject.ray(v(0.0, 5.0, 0.0), v(1.0, 0.0, 1.0))?;
        expect(&meets, &[(0.0, IN), (10.0 * 2.0_f64.sqrt(), OUT)], 2e-6);
        // On a corner, along the diagonal.
        let meets = subject.ray(Vec3::ZERO, v(1.0, 1.0, 1.0))?;
        expect(&meets, &[(0.0, IN), (10.0 * 3.0_f64.sqrt(), OUT)], 2e-6);
        // `first` begins in front of the origin.
        let first = subject.first(v(0.0, 5.0, 5.0), Vec3::X)?.expect("a hit");
        assert!((first.0 - 10.0).abs() < 1e-9, "{first:?}");
        Ok(())
    })
}

#[test]
fn between_two_distances_and_behind_the_origin() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0))?;
    with(&shapes, &body, |subject| {
        let origin = v(5.0, 5.0, 5.0);
        let all = subject.ray_between(origin, Vec3::X, f64::NEG_INFINITY, f64::INFINITY)?;
        expect(&all, &[(-5.0, IN), (5.0, OUT)], 1e-9);
        expect(&subject.ray_between(origin, Vec3::X, -100.0, 0.0)?, &[(-5.0, IN)], 1e-9);
        assert!(subject.ray_between(origin, Vec3::X, -1.0, 1.0)?.is_empty());
        assert!(subject.ray_between(origin, Vec3::X, 1.0, 1.0)?.is_empty());
        assert!(subject.ray_between(origin, Vec3::X, 100.0, f64::INFINITY)?.is_empty());
        Ok(())
    })
}

#[test]
fn a_long_way_from_the_world() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0))?;
    let away = Matrix { origin: v(1e5, -1e5, 1e5), ..Matrix::IDENTITY };
    let body = moved(&mut shapes, &body, &away)?;
    with(&shapes, &body, |subject| {
        let origin = v(1e5 - 5.0, -1e5 + 5.0, 1e5 + 5.0);
        expect(&subject.ray(origin, Vec3::X)?, &[(5.0, IN), (15.0, OUT)], 1e-8);
        // And from the world's origin to the far body, aimed at its middle.
        let middle = v(1e5 + 5.0, -1e5 + 5.0, 1e5 + 5.0);
        let meets = subject.ray(Vec3::ZERO, middle)?;
        assert_eq!(meets.len(), 2, "{meets:?}");
        // The diagonal through the cube is nearly its space diagonal, 10 sqrt 3.
        let inside = meets[1].t - meets[0].t;
        assert!((inside - 10.0 * 3.0_f64.sqrt()).abs() < 1e-3, "{inside}");
        let first = subject.first(origin, Vec3::X)?.expect("a hit");
        assert!((first.0 - 5.0).abs() < 1e-8, "{first:?}");
        Ok(())
    })
}

#[test]
fn a_tiny_body_and_a_long_thin_one() -> Result<()> {
    let mut shapes = Shapes::default();
    let tiny = block(&mut shapes, Vec3::ZERO, v(0.05, 0.05, 0.05))?;
    with(&shapes, &tiny, |subject| {
        expect(&subject.ray(v(-1.0, 0.02, 0.03), Vec3::X)?, &[(1.0, IN), (1.05, OUT)], 1e-9);
        Ok(())
    })?;
    let long = block(&mut shapes, Vec3::ZERO, v(10_000.0, 2.0, 2.0))?;
    with(&shapes, &long, |subject| {
        expect(&subject.ray(v(-5.0, 1.0, 1.0), Vec3::X)?, &[(5.0, IN), (10_005.0, OUT)], 1e-7);
        expect(&subject.ray(v(9_999.0, -1.0, 1.0), Vec3::Y)?, &[(1.0, IN), (3.0, OUT)], 1e-9);
        // At a slope of 1 in 10 000 from (0, 0.5) to (10000, 1.5): in at x = 0, out at x = 10000.
        let meets = subject.ray(v(-1000.0, 0.4, 1.0), v(1.0, 1e-4, 0.0))?;
        assert_eq!(meets.len(), 2, "{meets:?}");
        assert!((meets[1].point.x - 10_000.0).abs() < 1e-7, "{meets:?}");
        Ok(())
    })
}

#[test]
fn a_direction_of_any_length() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0))?;
    with(&shapes, &body, |subject| {
        for length in [1e-9, 1.0, 1e9] {
            let way = Vec3::X * length;
            expect(&subject.ray(v(-5.0, 5.0, 5.0), way)?, &[(5.0, IN), (15.0, OUT)], 1e-9);
            assert!((subject.first(v(-5.0, 5.0, 5.0), way)?.expect("a hit").0 - 5.0).abs() < 1e-9);
        }
        Ok(())
    })
}

#[test]
fn a_surface_body() -> Result<()> {
    let mut shapes = Shapes::default();
    let line = |a: Vec3, b: Vec3| {
        let way = (b - a).unit().expect("a side");
        Segment { curve: Curve::Line { origin: a, direction: way }, start: 0.0, end: (b - a).length() }
    };
    let square = vec![
        (0, line(Vec3::ZERO, v(10.0, 0.0, 0.0))),
        (1, line(v(10.0, 0.0, 0.0), v(10.0, 10.0, 0.0))),
        (2, line(v(10.0, 10.0, 0.0), v(0.0, 10.0, 0.0))),
        (3, line(v(0.0, 10.0, 0.0), Vec3::ZERO)),
    ];
    let step = Extrude { place: Frame::WORLD, borders: &[square], start: 0.0, end: 5.0, taper: [0.0; 2], solid: false };
    let body = extrude(&mut shapes, &step)?;
    assert!(!body.solid);
    with(&shapes, &body, |subject| {
        let through = Passes::Through;
        expect(&subject.ray(v(-5.0, 5.0, 2.0), Vec3::X)?, &[(5.0, through), (15.0, through)], 1e-9);
        expect(&subject.ray(v(5.0, 5.0, 2.0), Vec3::X)?, &[(5.0, through)], 1e-9);
        assert!(subject.ray(v(5.0, 5.0, -2.0), Vec3::Z)?.is_empty());
        assert!((subject.first(v(5.0, 5.0, 2.0), Vec3::X)?.expect("a hit").0 - 5.0).abs() < 1e-9);
        Ok(())
    })
}

#[test]
fn several_lumps_and_a_hollow_ball() -> Result<()> {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, Vec3::ZERO, v(5.0, 10.0, 10.0))?;
    let two = block(&mut shapes, v(10.0, 0.0, 0.0), v(15.0, 10.0, 10.0))?;
    let three = sphere(&mut shapes, v(25.0, 5.0, 5.0), 3.0)?;
    let body = join(&shapes, &[&one, &two, &three])?;
    with(&shapes, &body, |subject| {
        let want = [(5.0, IN), (10.0, OUT), (15.0, IN), (20.0, OUT), (27.0, IN), (33.0, OUT)];
        expect(&subject.ray(v(-5.0, 5.0, 5.0), Vec3::X)?, &want, 1e-9);
        Ok(())
    })?;
    let ball = sphere(&mut shapes, Vec3::ZERO, 7.0)?;
    let hollow = sphere(&mut shapes, Vec3::ZERO, 5.0)?;
    let body = cut(&shapes, &ball, &[&hollow])?;
    with(&shapes, &body, |subject| {
        let want = [(13.0, IN), (15.0, OUT), (25.0, IN), (27.0, OUT)];
        expect(&subject.ray(v(-20.0, 0.0, 0.0), Vec3::X)?, &want, 1e-9);
        Ok(())
    })
}

/// A plate of 40 x 40 x 6 with a hole of radius 4 in the middle and four of radius 2 at (±12, ±12).
fn perforated(shapes: &mut Shapes) -> Result<Body> {
    let plate = block(shapes, v(-20.0, -20.0, -3.0), v(20.0, 20.0, 3.0))?;
    let mut bars = vec![rod(shapes, v(0.0, 0.0, -5.0), v(0.0, 0.0, 5.0), 4.0)?];
    for (x, y) in [(12.0, 12.0), (-12.0, 12.0), (-12.0, -12.0), (12.0, -12.0)] {
        bars.push(rod(shapes, v(x, y, -5.0), v(x, y, 5.0), 2.0)?);
    }
    cut(shapes, &plate, &bars.iter().collect::<Vec<_>>())
}

#[test]
fn a_circle_through_a_perforated_plate() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = perforated(&mut shapes)?;
    with(&shapes, &body, |subject| {
        // A circle of radius 12 about the y axis, in the plane y = 0: it goes through the plate at x = ±12, z = 0, where
        // no hole is. Heights run from -3 to 3, so it is in the material while |12 sin a| <= 3: a from 0 to asin(1/4).
        let circle = Curve::Ellipse {
            frame: Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y },
            major: 12.0,
            minor: 12.0,
        };
        let turn = Segment { curve: circle, start: 0.0, end: TAU };
        let meets = subject.curve(&turn)?;
        let a = 0.25_f64.asin();
        // Starting inside the plate (at angle 0): out, in, out, in.
        let want = [(a, OUT), (PI - a, IN), (PI + a, OUT), (TAU - a, IN)];
        expect(&meets, &want, 1e-9);
        // The same walked the other way has the parameters of the reversed piece.
        let back = subject.curve(&turn.reversed())?;
        assert_eq!(back.len(), 4, "{back:?}");
        Ok(())
    })
}

#[test]
fn a_spline_through_a_perforated_plate() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = perforated(&mut shapes)?;
    // A straight spline from below to above the plate at (12, 0), and on through the big hole.
    let points = [v(12.0, 0.0, -9.0), v(12.0, 0.0, -3.0), v(12.0, 0.0, 3.0), v(12.0, 0.0, 9.0)];
    let spline = Spline::through(&points, None, None).map_err(Error::limit)?;
    let (start, end) = spline.domain();
    let curve = Curve::Spline(std::sync::Arc::new(spline));
    with(&shapes, &body, |subject| {
        let segment = Segment { curve: curve.clone(), start, end };
        let meets = subject.curve(&segment)?;
        assert_eq!(meets.len(), 2, "{meets:?}");
        assert!((meets[0].point.z + 3.0).abs() < 1e-9 && meets[0].passes == IN, "{meets:?}");
        assert!((meets[1].point.z - 3.0).abs() < 1e-9 && meets[1].passes == OUT, "{meets:?}");
        Ok(())
    })
}

#[test]
fn edges_and_corners_beside_a_ray() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0))?;
    with(&shapes, &body, |subject| {
        // Along x, 0.5 below the four edges... one corner pair at y = 0 and z = 0: distance sqrt(0.5).
        let found = subject.beside_ray(v(-5.0, -0.5, -0.5), Vec3::X, 1.0)?;
        assert_eq!(found.len(), 2 + 1 + 4, "{found:?}");
        assert!(found.windows(2).all(|w| w[0].t <= w[1].t));
        assert!(found.iter().all(|b| b.distance <= 1.0));
        let nearest = found.iter().map(|b| b.distance).fold(f64::MAX, f64::min);
        assert!((nearest - 0.5_f64.sqrt()).abs() < 1e-9, "{nearest}");
        assert!(subject.beside_ray(v(-5.0, -0.5, -0.5), Vec3::X, 0.0)?.is_empty());
        // Behind the origin nothing is found.
        assert!(subject.beside_ray(v(20.0, -0.5, -0.5), Vec3::X, 1.0)?.is_empty());
        Ok(())
    })
}

#[test]
fn wrong_input() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0))?;
    with(&shapes, &body, |subject| {
        let good = v(-5.0, 5.0, 5.0);
        for origin in [v(f64::NAN, 0.0, 0.0), v(f64::INFINITY, 0.0, 0.0)] {
            assert!(subject.ray(origin, Vec3::X).is_err());
            assert!(subject.first(origin, Vec3::X).is_err());
            assert!(subject.beside_ray(origin, Vec3::X, 1.0).is_err());
        }
        for way in [Vec3::ZERO, v(f64::NAN, 0.0, 1.0), v(f64::INFINITY, 0.0, 0.0)] {
            assert!(subject.ray(good, way).is_err(), "{way:?}");
            assert!(subject.first(good, way).is_err(), "{way:?}");
            assert!(subject.beside_ray(good, way, 1.0).is_err(), "{way:?}");
        }
        assert!(subject.ray_between(good, Vec3::X, f64::NAN, 1.0).is_err());
        assert!(subject.ray_between(good, Vec3::X, 0.0, f64::NAN).is_err());
        assert!(subject.ray_between(good, Vec3::X, 10.0, 1.0).is_err(), "the ends in the wrong order");
        assert!(subject.beside_ray(good, Vec3::X, -1.0).is_err());
        assert!(subject.beside_ray(good, Vec3::X, f64::NAN).is_err());
        assert!(subject.beside_ray(good, Vec3::X, f64::INFINITY).is_err());
        for (start, end) in [(f64::NAN, 1.0), (0.0, f64::INFINITY)] {
            let line = Curve::Line { origin: good, direction: Vec3::X };
            assert!(subject.curve(&Segment { curve: line, start, end }).is_err(), "{start} {end}");
        }
        Ok(())
    })
}

#[test]
fn first_at_the_rim_of_a_hole_and_of_a_cap() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = perforated(&mut shapes)?;
    with(&shapes, &body, |subject| {
        // Facets of the flat faces reach a little into the hole and fall short of the outer rim: the surface decides.
        for degree in 0..90 {
            let a = f64::from(degree) * 4.0 * PI / 180.0 + 0.0123;
            let at = |r: f64| v(r * a.cos(), r * a.sin(), 10.0);
            assert_eq!(subject.first(at(3.9995), -Vec3::Z)?, None, "{degree}");
            assert!(subject.ray(at(3.9995), -Vec3::Z)?.is_empty());
            let first = subject.first(at(4.0005), -Vec3::Z)?.expect("a hit beside the hole");
            assert!((first.0 - 7.0).abs() < 1e-9, "{degree} {}", first.0);
        }
        Ok(())
    })?;
    let body = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 8.0), 5.0)?;
    with(&shapes, &body, |subject| {
        for degree in 0..90 {
            let a = f64::from(degree) * 4.0 * PI / 180.0 + 0.0123;
            let at = |r: f64| v(r * a.cos(), r * a.sin(), 10.0);
            assert_eq!(subject.first(at(5.0005), -Vec3::Z)?, None, "{degree}");
            let first = subject.first(at(4.9995), -Vec3::Z)?.expect("a hit on the cap");
            assert!((first.0 - 2.0).abs() < 1e-9, "{degree} {}", first.0);
        }
        Ok(())
    })
}

#[test]
fn the_tip_of_a_cone_a_generator_and_first() -> Result<()> {
    let mut shapes = Shapes::default();
    let body =
        cone(&mut shapes, End { centre: Vec3::ZERO, radius: 10.0 }, End { centre: v(0.0, 0.0, 20.0), radius: 0.0 })?;
    with(&shapes, &body, |subject| {
        // Down the axis the tip is met first: it has no direction.
        let first = subject.first(v(0.0, 0.0, 30.0), -Vec3::Z)?.expect("the tip");
        assert!((first.0 - 10.0).abs() < 1e-6, "{first:?}");
        // From (-5, 0, 30) down the slope of 1 in 2: through the tip and along the wall to the rim of the base.
        let meets = subject.ray(v(-5.0, 0.0, 30.0), v(1.0, 0.0, -2.0))?;
        assert_eq!(meets.len(), 1, "{meets:?}");
        let (tip, rim) = (125.0_f64.sqrt(), 1125.0_f64.sqrt());
        assert!((meets[0].t - tip).abs() < 2e-6 && (meets[0].until.expect("a way") - rim).abs() < 2e-6, "{meets:?}");
        assert_eq!(meets[0].passes, TOUCH);
        // A ray that goes past the tip at a distance of 0.001 mm on the outer side meets nothing.
        assert!(subject.ray(v(-30.0, 0.001, 20.0), Vec3::X)?.is_empty());
        // Just below the tip the cone is 0.0005 wide on either side.
        let meets = subject.ray(v(-30.0, 0.0, 19.999), Vec3::X)?;
        expect(&meets, &[(29.9995, IN), (30.0005, OUT)], 1e-9);
        Ok(())
    })
}

#[test]
fn first_grazes_a_ring_and_meets_the_pole_of_a_ball() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0)?;
    with(&shapes, &body, |subject| {
        // Across the outer rim of the ring, 1e-4 inside it.
        for degree in [0.0_f64, 7.3, 111.1] {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let turned = turn(&axis, degree.to_radians())?;
            let (origin, way) = (turned.point(v(-30.0, 13.0 - 1e-4, 0.0)), turned.vector(Vec3::X));
            let half = f64::sqrt(26.0 * 1e-4 - 1e-8);
            let first = subject.first(origin, way)?.expect("a grazing ray hits");
            assert!((first.0 - (30.0 - half)).abs() < 1e-6, "{degree} {}", first.0);
            assert_eq!(subject.ray(origin, way)?.len(), 2);
        }
        Ok(())
    })?;
    let ball = sphere(&mut shapes, Vec3::ZERO, 7.0)?;
    with(&shapes, &ball, |subject| {
        let first = subject.first(v(0.0, 0.0, 20.0), -Vec3::Z)?.expect("the pole");
        assert!((first.0 - 13.0).abs() < 1e-9 && (first.1.normal - Vec3::Z).length() < 1e-9, "{first:?}");
        Ok(())
    })
}

/// A simple generator of numbers from 0 to 1 (xorshift), the same on every computer.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn point(&mut self, low: Vec3, high: Vec3) -> Vec3 {
        let (a, b, c) = (self.next(), self.next(), self.next());
        v(low.x + a * (high.x - low.x), low.y + b * (high.y - low.y), low.z + c * (high.z - low.z))
    }
}

/// A block of 40 x 30 x 20, all edges rounded with 3 mm, with a hole of radius 6 along z, and a ring beside it.
fn drilled_and_rounded(shapes: &mut Shapes) -> Result<Body> {
    let plain = block(shapes, Vec3::ZERO, v(40.0, 30.0, 20.0))?;
    let edges = topology(shapes, &plain)?;
    let all = Rounding { edges: (0..edges.edges.len() as u32).collect(), radius: Radius::Constant(3.0), smooth: false };
    let round = fillet(shapes, &plain, &edges, &[all], true)?;
    let bar = rod(shapes, v(20.0, 15.0, -5.0), v(20.0, 15.0, 25.0), 6.0)?;
    let drilled = cut(shapes, &round, &[&bar])?;
    let ring = torus(shapes, &Axis { origin: v(70.0, 15.0, 10.0), direction: Vec3::Y }, 12.0, 4.0)?;
    join(shapes, &[&drilled, &ring])
}

#[test]
fn two_thousand_rays_at_random() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = drilled_and_rounded(&mut shapes)?;
    let faces = topology(&shapes, &body)?;
    let subject = Subject::new(&shapes, &body, &faces)?;
    let (low, high) = (v(-2.0, -2.0, -2.0), v(88.0, 32.0, 22.0));
    let mut numbers = Numbers(0x2545_F491_4F6C_DD1D);
    let mut total = 0;
    for _ in 0..2000 {
        let way = numbers.point(v(-1.0, -1.0, -1.0), v(1.0, 1.0, 1.0));
        let Some(way) = way.unit() else { continue };
        let origin = numbers.point(low, high) - way * 150.0;
        let meets = subject.ray(origin, way)?;
        let mut inside = false;
        for meet in &meets {
            total += 1;
            for spot in &meet.faces {
                let surface = &shapes.surfaces[faces.faces[spot.face as usize].surface as usize];
                assert!(surface.nearest(meet.point).distance.abs() < 1e-9, "{meet:?}");
            }
            match meet.passes {
                Passes::In => assert!(!std::mem::replace(&mut inside, true), "{meets:?}"),
                Passes::Out => assert!(std::mem::replace(&mut inside, false), "{meets:?}"),
                Passes::Touches => {}
                Passes::Through => panic!("a solid"),
            }
        }
        assert!(!inside, "a ray ends inside: {meets:?}");
        // `first` agrees, and the ray walked the other way meets the same places.
        let first = subject.first(origin, way)?;
        match (first, meets.first()) {
            (Some((t, _)), Some(meet)) => assert!((t - meet.t).abs() < 1e-8, "{t} {}", meet.t),
            (first, meet) => assert!(first.is_none() && meet.is_none(), "{first:?} {meet:?}"),
        }
        let far = 300.0;
        let back = subject.ray(origin + way * far, -way)?;
        assert_eq!(back.len(), meets.len(), "{back:?} {meets:?}");
        for (one, two) in meets.iter().zip(back.iter().rev()) {
            assert!((one.t - (far - two.t)).abs() < 1e-7 && (one.point - two.point).length() < 1e-7, "{one:?} {two:?}");
        }
    }
    assert!(total > 2000, "only {total} places met");
    Ok(())
}

#[test]
fn parallel_rays_give_the_volume() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = drilled_and_rounded(&mut shapes)?;
    let volume = measure(&shapes, &body)?.volume;
    with(&shapes, &body, |subject| {
        let (low, high) = (v(-1.0, -1.0, -10.0), v(87.0, 31.0, 30.0));
        let (nx, ny) = (110, 64);
        let (dx, dy) = ((high.x - low.x) / f64::from(nx), (high.y - low.y) / f64::from(ny));
        let mut sum = 0.0;
        for i in 0..nx {
            for j in 0..ny {
                let origin = v(low.x + (f64::from(i) + 0.5) * dx, low.y + (f64::from(j) + 0.5) * dy, low.z);
                let meets = subject.ray(origin, Vec3::Z)?;
                let mut from = None;
                for meet in &meets {
                    match meet.passes {
                        Passes::In => from = Some(meet.t),
                        Passes::Out => sum += meet.t - from.take().expect("out without in"),
                        _ => {}
                    }
                }
                assert!(from.is_none());
            }
        }
        sum *= dx * dy;
        // A grid of 0.8 x 0.5 mm: the borders make an error of a few parts in a thousand.
        assert!((sum - volume).abs() < 0.004 * volume, "{sum} {volume}");
        Ok(())
    })
}
