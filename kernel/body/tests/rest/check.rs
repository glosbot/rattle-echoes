// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges and triangles that lie beside their faces: sound bodies, and bodies whose stored edge or point was moved by a
//! known amount.

use crate::judged;
use body::measure::deviation;
use body::{Body, Border, Mesh, Shapes, astray, examine, measure, topology, topology_and_astray};
use feature::{End, Radius, Rounding, cone, cuboid, fillet, sphere};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Vec3};
use std::sync::Arc;

/// Edges of a sound body lie this close to their faces, and its triangles this close to their surfaces (mm).
const EDGE: f64 = 0.001;
const TRIANGLE: f64 = 0.002;

fn boxed(shapes: &mut Shapes, size: Vec3, at: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size).unwrap()
}

/// A box of 10 x 6 x 4 with one edge along x of the top rounded with a radius of 2.
fn rounded(shapes: &mut Shapes) -> Body {
    let block = boxed(shapes, Vec3::new(10.0, 6.0, 4.0), Vec3::ZERO);
    let parts = topology(shapes, &block).unwrap();
    let is_top_front = |e: &u32| {
        let edge = &parts.edges[*e as usize].curve;
        let (a, b) = (edge.start_point(), edge.end_point());
        [a, b].iter().all(|p| p.y.abs() < 1e-9 && (p.z - 4.0).abs() < 1e-9)
    };
    let edges = (0..12).filter(is_top_front).collect();
    let rounding = Rounding { edges, radius: Radius::Constant(2.0), smooth: false };
    fillet(shapes, &block, &parts, &[rounding], true).unwrap()
}

fn sound(name: &str, shapes: &Shapes, body: &Body) {
    let found = deviation(shapes, body).unwrap();
    let edge = found.edges.iter().fold(0.0f64, |a, &b| a.max(b));
    assert!(edge <= EDGE, "{name}: an edge lies {edge} mm beside its faces");
    assert!(found.triangles <= TRIANGLE + 1e-9, "{name}: triangle {} is {} mm off", found.triangle, found.triangles);
    assert!(astray(shapes, body).unwrap().is_empty(), "{name}");
    let (parts, gone) = topology_and_astray(shapes, body).unwrap();
    assert!(gone.is_empty(), "{name}");
    assert_eq!(parts.edges.len(), found.edges.len());
    let (same, size) = examine(shapes, body).unwrap();
    assert_eq!((same, size.unwrap()), (parts, measure(shapes, body).unwrap()), "{name}");
}

#[test]
fn sound_bodies_give_nothing() {
    let mut shapes = Shapes::default();
    let size = Vec3::new(10.0, 6.0, 4.0);
    let block = boxed(&mut shapes, size, Vec3::ZERO);
    let z = |radius: f64, at: f64| End { centre: Vec3::new(5.0, 3.0, at), radius };
    let bar = cone(&mut shapes, z(1.5, -1.0), z(1.5, 5.0)).unwrap();
    let pin = cone(&mut shapes, z(2.5, 2.0), z(0.5, 7.0)).unwrap();
    let ball = sphere(&mut shapes, Vec3::new(0.0, 0.0, 4.0), 2.0).unwrap();
    let drilled = body::cut(&shapes, &block, &[&bar]).unwrap();
    let pointed = body::join(&shapes, &[&drilled, &pin]).unwrap();
    let dented = body::cut(&shapes, &pointed, &[&ball]).unwrap();
    let rounded = rounded(&mut shapes);
    let far = boxed(&mut shapes, size, Vec3::new(1e5, -2e5, 3e4));
    let parts = [("block", &block), ("drilled", &drilled), ("pointed", &pointed), ("dented", &dented)];
    for (name, body) in parts.into_iter().chain([("rounded", &rounded), ("far", &far)]) {
        sound(name, &shapes, body);
    }
    assert_eq!(body::rough(&shapes, &[&block, &bar], &drilled), None);
    assert_eq!(body::rough(&shapes, &[&drilled, &pin], &pointed), None);
}

#[test]
fn judged_bodies_are_sound() {
    for case in judged::cases("validate-rest-inside") {
        let mut shapes = Shapes::default();
        let body = crate::inside::solid(&mut shapes, &case).unwrap();
        sound(&case.name, &shapes, &body);
    }
}

/// A cubic from one end to the other of a straight edge that goes up by `high`, through the middle, and down.
fn wave(from: Vec3, to: Vec3, high: f64) -> Segment {
    // The largest height of the curve is 0.288675 times the height of its two middle points.
    let up = Vec3::Z * (high / 0.288_675_134_594_813);
    let at = |share: f64| from + (to - from) * share;
    let points = vec![from, at(1.0 / 3.0) + up, at(2.0 / 3.0) - up, to];
    let spline = Spline { degree: 3, knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

#[test]
fn a_stored_wave_is_found_with_its_height() {
    let mut shapes = Shapes::default();
    let block = boxed(&mut shapes, Vec3::new(10.0, 6.0, 4.0), Vec3::ZERO);
    let own = topology(&shapes, &block).unwrap();
    let chosen = own.edges.iter().position(|edge| {
        let (a, b) = (edge.curve.start_point(), edge.curve.end_point());
        [a, b].iter().all(|p| p.y.abs() < 1e-9 && (p.z - 4.0).abs() < 1e-9)
    });
    let edge = &own.edges[chosen.unwrap()];
    let [a, b] = [0, 1].map(|k| own.faces[edge.faces[k] as usize].surface);
    // The length of the wave is longer than the 10 mm by 10.8 h² / 10, and `astray` sees from 4·0.01²/10 mm on.
    let least = (4e-4 / 10.8f64).sqrt();
    for high in [1.0, 0.02, 2.0 * least, 0.5 * least, 0.002] {
        let mut file = shapes.clone();
        let curve = wave(edge.curve.start_point(), edge.curve.end_point(), high);
        file.borders.push(Border { surfaces: [a.min(b), a.max(b)], curve });
        let found = deviation(&file, &block).unwrap();
        let at = chosen.unwrap();
        assert!((found.edges[at] - high).abs() <= 1e-6 * high, "{high}: {}", found.edges[at]);
        let others = found.edges.iter().enumerate().filter(|(i, _)| *i != at);
        assert!(others.into_iter().all(|(_, &d)| d < 1e-9), "{high}");
        assert!(found.triangles < 1e-9);
        assert_eq!(astray(&file, &block).unwrap().len(), usize::from(high > least), "{high}");
    }
}

#[test]
fn a_stored_line_beside_a_smooth_edge_is_found() {
    let mut shapes = Shapes::default();
    let body = rounded(&mut shapes);
    let top =
        |border: &Border| matches!(border.curve.curve, Curve::Line { origin, .. } if (origin.z - 4.0).abs() < 1e-9);
    let at = shapes.borders.iter().position(top).expect("the edge of the rounding on the top");
    // Off the top face by 0.0005 to 0.004 mm: the mesh points lie so close that the stored line counts.
    for off in [0.0, 0.0005, 0.0015, 0.004] {
        let mut file = shapes.clone();
        let Curve::Line { origin, direction } = file.borders[at].curve.curve else { panic!("a line") };
        file.borders[at].curve.curve = Curve::Line { origin: origin + Vec3::Z * off, direction };
        let found = deviation(&file, &body).unwrap();
        let worst = found.edges.iter().fold(0.0f64, |a, &b| a.max(b));
        assert!((worst - off).abs() < 1e-6, "{off}: {worst}");
        assert_eq!(found.edges.iter().filter(|&&d| d > EDGE).count(), usize::from(off > EDGE), "{off}");
        assert!(astray(&file, &body).unwrap().is_empty(), "a line of the same length is not astray");
    }
}

#[test]
fn a_moved_corner_of_the_mesh_is_found() {
    let mut shapes = Shapes::default();
    let block = boxed(&mut shapes, Vec3::new(10.0, 6.0, 4.0), Vec3::ZERO);
    // The first corner moved by `off` along (1, 1, 1): beside each of the faces there by `off`.
    let moved = |off: f64| {
        let mut body = block.clone();
        body.mesh.points[0] = body.mesh.points[0] + Vec3::new(off, off, off);
        body
    };
    for off in [0.001, 0.003, 0.008] {
        let found = deviation(&shapes, &moved(off)).unwrap();
        assert!((found.triangles - off).abs() < 1e-9, "{off}: {}", found.triangles);
        let surface = moved(off).mesh.surfaces[found.triangle as usize];
        assert!(matches!(shapes.surfaces[surface as usize], Surface::Plane { .. }));
    }
    // Beyond 0.01 mm it is no face of that surface any more.
    let error = deviation(&shapes, &moved(0.05)).unwrap_err();
    assert_eq!(error.fault, Fault::Broken);
    // The middle of a side from the moved corner is half as far off.
    assert!(error.text.contains("0.025") && error.text.contains("away from the surface"), "{error}");
}

#[test]
fn an_empty_body_has_nothing_beside_it() {
    let shapes = Shapes::default();
    let empty = Body { mesh: Mesh::default(), solid: true };
    let found = deviation(&shapes, &empty).unwrap();
    assert_eq!((found.edges.len(), found.triangles), (0, 0.0));
    assert!(astray(&shapes, &empty).unwrap_err().text.contains("empty"));
}
