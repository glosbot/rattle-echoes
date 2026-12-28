// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sections, crossings, silhouettes and thrown curves: positions that no judge knows, and what has to be refused.

use body::{Body, Look, Shapes, Topology, crossings, crossings_with, section, section_of_bodies, shadow, silhouette};
use feature::{Axis, End, Extrude, Throw, cone, cuboid, extrude, project_on, sphere, torus, wrap_on};
use geom::{Curve, Frame, Segment, Surface};
use num::{Result, Vec3};
use std::f64::consts::{PI, TAU};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn at(origin: Vec3) -> Frame {
    Frame { origin, ..Frame::WORLD }
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().unwrap_or(Vec3::X);
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn circle(origin: Vec3, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: at(origin), radius }, start: 0.0, end: TAU }
}

fn post(shapes: &mut Shapes, radius: f64, height: f64) -> Result<Body> {
    cone(shapes, End { centre: Vec3::ZERO, radius }, End { centre: Vec3::Z * height, radius })
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{a} instead of {b}");
}

/// The text of a refusal, which must not say that something is not written yet.
fn refused<T>(answer: Result<T>, part: &str) {
    let text = answer.err().expect("a refusal").to_string();
    assert!(text.contains(part) && !text.contains("not written yet"), "{text}");
}

fn round_face(shapes: &Shapes, topology: &Topology) -> u32 {
    let is_round = |face: &body::Face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. });
    topology.faces.iter().position(is_round).expect("a round face") as u32
}

#[test]
fn a_stack_of_cuts_is_the_cuts_one_by_one() -> Result<()> {
    let mut shapes = Shapes::default();
    let body =
        cone(&mut shapes, End { centre: Vec3::ZERO, radius: 10.0 }, End { centre: Vec3::Z * 20.0, radius: 0.0 })?;
    let heights = [-1.0, 0.0, 5.0, 10.0, 19.0, 19.999, 20.0, 21.0];
    let stack = body::Sections::new(&shapes, &body, &Frame::WORLD)?.stack(&heights)?;
    for (height, areas) in heights.iter().zip(&stack) {
        // A level face in the plane belongs to the cut below it
        let radius = if *height > 0.0 && *height < 20.0 { 10.0 - height / 2.0 } else { 0.0 };
        near(areas.iter().map(|area| area.size).sum(), PI * radius * radius);
        assert_eq!(*areas, section(&shapes, &body, &at(Vec3::Z * *height))?);
    }
    Ok(())
}

#[test]
fn bodies_that_touch_keep_their_own_areas() -> Result<()> {
    let mut shapes = Shapes::default();
    let one = cuboid(&mut shapes, &Frame::WORLD, v(10.0, 10.0, 10.0))?;
    let two = cuboid(&mut shapes, &at(v(10.0, 0.0, 0.0)), v(10.0, 6.0, 10.0))?;
    let far = cuboid(&mut shapes, &at(v(0.0, 0.0, 50.0)), v(10.0, 6.0, 10.0))?;
    let found = section_of_bodies(&shapes, &[&one, &two, &far], &Frame::WORLD)?;
    let sizes: Vec<Vec<f64>> = found.iter().map(|areas| areas.iter().map(|area| area.size).collect()).collect();
    assert_eq!(sizes.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 0]);
    near(sizes[0][0], 100.0);
    near(sizes[1][0], 60.0);
    Ok(())
}

#[test]
fn bodies_that_only_touch_share_a_point_or_a_line() -> Result<()> {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &Frame::WORLD, v(20.0, 20.0, 20.0))?;
    let ball = sphere(&mut shapes, v(1.0, 2.0, 15.0), 5.0)?;
    let beside = cuboid(&mut shapes, &at(v(20.0, 5.0, 20.0)), v(20.0, 20.0, 20.0))?;
    let parts = [&block, &ball, &beside].map(|body| body::topology(&shapes, body));
    let [block_faces, ball_faces, beside_faces] = parts;
    let (block_faces, ball_faces, beside_faces) = (block_faces?, ball_faces?, beside_faces?);
    let found = crossings(&shapes, (&block, &block_faces), (&ball, &ball_faces))?;
    assert!(found.wires.is_empty() && found.points.len() == 1, "{found:?}");
    assert!((found.points[0] - v(1.0, 2.0, 10.0)).length() < 1e-6);
    // Edge on edge: they share 15 mm of it
    let found = crossings(&shapes, (&block, &block_faces), (&beside, &beside_faces))?;
    assert_eq!((found.wires.len(), found.points.len()), (1, 0), "{found:?}");
    near(found.wires[0].length(), 15.0);
    // A plane that touches a ball
    let found = crossings_with(&shapes, &ball, &ball_faces, &Surface::Plane { frame: at(v(0.0, 0.0, 20.0)) })?;
    assert!(found.wires.is_empty() && found.points.len() == 1, "{found:?}");
    Ok(())
}

#[test]
fn a_body_crossed_with_itself_moved_away_and_with_its_twin() -> Result<()> {
    let mut shapes = Shapes::default();
    let one = cuboid(&mut shapes, &Frame::WORLD, v(10.0, 10.0, 10.0))?;
    let faces = body::topology(&shapes, &one)?;
    // Every face lies on its twin: the borders of the faces, each edge once
    let found = crossings(&shapes, (&one, &faces), (&one, &faces))?;
    near(found.wires.iter().map(body::Wire::length).sum(), 120.0);
    Ok(())
}

#[test]
fn a_plane_cuts_a_surface_body_in_open_curves() -> Result<()> {
    let mut shapes = Shapes::default();
    let border = vec![(0, line(v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0))), (1, line(v(10.0, 0.0, 0.0), v(10.0, 7.0, 0.0)))];
    let step = Extrude { place: Frame::WORLD, borders: &[border], start: 0.0, end: 5.0, taper: [0.0; 2], solid: false };
    let sheet = extrude(&mut shapes, &step)?;
    let faces = body::topology(&shapes, &sheet)?;
    let found = crossings_with(&shapes, &sheet, &faces, &Surface::Plane { frame: at(v(0.0, 0.0, 2.0)) })?;
    assert!(found.wires.len() == 1 && !found.wires[0].closed && found.wires[0].pieces.len() == 2, "{found:?}");
    near(found.wires[0].length(), 17.0);
    refused(section(&shapes, &sheet, &Frame::WORLD), "");
    refused(shadow(&shapes, &sheet, &faces, Look::Along(-Vec3::Z), &Frame::WORLD), "only a solid");
    Ok(())
}

#[test]
fn looks_that_say_nothing_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 10.0)?;
    let faces = body::topology(&shapes, &ball)?;
    refused(silhouette(&shapes, &ball, &faces, Look::Along(Vec3::ZERO)), "");
    refused(silhouette(&shapes, &ball, &faces, Look::Along(v(f64::NAN, 0.0, 1.0))), "");
    // Light along the plane, and a lamp beside the body
    refused(shadow(&shapes, &ball, &faces, Look::Along(Vec3::X), &Frame::WORLD), "");
    refused(shadow(&shapes, &ball, &faces, Look::From(v(0.0, 0.0, 5.0)), &Frame::WORLD), "");
    Ok(())
}

#[test]
fn throws_that_say_nothing_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &Frame::WORLD, v(20.0, 20.0, 20.0))?;
    let faces = body::topology(&shapes, &body)?;
    let above = line(v(-3.0, 0.0, 30.0), v(4.0, 1.0, 30.0));
    let throw = |curve: &Segment, how| project_on(&shapes, (&body, &faces), None, std::slice::from_ref(curve), how);
    let short = Segment { end: above.start, ..above.clone() };
    for how in [Throw::Along(-Vec3::Z), Throw::From(Vec3::Z * 50.0), Throw::Square, Throw::Nearest] {
        assert!(!throw(&above, how)?.wires.is_empty(), "{how:?}");
        refused(throw(&short, how), "without length");
        refused(project_on(&shapes, (&body, &faces), Some(&[77]), std::slice::from_ref(&above), how), "");
        assert!(project_on(&shapes, (&body, &faces), None, &[], how)?.wires.is_empty());
    }
    refused(throw(&above, Throw::Along(Vec3::ZERO)), "no length");
    refused(throw(&above, Throw::From(v(1.0, 2.0, 10.0))), "lies on the body");
    refused(throw(&above, Throw::From(v(-3.0, 0.0, 30.0))), "lies on it");
    // Around the lamp, in one plane with it: that plane passes above the body
    let around = circle(Vec3::Z * 30.0, 3.0);
    assert!(throw(&around, Throw::From(Vec3::Z * 30.0))?.wires.is_empty());
    let close = throw(&around, Throw::From(v(2.9999, 0.0, 30.0)));
    assert!(close.err().is_some_and(|error| error.to_string().contains("close beside it")));
    Ok(())
}

#[test]
fn a_line_along_the_throw_becomes_points() -> Result<()> {
    let mut shapes = Shapes::default();
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 20.0, 5.0)?;
    let faces = body::topology(&shapes, &ring)?;
    let along = [line(v(-40.0, 0.0, 3.0), v(-35.0, 0.0, 3.0))];
    let want = [-24.0, -16.0, 16.0, 24.0];
    for (how, z) in [(Throw::Along(Vec3::X), 3.0), (Throw::From(v(-60.0, 0.0, 3.0)), 3.0)] {
        let found = project_on(&shapes, (&ring, &faces), None, &along, how)?;
        assert!(found.wires.is_empty() && found.points.len() == 4, "{found:?}");
        for (p, x) in found.points.iter().zip(want) {
            assert!((*p - v(x, 0.0, z)).length() < 1e-6, "{p:?}");
        }
    }
    Ok(())
}

#[test]
fn only_the_faces_that_are_asked_for_count() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &Frame::WORLD, v(20.0, 20.0, 20.0))?;
    let faces = body::topology(&shapes, &body)?;
    let top = faces.faces.iter().position(|face| face.centre.z > 9.0).expect("a top") as u32;
    let curve = [circle(v(1.0, 2.0, 30.0), 4.0)];
    for how in [Throw::Along(-Vec3::Z), Throw::Square, Throw::Nearest] {
        let found = project_on(&shapes, (&body, &faces), Some(&[top]), &curve, how)?;
        assert_eq!(found.wires.len(), 1, "{how:?}");
        near(found.wires[0].length(), 8.0 * PI);
        let piece = &found.wires[0].pieces[0];
        assert!(piece.faces == [top] && matches!(piece.curve.curve, Curve::Circle { .. }), "{how:?} {piece:?}");
    }
    // Met first comes first
    let found = project_on(&shapes, (&body, &faces), None, &curve, Throw::Along(-Vec3::Z))?;
    assert_eq!(found.wires[0].pieces[0].faces, [top]);
    Ok(())
}

#[test]
fn through_the_axis_the_foot_jumps_to_the_other_side() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = post(&mut shapes, 10.0, 40.0)?;
    let faces = body::topology(&shapes, &body)?;
    let round = round_face(&shapes, &faces);
    // Through the axis, rising: an upright line on each side
    let curve = [line(v(-6.0, 0.0, 10.0), v(6.0, 0.0, 22.0))];
    for how in [Throw::Square, Throw::Nearest] {
        let found = project_on(&shapes, (&body, &faces), Some(&[round]), &curve, how)?;
        assert_eq!(found.wires.len(), 2, "{how:?} {found:?}");
        for wire in &found.wires {
            assert!((wire.length() - 6.0).abs() < 1e-5, "{how:?} {}", wire.length());
        }
    }
    // In the axis itself no side is nearer
    let axis = [line(v(0.0, 0.0, 10.0), v(0.0, 0.0, 22.0))];
    for how in [Throw::Square, Throw::Nearest] {
        refused(project_on(&shapes, (&body, &faces), Some(&[round]), &axis, how), "in the axis of a round face");
    }
    Ok(())
}

#[test]
fn a_helix_from_a_slanted_line_is_followed() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = post(&mut shapes, 5.0, 40.0)?;
    let faces = body::topology(&shapes, &body)?;
    let round = round_face(&shapes, &faces);
    let place = Frame { origin: v(5.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    // Four turns up
    let slanted = [line(v(5.0, 0.0, 2.0), v(5.0, 40.0 * PI, 38.0))];
    let found = wrap_on(&shapes, (&body, &faces), round, &slanted, &place)?;
    assert_eq!(found.len(), 1);
    near(found[0].length(), (40.0 * PI).hypot(36.0));
    for piece in &found[0].pieces {
        for i in 0..=400 {
            let p = piece
                .curve
                .curve
                .point(piece.curve.start + (piece.curve.end - piece.curve.start) * f64::from(i) / 400.0);
            let angle = (p.z - 2.0) / 36.0 * 4.0 * TAU;
            let off = (p - v(5.0 * angle.cos(), 5.0 * angle.sin(), p.z)).length();
            assert!(off < 2e-6, "{off} at {p:?}");
        }
    }
    Ok(())
}

#[test]
fn what_cannot_be_wrapped_is_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let body =
        cone(&mut shapes, End { centre: Vec3::ZERO, radius: 10.0 }, End { centre: Vec3::Z * 20.0, radius: 0.0 })?;
    let faces = body::topology(&shapes, &body)?;
    let round = round_face(&shapes, &faces);
    let curve = [line(v(0.0, -3.0, 5.0), v(0.0, 3.0, 9.0))];
    let upright = Frame { origin: v(10.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    refused(wrap_on(&shapes, (&body, &faces), round, &curve, &upright), "touch it along a line");
    let flat = (0..faces.faces.len() as u32).find(|&face| face != round).expect("a bottom");
    refused(wrap_on(&shapes, (&body, &faces), flat, &curve, &upright), "only be wrapped around");
    // Through the tip
    let (z, y) = (v(2.0, 0.0, 1.0).unit().expect("a normal"), v(-1.0, 0.0, 2.0).unit().expect("a line"));
    let touching = Frame { origin: v(10.0, 0.0, 0.0), x: Vec3::Y, y, z };
    let through = [line(v(5.0, 0.0, 10.0), v(-5.0, 0.0, 30.0))];
    refused(wrap_on(&shapes, (&body, &faces), round, &through, &touching), "");
    let mut shapes = Shapes::default();
    let body = post(&mut shapes, 10.0, 20.0)?;
    let faces = body::topology(&shapes, &body)?;
    let middle = Frame { origin: Vec3::ZERO, ..upright };
    refused(
        wrap_on(&shapes, (&body, &faces), round_face(&shapes, &faces), &curve, &middle),
        "does not say to which side",
    );
    Ok(())
}
