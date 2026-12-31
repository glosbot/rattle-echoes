// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Walls and gaps by ray and by ball, against formulas worked out by hand.

mod help;

use body::Shapes;
use feature::{Axis, End, cone, sphere, torus};
use help::*;
use inspect::{Subject, Walls};
use num::{Fault, Result, Vec3};
use std::f64::consts::PI;

/// The thickness at a place of the skin, by ray and by ball.
fn both(subject: &Subject, p: Vec3, out: Vec3) -> Result<(f64, f64)> {
    let spot = spot(subject, p, out)?;
    let thick = |by| -> Result<f64> { Ok(subject.wall(&spot, by)?.map_or(0.0, |wall| wall.thickness)) };
    Ok((thick(Walls::Ray)?, thick(Walls::Ball)?))
}

fn near(a: f64, b: f64, limit: f64) {
    assert!((a - b).abs() <= limit, "{a} {b}");
}

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

#[test]
fn a_plate_and_the_same_far_from_the_origin() -> Result<()> {
    for shift in [Vec3::ZERO, v(1e5, -1e5, 1e5)] {
        let plate = made(|s| block(s, shift, shift + v(100.0, 60.0, 3.0)))?;
        let subject = plate.subject()?;
        let (ray, ball) = both(&subject, shift + v(40.0, 30.0, 3.0), Vec3::Z)?;
        near(ray, 3.0, 1e-7);
        near(ball, 3.0, 1e-7);
        let spot = spot(&subject, shift + v(40.0, 30.0, 3.0), Vec3::Z)?;
        let wall = subject.wall(&spot, Walls::Ball)?.expect("a wall");
        near(wall.turn, PI, 1e-6);
        // Nothing stands above the plate.
        assert!(subject.gap(&spot, Walls::Ray)?.is_none());
        assert!(subject.gap(&spot, Walls::Ball)?.is_none());
    }
    Ok(())
}

#[test]
fn a_wedge() -> Result<()> {
    let angle: f64 = 30f64.to_radians();
    let height = 50.0 * angle.tan();
    let wedge = made(|s| prism(s, &[polygon(&[[0.0, 0.0], [50.0, 0.0], [50.0, height]])], 0.0, 100.0))?;
    let subject = wedge.subject()?;
    // At the distance s from the edge: the ray goes s tan a up, the ball has the diameter 2 s tan(a/2).
    for s in [0.5, 3.0, 17.0, 30.0] {
        let (ray, ball) = both(&subject, v(s, 0.0, 50.0), -Vec3::Y)?;
        near(ray, s * angle.tan(), 1e-7);
        near(ball, 2.0 * s * (angle / 2.0).tan(), 1e-7);
    }
    let spot = spot(&subject, v(17.0, 0.0, 50.0), -Vec3::Y)?;
    near(subject.wall(&spot, Walls::Ball)?.expect("a wall").turn, PI - angle, 1e-6);
    Ok(())
}

#[test]
fn a_tube_whose_hole_lies_off_the_middle() -> Result<()> {
    let (outer, inner, off) = (10.0f64, 6.0f64, 2.0f64);
    let tube = made(|s| prism(s, &[circle([0.0, 0.0], outer, false), circle([off, 0.0], inner, true)], 0.0, 40.0))?;
    let subject = tube.subject()?;
    for angle in [0.0f64, 0.4, 1.3, 2.0, PI] {
        let (p, along) = (v(outer * angle.cos(), outer * angle.sin(), 20.0), v(angle.cos(), angle.sin(), 0.0));
        let (ray, ball) = both(&subject, p, along)?;
        let d = off * angle.cos();
        near(ray, outer - d - (inner * inner - (off * angle.sin()).powi(2)).sqrt(), 1e-7);
        // The circle that touches the outer circle here and the inner one.
        near(ball, (outer * outer + off * off - inner * inner - 2.0 * outer * d) / (outer + inner - d), 1e-7);
    }
    // The thinnest place is on the side of the hole, 2 mm, and it is found between the places of the map.
    let thin = subject.thinnest(Walls::Ball, 2.0, Subject::TURN, 1, 2.0)?;
    near(thin[0].thickness, 2.0, 1e-6);
    near(thin[0].spot.point.y, 0.0, 0.02);
    Ok(())
}

#[test]
fn a_cone_shell() -> Result<()> {
    // Two cones with the same slope, one inside the other by 1 mm along the radius: the wall is cos(a) thick.
    let half: f64 = (6.0f64 / 12.0).atan();
    let shell = made(|s| {
        let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
        let outer = cone(s, end(0.0, 10.0), end(12.0, 4.0))?;
        let inner = cone(s, end(-1.0, 9.5), end(13.0, 2.5))?;
        without(s, &outer, &[&inner])
    })?;
    let subject = shell.subject()?;
    let thick = half.cos();
    for (angle, z) in [(0.0f64, 3.0), (1.0, 6.0), (2.5, 8.0)] {
        let radius = 10.0 - 0.5 * z;
        let p = v(radius * angle.cos(), radius * angle.sin(), z);
        let out = v(angle.cos() * half.cos(), angle.sin() * half.cos(), half.sin());
        let (ray, ball) = both(&subject, p, out)?;
        near(ray, thick, 1e-7);
        near(ball, thick, 1e-7);
    }
    Ok(())
}

#[test]
fn a_ball_in_a_cube() -> Result<()> {
    let hollow = made(|s| {
        let cube = block(s, v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0))?;
        let ball = sphere(s, Vec3::ZERO, 5.0)?;
        without(s, &cube, &[&ball])
    })?;
    let subject = hollow.subject()?;
    for d in [0.0f64, 1.0, 2.0, 3.0] {
        let (ray, ball) = both(&subject, v(d, 0.0, 10.0), Vec3::Z)?;
        near(ray, 10.0 - (25.0 - d * d).sqrt(), 1e-7);
        // The ball touches the face and the hollow: sqrt(d^2 + (10 - r)^2) = 5 + r.
        near(ball, (d * d + 75.0) / 15.0, 1e-7);
    }
    // The thinnest wall is 5 mm, at the middle of a face.
    let thin = subject.thinnest(Walls::Ball, 2.0, Subject::TURN, 6, 5.0)?;
    assert_eq!(thin.len(), 6, "{thin:?}");
    for wall in thin {
        near(wall.thickness, 5.0, 1e-6);
    }
    Ok(())
}

#[test]
fn a_rod_a_ball_and_a_ring() -> Result<()> {
    let rod = made(|s| prism(s, &[circle([0.0, 0.0], 4.0, false)], 0.0, 40.0))?;
    let subject = rod.subject()?;
    for angle in [0.0f64, 1.0, 2.0, 4.0, 5.5] {
        let spot = spot(&subject, v(4.0 * angle.cos(), 4.0 * angle.sin(), 17.0), v(angle.cos(), angle.sin(), 0.0))?;
        for by in [Walls::Ray, Walls::Ball] {
            let wall = subject.wall(&spot, by)?.expect("a wall");
            near(wall.thickness, 8.0, 1e-7);
            near(wall.turn, PI, 1e-6);
        }
    }
    let ball = made(|s| sphere(s, v(1.0, 2.0, 3.0), 7.0))?;
    let subject = ball.subject()?;
    for spot in subject.spots(5.0, None)? {
        for by in [Walls::Ray, Walls::Ball] {
            let wall = subject.wall(&spot, by)?.expect("a wall");
            near(wall.thickness, 14.0, 1e-7);
            near(wall.turn, PI, 1e-6);
        }
    }
    let ring = made(|s| torus(s, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0))?;
    let subject = ring.subject()?;
    for (p, out) in [(v(13.0, 0.0, 0.0), Vec3::X), (v(7.0, 0.0, 0.0), -Vec3::X), (v(0.0, 10.0, 3.0), Vec3::Z)] {
        let (ray, ball) = both(&subject, p, out)?;
        near(ray, 6.0, 1e-7);
        near(ball, 6.0, 1e-7);
    }
    Ok(())
}

#[test]
fn an_elliptical_rod_as_a_spline_surface() -> Result<()> {
    let (a, b) = (10.0f64, 4.0f64);
    let rod = made(|s| prism(s, &[ellipse(a, b)], 0.0, 80.0))?;
    let subject = rod.subject()?;
    for t in [0.0f64, 0.2, 0.7, 1.2, PI / 2.0] {
        let p = v(a * t.cos(), b * t.sin(), 40.0);
        let out = v(t.cos() / a, t.sin() / b, 0.0);
        let (_, ball) = both(&subject, p, out)?;
        // The ball has its centre where the normal meets the long axis. At the end of the axis its radius is the
        // radius of the bend, b^2 / a.
        near(ball, 2.0 * b / a * (a * a * t.sin().powi(2) + b * b * t.cos().powi(2)).sqrt(), 1e-5);
    }
    Ok(())
}

#[test]
fn thin_walls_and_bodies_of_every_size() -> Result<()> {
    // A block with a hollow that leaves 0.02 mm.
    let shell = made(|s| {
        let outer = block(s, Vec3::ZERO, v(20.0, 20.0, 20.0))?;
        let inner = block(s, v(0.02, 0.02, 0.02), v(19.98, 19.98, 19.98))?;
        without(s, &outer, &[&inner])
    })?;
    let subject = shell.subject()?;
    let (ray, ball) = both(&subject, v(10.0, 7.0, 20.0), Vec3::Z)?;
    near(ray, 0.02, 1e-9);
    near(ball, 0.02, 1e-9);
    near(subject.thinnest(Walls::Ball, 2.0, Subject::TURN, 1, 1.0)?[0].thickness, 0.02, 1e-9);
    // A cube of 0.05 mm, and a plate of 10 m.
    for (size, z) in [(v(0.05, 0.05, 0.05), 0.05), (v(1e4, 8e3, 5.0), 5.0)] {
        let body = made(|s| block(s, Vec3::ZERO, size))?;
        let subject = body.subject()?;
        let (ray, ball) = both(&subject, v(size.x / 2.0, size.y / 2.0, z), Vec3::Z)?;
        near(ray, z, 1e-9 * z.max(1.0));
        near(ball, z, 1e-9 * z.max(1.0));
    }
    Ok(())
}

#[test]
fn on_edges_and_in_corners() -> Result<()> {
    let cube = made(|s| block(s, Vec3::ZERO, v(20.0, 20.0, 20.0)))?;
    let subject = cube.subject()?;
    // The ball at the distance s from an edge of a cube has the radius s, at the edge itself none.
    for s in [0.5, 2.0, 7.0] {
        let spot = spot(&subject, v(s, 10.0, 20.0), Vec3::Z)?;
        let wall = subject.wall(&spot, Walls::Ball)?.expect("a wall");
        near(wall.thickness, 2.0 * s, 1e-7);
        near(wall.turn, PI / 2.0, 1e-6);
    }
    for p in [v(0.0, 10.0, 20.0), v(0.0, 0.0, 20.0)] {
        let spot = spot(&subject, p, Vec3::Z)?;
        assert!(subject.wall(&spot, Walls::Ball)?.is_none_or(|wall| wall.thickness < 2e-5), "{p:?}");
    }
    // The walls of a cube are 20 mm; its edges are no walls unless one asks for them.
    for wall in subject.thinnest(Walls::Ball, 2.0, Subject::TURN, 6, 1.0)? {
        near(wall.thickness, 20.0, 1e-6);
    }
    let edges = subject.thinnest(Walls::Ball, 2.0, PI / 2.0 - 0.01, 1, 1.0)?;
    assert!(edges[0].thickness < 0.01, "{edges:?}");
    Ok(())
}

#[test]
fn a_pocket_and_two_equally_thin_places() -> Result<()> {
    // Two pockets from below leave roofs of 2 mm, the rest of the plate is 10 mm.
    let part = made(|s| {
        let plate = block(s, Vec3::ZERO, v(80.0, 40.0, 10.0))?;
        let one = block(s, v(5.0, 5.0, -1.0), v(25.0, 35.0, 8.0))?;
        let two = block(s, v(55.0, 5.0, -1.0), v(75.0, 35.0, 8.0))?;
        without(s, &plate, &[&one, &two])
    })?;
    let subject = part.subject()?;
    let (ray, ball) = both(&subject, v(15.0, 20.0, 10.0), Vec3::Z)?;
    near(ray, 2.0, 1e-9);
    near(ball, 2.0, 1e-9);
    let thin = subject.thinnest(Walls::Ball, 3.0, Subject::TURN, 2, 30.0)?;
    assert_eq!(thin.len(), 2, "{thin:?}");
    for wall in &thin {
        near(wall.thickness, 2.0, 1e-6);
    }
    assert!((thin[0].spot.point.x - thin[1].spot.point.x).abs() > 29.0, "{thin:?}");
    // In the corner of a pocket the wall beside it, 5 mm, is found from its side face.
    let (ray, ball) = both(&subject, v(0.0, 20.0, 4.0), -Vec3::X)?;
    near(ray, 5.0, 1e-9);
    near(ball, 5.0, 1e-7);
    Ok(())
}

#[test]
fn gaps_in_a_slot_and_in_a_v_that_opens() -> Result<()> {
    let slot = made(|s| {
        let plate = block(s, Vec3::ZERO, v(40.0, 30.0, 20.0))?;
        let cut = block(s, v(15.0, -1.0, 5.0), v(25.0, 31.0, 21.0))?;
        without(s, &plate, &[&cut])
    })?;
    let subject = slot.subject()?;
    let wall = spot(&subject, v(15.0, 15.0, 15.0), Vec3::X)?;
    for by in [Walls::Ray, Walls::Ball] {
        near(subject.gap(&wall, by)?.expect("a gap").thickness, 10.0, 1e-7);
    }
    near(subject.narrowest_gaps(Walls::Ball, 3.0, Subject::TURN, 1, 1.0)?[0].thickness, 10.0, 1e-6);
    // A V of 40 degrees: at the distance s from its tip the ball has the diameter 2 s tan(20), the ray s tan(40).
    let angle: f64 = 40f64.to_radians();
    let groove = made(|s| {
        let plate = prism(s, &[polygon(&[[-20.0, -10.0], [20.0, -10.0], [20.0, 20.0], [-20.0, 20.0]])], 0.0, 50.0)?;
        let top = 30.0 * angle.tan();
        let v_cut = prism(s, &[polygon(&[[0.0, 0.0], [30.0, 0.0], [30.0, top]])], -1.0, 51.0)?;
        without(s, &plate, &[&v_cut])
    })?;
    let subject = groove.subject()?;
    for s in [1.0, 4.0, 9.0] {
        let spot = spot(&subject, v(s, 0.0, 25.0), Vec3::Y)?;
        near(subject.gap(&spot, Walls::Ray)?.expect("a gap").thickness, s * angle.tan(), 1e-7);
        near(subject.gap(&spot, Walls::Ball)?.expect("a gap").thickness, 2.0 * s * (angle / 2.0).tan(), 1e-7);
    }
    Ok(())
}

#[test]
fn a_surface_body_has_no_walls() -> Result<()> {
    let mut shapes = Shapes::default();
    let sheet = feature::extrude(
        &mut shapes,
        &feature::Extrude {
            place: geom::Frame::WORLD,
            borders: &[polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]])],
            start: 0.0,
            end: 5.0,
            taper: [0.0; 2],
            solid: false,
        },
    )?;
    let faces = body::topology(&shapes, &sheet)?;
    let subject = Subject::new(&shapes, &sheet, &faces)?;
    let spot = subject.spots(2.0, None)?[0];
    assert_eq!(subject.wall(&spot, Walls::Ball).unwrap_err().fault, Fault::Refused);
    assert_eq!(subject.thinnest(Walls::Ray, 2.0, Subject::TURN, 1, 1.0).unwrap_err().fault, Fault::Refused);
    Ok(())
}
