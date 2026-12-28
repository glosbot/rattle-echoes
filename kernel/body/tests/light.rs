// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The mesh for the eye: how far it may be from the body, and that it stays closed. The numbers are worked out by hand.

use body::{Body, Coarse, Light, Shapes, Topology, cut, light, topology};
use feature::{Axis, End, Extrude, cone, cuboid, extrude, sphere, torus};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::Vec3;
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn coarse(distance: f64, degrees: f64) -> Coarse {
    Coarse { distance, angle: degrees.to_radians(), normals: 1.5 * degrees.to_radians() }
}

/// Makes the mesh and checks what holds for every one. The answer has the topology and the mesh.
fn made(shapes: &Shapes, body: &Body, coarse: &Coarse) -> (Topology, Light) {
    let found = topology(shapes, body).unwrap();
    let light = light(shapes, body, &found, coarse).unwrap().unwrap();
    let place = |corner: u32| body.mesh.points[light.points[corner as usize].point as usize];
    let mut sides: BTreeMap<[u32; 2], i32> = BTreeMap::new();
    for corners in &light.triangles {
        let [a, b, c] = corners.map(place);
        let normal = (b - a).cross(c - a).unit().unwrap();
        let face = light.points[corners[0] as usize].face;
        let surface = &shapes.surfaces[found.faces[face as usize].surface as usize];
        // Places in the middle, on the sides and between, where a triangle is farthest from a round surface.
        for (s, t) in [(1.0 / 3.0, 1.0 / 3.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5), (0.25, 0.5), (0.5, 0.25)] {
            let off = surface.nearest(a + (b - a) * s + (c - a) * t).distance.abs();
            assert!(off <= light.distance.max(geom::DISTANCE), "{off} mm, but it says {}", light.distance);
            // Cylinders, cones and balls bend evenly along the sides of a triangle, the others need not.
            let is_even = !matches!(surface, Surface::Torus { .. } | Surface::Spline(_));
            let most = if is_even { 1.1 } else { 1.5 } * coarse.distance.max(geom::DISTANCE);
            assert!(off <= most, "{off} mm beside face {face}");
        }
        for &corner in corners {
            let seen = light.points[corner as usize];
            assert_eq!(seen.face, face);
            assert!((seen.normal.length() - 1.0).abs() < 1e-9);
            assert!(normal.dot(seen.normal) > 0.0, "a triangle of face {face} looks the wrong way");
        }
        let points = corners.map(|corner| light.points[corner as usize].point);
        for k in 0..3 {
            let (from, to) = (points[k], points[(k + 1) % 3]);
            assert!(from != to);
            *sides.entry([from.min(to), from.max(to)]).or_default() += if from < to { 1 } else { -1 };
        }
    }
    // Every side has two triangles that run along it in opposite ways; only a free border has one.
    let mut free: Vec<[u32; 2]> = sides.iter().filter(|(_, count)| **count != 0).map(|(side, _)| *side).collect();
    assert_eq!(found.edges.len(), light.lines.len());
    for (edge, line) in found.edges.iter().zip(&light.lines) {
        for ends in line.windows(2) {
            let side = [ends[0].min(ends[1]), ends[0].max(ends[1])];
            assert!(sides.contains_key(&side), "no triangle runs along a piece of an edge");
            if edge.faces.len() == 1 {
                free.retain(|other| *other != side);
            }
        }
    }
    assert!(free.is_empty(), "{} gaps", free.len());
    (found, light)
}

/// How many of the points lie on no edge.
fn inside(light: &Light) -> usize {
    let mut all: Vec<u32> = light.points.iter().map(|seen| seen.point).collect();
    all.sort();
    all.dedup();
    all.iter().filter(|point| !light.lines.iter().flatten().any(|other| other == *point)).count()
}

#[test]
fn a_hole_in_a_plate_keeps_as_many_sides_as_the_picture_needs() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, v(40.0, 30.0, 10.0)).unwrap();
    let ends = [-6.0, 6.0].map(|z| End { centre: v(3.0, 2.0, z), radius: 5.0 });
    let pin = cone(&mut shapes, ends[0], ends[1]).unwrap();
    let plate = cut(&shapes, &plate, &[&pin]).unwrap();
    // A piece of 12° is 5 · (1 − cos 6°) = 0.027 mm beside the circle, so the angle counts with 0.05 mm and the
    // distance with 0.01 mm: there a piece has at most 2 · acos(1 − 0.01 / 5) = 7.25°, and a circle at least 50 of
    // them.
    for (coarse, least, most) in [(coarse(0.05, 12.0), 30, 40), (coarse(0.01, 12.0), 50, 70)] {
        let (found, light) = made(&shapes, &plate, &coarse);
        let round = |(edge, line): (&body::Edge, &Vec<u32>)| edge.corners.is_none().then_some(line.len() - 1);
        let pieces: Vec<usize> = found.edges.iter().zip(&light.lines).filter_map(round).collect();
        assert_eq!(pieces.len(), 2);
        assert!(pieces.iter().all(|count| (least..=most).contains(count)), "{pieces:?}");
        assert_eq!(inside(&light), 0);
        // With n and m pieces: n + m on the wall, n + 4 and m + 4 on the faces around the hole, 8 on the other four.
        assert_eq!(light.triangles.len(), 2 * (pieces[0] + pieces[1]) + 16);
    }
}

#[test]
fn round_bodies_stay_round() {
    let mut shapes = Shapes::default();
    let axis = Axis { origin: v(0.0, 0.0, 1.0), direction: v(1.0, 2.0, 3.0) };
    let ball = sphere(&mut shapes, v(1.0, 2.0, 3.0), 5.0).unwrap();
    let ring = torus(&mut shapes, &axis, 20.0, 4.0).unwrap();
    for body in [ball, ring] {
        let coarse = coarse(0.05, 12.0);
        let (_, light) = made(&shapes, &body, &coarse);
        assert!(20 * light.triangles.len() < body.mesh.triangles.len(), "{} triangles", light.triangles.len());
        for corners in &light.triangles {
            let [a, b, c] = corners.map(|corner| light.points[corner as usize].normal);
            let least = a.dot(b).min(b.dot(c)).min(c.dot(a));
            assert!(least > (coarse.normals * 1.001).cos(), "{}°", least.acos().to_degrees());
        }
    }
}

#[test]
fn every_triangle_at_the_tip_of_a_cone_has_its_own_normal() {
    let mut shapes = Shapes::default();
    let ends = [(0.0, 10.0), (10.0, 0.0)].map(|(z, radius)| End { centre: v(0.0, 0.0, z), radius });
    let body = cone(&mut shapes, ends[0], ends[1]).unwrap();
    let (found, light) = made(&shapes, &body, &coarse(0.1, 12.0));
    let at_tip = light.points.iter().filter(|seen| body.mesh.points[seen.point as usize].z > 9.999);
    let normals: Vec<Vec3> = at_tip.map(|seen| seen.normal).collect();
    // The side leans by 45°, so do its normals.
    assert!(normals.iter().all(|normal| (normal.z - 0.5f64.sqrt()).abs() < 1e-9));
    // Nothing is between the tip and the edge at the bottom, so every triangle of the side ends at the tip.
    assert_eq!((found.edges.len(), inside(&light)), (1, 1));
    assert_eq!(normals.len(), light.lines[0].len() - 1);
}

#[test]
fn a_tube_without_ends_keeps_its_free_borders() {
    let mut shapes = Shapes::default();
    let circle = Curve::Circle { frame: Frame::WORLD, radius: 8.0 };
    let borders = [vec![(0, Segment { curve: circle, start: 0.0, end: TAU })]];
    let tube = Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: 20.0, taper: [0.0; 2], solid: false };
    let tube = extrude(&mut shapes, &tube).unwrap();
    let (_, light) = made(&shapes, &tube, &coarse(0.05, 12.0));
    let pieces: usize = light.lines.iter().map(|line| line.len() - 1).sum();
    assert_eq!((light.lines.len(), light.triangles.len()), (2, pieces));
    // A piece of 12° is 8 · (1 − cos 6°) = 0.044 mm beside the circle, so each of the two needs 30. Triangles that lean
    // keep some more.
    assert!((2 * 30..2 * 50).contains(&pieces), "{pieces}");
}

#[test]
fn edges_on_a_spline_surface_are_found_again() {
    let mut shapes = Shapes::default();
    let places = [v(10.0, 0.0, 0.0), v(3.0, 3.0, 0.0), v(0.0, 12.0, 0.0), v(-6.0, 2.0, 0.0), v(-2.0, -8.0, 0.0)];
    let outline = Spline::through_closed(&places).unwrap();
    let (start, end) = outline.domain();
    let spline = Segment { curve: Curve::Spline(Arc::new(outline)), start, end };
    let ellipse = Curve::Ellipse { frame: Frame::WORLD, major: 24.0, minor: 19.0 };
    let ellipse = Segment { curve: ellipse, start: 0.0, end: TAU };
    // Here the second search on the walls answers other last digits than the first.
    let away = Frame { origin: v(-92.0, 0.6, 0.1), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut bar = |outline: &Segment, place: Frame, end: f64| {
        let borders = [vec![(0, outline.clone())]];
        let bar = Extrude { place, borders: &borders, start: 0.0, end, taper: [0.0; 2], solid: true };
        extrude(&mut shapes, &bar).unwrap()
    };
    let slices = [bar(&spline, away, 0.8), bar(&ellipse, away, 7.0)];
    let bar = bar(&spline, Frame::WORLD, 20.0);
    for slice in slices {
        made(&shapes, &slice, &coarse(0.05, 12.0));
    }
    let balls = [4.0, 16.0].map(|z| sphere(&mut shapes, v(3.0, 3.0, z), 4.0).unwrap());
    let bar = cut(&shapes, &bar, &[&balls[0], &balls[1]]).unwrap();
    let (found, light) = made(&shapes, &bar, &coarse(0.05, 12.0));
    // Wall, two ends and two hollows. Each ball cuts one end and the wall.
    assert_eq!(found.faces.len(), 5);
    assert!(10 * light.triangles.len() < bar.mesh.triangles.len(), "{} triangles", light.triangles.len());
}

#[test]
fn nothing_goes_away_that_is_needed() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let (_, light) = made(&shapes, &ball, &coarse(1e-6, 0.01));
    assert_eq!(light.triangles.len(), ball.mesh.triangles.len());
}

#[test]
fn an_empty_body_has_an_empty_mesh() {
    let (shapes, body) = (Shapes::default(), Body { mesh: Default::default(), solid: true });
    let light = light(&shapes, &body, &Topology::default(), &coarse(0.1, 12.0)).unwrap();
    assert_eq!(light, Some(Light::default()));
}
