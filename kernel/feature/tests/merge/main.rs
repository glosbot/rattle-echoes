// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Several faces become one free surface: how far it lies from them, and that nothing else changes.

#[path = "../parts/mod.rs"]
mod parts;

use body::faces::Piece;
use body::measure::Tree;
use body::{Body, Shapes, Topology, cut, measure, topology};
use feature::surface::{delete_faces, stitch_pieces};
use feature::{Extrude, Radius, Rounding, extrude, fillet, merge_faces};
use geom::{Frame, SplineSurface, Surface};
use num::{Fault, Vec3};
use parts::{arc, block, lines, polygon, round, upright};
use sketch::Border;
use std::f64::consts::PI;

/// An upright prism over an outline.
fn prism(shapes: &mut Shapes, outline: Border, height: f64) -> Body {
    let borders = &[outline];
    let step = Extrude { place: Frame::WORLD, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true };
    extrude(shapes, &step).expect("a prism")
}

/// The upright faces whose middle is as asked.
fn walls(shapes: &Shapes, parts: &Topology, is: impl Fn(Vec3) -> bool) -> Vec<u32> {
    let upright = |face: &body::Face| match &shapes.surfaces[face.surface as usize] {
        Surface::Plane { frame } => frame.z.z.abs() < 0.5,
        _ => true,
    };
    (0..).zip(&parts.faces).filter(|(_, face)| upright(face) && is(face.centre)).map(|(number, _)| number).collect()
}

/// Merges and checks everything that holds for each result: the distance in both directions, the volume, the edges
/// around the group, and the faces beside it. Gives the body and the distance.
fn merged(shapes: &mut Shapes, body: &Body, faces: &[u32], tolerance: f64) -> (Body, f64) {
    let before = topology(shapes, body).expect("faces before");
    let (result, distance) = merge_faces(shapes, body, &before, faces, tolerance).expect("one face");
    assert!(distance <= tolerance, "{distance} above {tolerance}");
    let after = topology(shapes, &result).expect("faces after");
    assert_eq!(after.faces.len(), before.faces.len() + 1 - faces.len());
    // Edges: those between faces of the group go, all others stay as they are
    let is_inner = |edge: &body::Edge| edge.faces.iter().all(|face| faces.contains(face));
    let stay: Vec<_> = before.edges.iter().filter(|edge| !is_inner(edge)).collect();
    assert_eq!(after.edges.len(), stay.len());
    for old in stay {
        let share = |x: f64| old.curve.curve.point(old.curve.start + (old.curve.end - old.curve.start) * x);
        let is_same = |edge: &body::Edge| {
            let beside = |p: Vec3| (edge.curve.curve.point(edge.curve.nearest(p)) - p).length();
            (edge.length - old.length).abs() < 1e-5 && [0.0, 0.3, 0.7, 1.0].iter().all(|x| beside(share(*x)) < 1e-6)
        };
        assert!(after.edges.iter().any(is_same), "an edge has changed: {:?}", old.curve);
    }
    // The one face whose triangles are new
    let known: Vec<u32> = (0..before.faces.len() as u32).filter(|face| !faces.contains(face)).collect();
    let known: Vec<u32> = known.iter().map(|face| before.faces[*face as usize].surface).collect();
    let new = after.faces.iter().find(|face| !known.contains(&face.surface)).expect("a new face");
    let surface = &shapes.surfaces[new.surface as usize];
    let part = |body: &Body, triangles: &[u32]| {
        let mut mesh = body.mesh.clone();
        mesh.triangles = triangles.iter().map(|t| body.mesh.triangles[*t as usize]).collect();
        mesh.surfaces = triangles.iter().map(|t| body.mesh.surfaces[*t as usize]).collect();
        mesh
    };
    let all: Vec<u32> = faces.iter().flat_map(|face| before.faces[*face as usize].triangles.clone()).collect();
    let (old, new) = (part(body, &all), part(&result, &new.triangles));
    let spread = |mesh: &body::Mesh| -> Vec<Vec3> {
        let places = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| mesh.points[i as usize]);
            let mut places = Vec::new();
            for i in 0..=12 {
                for j in 0..=12 - i {
                    places.push(a + (b - a) * (f64::from(i) / 12.0) + (c - a) * (f64::from(j) / 12.0));
                }
            }
            places
        };
        mesh.triangles.iter().step_by(1 + mesh.triangles.len() / 400).flat_map(places).collect()
    };
    let facets = 0.0021;
    for p in spread(&old) {
        let beside = surface.nearest(p).distance.abs();
        assert!(beside <= distance + facets, "{p:?} of the old faces lies {beside} beside, not {distance}");
    }
    let tree = Tree::new(&old).expect("a tree");
    for p in spread(&new) {
        let beside = tree.nearest(p).distance;
        assert!(beside <= distance + 2.0 * facets, "{p:?} of the new face lies {beside} beside, not {distance}");
    }
    let [one, two] = [body, &result].map(|body| measure(shapes, body).expect("a volume"));
    let area: f64 = faces.iter().map(|face| before.faces[*face as usize].area).sum();
    let change = (one.volume - two.volume).abs();
    assert!(change <= 1.02 * distance * area + 1e-6 * one.volume, "the volume changes by {change}");
    println!("{} faces: {distance:.3e} mm of {tolerance}, volume by {change:.3e} mm³", faces.len());
    (result, distance)
}

/// A flat wall that goes on as a quarter of a cylinder, and a flat one behind it.
fn bent(shapes: &mut Shapes) -> Body {
    let mut outline = lines(&[[0.0, 0.0], [40.0, 0.0]]);
    outline.push((1, arc(40.0, 15.0, 15.0, -PI / 2.0, 0.0)));
    outline.extend(
        lines(&[[55.0, 15.0], [55.0, 30.0], [0.0, 30.0], [0.0, 0.0]]).into_iter().map(|(i, piece)| (i + 2, piece)),
    );
    prism(shapes, outline, 25.0)
}

#[test]
fn a_plane_and_the_cylinder_that_goes_on_from_it() {
    let mut shapes = Shapes::default();
    let body = bent(&mut shapes);
    let parts = topology(&shapes, &body).unwrap();
    let faces = walls(&shapes, &parts, |p| p.y < 14.0 && p.x > 1.0);
    assert_eq!(faces.len(), 2);
    let (result, distance) = merged(&mut shapes, &body, &faces, 0.01);
    assert!(distance < 0.01);
    assert!(body::crosses_itself(&shapes, &result).unwrap().is_empty());
}

/// A block with a half round side out of `count` flats, whose corners lie on the circle.
fn flats(shapes: &mut Shapes, count: usize, radius: f64) -> Body {
    let mut corners = vec![[-radius, -30.0], [radius, -30.0]];
    corners.extend((0..=count).map(|k| PI * k as f64 / count as f64).map(|t| [radius * t.cos(), radius * t.sin()]));
    prism(shapes, polygon(&corners), 30.0)
}

#[test]
fn ten_narrow_flats_around_a_cylinder() {
    let mut shapes = Shapes::default();
    let body = flats(&mut shapes, 10, 20.0);
    let parts = topology(&shapes, &body).unwrap();
    let faces = walls(&shapes, &parts, |p| p.y > 0.5);
    assert_eq!(faces.len(), 10);
    // Between chord and arc lie 20·(1 - cos 9°) = 0.246 mm
    merged(&mut shapes, &body, &faces, 0.25);
}

#[test]
fn a_ring_of_flats() {
    let mut shapes = Shapes::default();
    let corners: Vec<[f64; 2]> =
        (0..24).map(|k| PI * f64::from(k) / 12.0).map(|t| [20.0 * t.cos(), 20.0 * t.sin()]).collect();
    let body = prism(&mut shapes, polygon(&corners), 30.0);
    let parts = topology(&shapes, &body).unwrap();
    let faces = walls(&shapes, &parts, |_| true);
    assert_eq!(faces.len(), 24);
    merged(&mut shapes, &body, &faces, 0.2);
}

#[test]
fn an_edge_is_rounded_off_as_far_as_the_tolerance_allows() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [20.0, 16.0, 12.0], [0.0; 3]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let faces = walls(&shapes, &parts, |p| p.x > 19.0 || p.y > 15.0);
    let (_, near) = merged(&mut shapes, &body, &faces, 0.2);
    let (_, far) = merged(&mut shapes, &body, &faces, 1.0);
    assert!(near < far);
}

#[test]
fn a_tolerance_that_does_not_suffice_is_refused_with_the_one_that_does() {
    let mut shapes = Shapes::default();
    let body = flats(&mut shapes, 6, 20.0);
    let parts = topology(&shapes, &body).unwrap();
    let faces = walls(&shapes, &parts, |p| p.y > 0.5);
    let before = shapes.surfaces.len();
    let error = merge_faces(&mut shapes, &body, &parts, &faces, 1e-4).unwrap_err();
    assert_eq!(error.fault, Fault::Refused, "{}", error.text);
    assert_eq!(shapes.surfaces.len(), before);
    let text = error.text.split("it takes ").nth(1).expect("the distance");
    let takes: f64 = text.trim_end_matches(" mm").parse().expect("a number");
    assert!(takes > 1e-4 && takes < 0.5, "{takes}");
    merged(&mut shapes, &body, &faces, takes);
}

#[test]
fn wrong_input() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [20.0, 16.0, 12.0], [0.0; 3]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let mut error = |faces: &[u32], tolerance: f64| {
        let error = merge_faces(&mut shapes, &body, &parts, faces, tolerance).unwrap_err();
        println!("{:?}: {}", error.fault, error.text);
        error.fault
    };
    assert_eq!(error(&[0, 99], 0.1), Fault::Argument);
    assert_eq!(error(&[0, 0], 0.1), Fault::Argument);
    assert_eq!(error(&[], 0.1), Fault::Argument);
    assert_eq!(error(&[2], 0.1), Fault::Argument);
    for tolerance in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(error(&[0, 2], tolerance), Fault::Argument);
    }
    assert_eq!(error(&[0, 1, 2, 3, 4, 5], 0.1), Fault::Missing);
    // Two that lie opposite each other
    let far = |a: usize, b: usize| {
        !parts.edges.iter().any(|edge| edge.faces.contains(&(a as u32)) && edge.faces.contains(&(b as u32)))
    };
    let other = (1..6).find(|b| far(0, *b)).unwrap() as u32;
    assert_eq!(error(&[0, other], 0.1), Fault::Refused);
}

#[test]
fn two_faces_that_one_surface_was_cut_into() {
    let points = (0..5)
        .flat_map(|i| (0..4).map(move |j| (f64::from(i), f64::from(j))))
        .map(|(i, j)| Vec3::new(10.0 * i, 12.0 * j, 4.0 * (0.9 * i).sin() * (0.7 * j).cos()))
        .collect();
    let knots_u = vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0];
    let knots_v = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let whole = SplineSurface { degree_u: 3, degree_v: 3, knots_u, knots_v, points, weights: Vec::new() };
    let (left, right) = whole.split_u(0.3);
    let (low, top) = right.split_v(0.6);
    for parts in [[left.clone(), right], [left.split_v(0.6).0.reversed_v(), low.swapped()], [low, top]] {
        let mut shapes = Shapes::default();
        let piece = |part: &SplineSurface| Piece::whole(part.clone()).expect("a piece");
        let sewn = stitch_pieces(&mut shapes, &parts.each_ref().map(piece), 1e-6, false).unwrap();
        let sheet = &sewn.bodies[0];
        let own = topology(&shapes, sheet).unwrap();
        assert_eq!((sewn.bodies.len(), own.faces.len(), own.edges.len()), (1, 2, 7));
        let (_, distance) = merge_faces(&mut shapes, sheet, &own, &[0, 1], 0.001).unwrap();
        assert!(distance < 1e-9, "{distance}");
    }
}

/// A round knob with a rounded top edge: its side, the rounding and the top.
fn knob(shapes: &mut Shapes) -> Body {
    let body = upright(shapes, 15.0, 0.0, 20.0, [0.0, 0.0]).unwrap();
    let parts = topology(shapes, &body).unwrap();
    let top = parts.edges.iter().position(|edge| edge.curve.start_point().z > 19.0).unwrap() as u32;
    let rounding = Rounding { edges: vec![top], radius: Radius::Constant(6.0), smooth: false };
    fillet(shapes, &body, &parts, &[rounding], false).unwrap()
}

#[test]
fn a_ring_and_a_round_cap() {
    let mut shapes = Shapes::default();
    let body = knob(&mut shapes);
    let parts = topology(&shapes, &body).unwrap();
    let kind = |face: &body::Face| match &shapes.surfaces[face.surface as usize] {
        Surface::Cylinder { .. } => 'c',
        Surface::Torus { .. } => 't',
        Surface::Plane { frame } if frame.origin.z > 1.0 => 'p',
        _ => ' ',
    };
    let kinds: Vec<char> = parts.faces.iter().map(kind).collect();
    let of = |wanted: &str| -> Vec<u32> {
        (0..).zip(&kinds).filter(|(_, kind)| wanted.contains(**kind)).map(|(face, _)| face).collect()
    };
    let (side, cap) = (of("ct"), of("tp"));
    merged(&mut shapes, &body, &side, 0.02);
    merged(&mut shapes, &body, &cap, 0.05);
}

#[test]
fn a_hole_stays_where_it_is() {
    let mut shapes = Shapes::default();
    let body = bent(&mut shapes);
    let drill = round(&mut shapes, 4.0, Vec3::new(30.0, -5.0, 12.0), Vec3::new(30.0, 40.0, 12.0)).unwrap();
    let body = cut(&mut shapes, &body, &[&drill]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let faces = walls(&shapes, &parts, |p| p.y < 14.0 && p.x > 1.0);
    let faces: Vec<u32> = faces
        .into_iter()
        .filter(|face| match &shapes.surfaces[parts.faces[*face as usize].surface as usize] {
            Surface::Cylinder { radius, .. } => *radius > 10.0,
            _ => true,
        })
        .collect();
    assert_eq!(faces.len(), 2);
    merged(&mut shapes, &body, &faces, 0.02);
}

#[test]
fn faces_of_a_sheet_and_faces_far_away() {
    let mut shapes = Shapes::default();
    let body = bent(&mut shapes);
    let parts = topology(&shapes, &body).unwrap();
    let gone = walls(&shapes, &parts, |p| p.y > 14.0 || p.x < 1.0);
    let sheet = delete_faces(&mut shapes, &body, &parts, &gone).unwrap();
    let own = topology(&shapes, &sheet).unwrap();
    let faces = walls(&shapes, &own, |_| true);
    assert_eq!(faces.len(), 2);
    merged_sheet(&mut shapes, &sheet, &faces);
    let place = num::Matrix { origin: Vec3::new(800.0, -650.0, 300.0), ..num::Matrix::IDENTITY };
    let far = feature::moved(&mut shapes, &body, &place).unwrap();
    let parts = topology(&shapes, &far).unwrap();
    let faces = walls(&shapes, &parts, |p| p.y < -636.0 && p.x > 801.0);
    merged(&mut shapes, &far, &faces, 0.02);
}

/// A surface body has no volume to compare.
fn merged_sheet(shapes: &mut Shapes, sheet: &Body, faces: &[u32]) {
    let before = topology(shapes, sheet).unwrap();
    let (result, distance) = merge_faces(shapes, sheet, &before, faces, 0.01).expect("one face");
    let after = topology(shapes, &result).unwrap();
    assert!(!result.solid && distance <= 0.01);
    assert_eq!((after.faces.len(), after.edges.len()), (before.faces.len() - 1, before.edges.len() - 1));
    let free =
        |parts: &Topology| parts.edges.iter().filter(|edge| edge.faces.len() == 1).map(|e| e.length).sum::<f64>();
    assert!((free(&before) - free(&after)).abs() < 1e-5);
}
