// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! GLB: the facts about faces and edges, the looks and the normals.

use crate::bodies::{ball, knob, odd, plate, v};
use crate::parse::{list, read, text};
use crate::{data, file};
use body::{Body, Coarse, Shapes, topology};
use feature::End;
use io::exact::Color;
use io::glb::{self, Shape};
use io::json::Json;
use io::{Item, Look, Part, Scene};
use num::{Matrix, Vec3};
use std::collections::{BTreeMap, BTreeSet};

fn look(name: &str, rgb: [f64; 3], opacity: f64) -> Look {
    Look { color: Color { name: name.into(), rgb, opacity }, metalness: 0.0, roughness: 0.6 }
}

fn scene<'a>(shapes: &'a Shapes, bodies: &'a [(&'a str, Body)]) -> Scene<'a> {
    let part = |(name, body): &'a (&str, Body)| Part { name, body, look: Some(0), faces: Vec::new() };
    Scene {
        name: "Parts",
        program: "rattle test",
        shapes,
        looks: vec![look("white", [0.9, 0.9, 0.9], 1.0), look("glass", [0.5, 0.0, 1.0], 0.25)],
        parts: bodies.iter().map(part).collect(),
        items: bodies.iter().enumerate().map(|(part, (name, _))| Item { name, part, place: None }).collect(),
    }
}

/// `body::topology` finds edges within a millionth, so an area can be off by a millionth of a millimetre times the length
/// of its border.
fn close(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(a), Json::Number(b)) => (a - b).abs() < 2e-6 + 1e-6 * a.abs(),
        (Json::List(a), Json::List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b)),
        (Json::Object(a), Json::Object(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|((k, a), (l, b))| k == l && close(a, b))
        }
        _ => a == b,
    }
}

/// `topology.json` was written down by hand, from the sizes of the three bodies.
#[test]
fn faces_and_edges_have_their_exact_sizes() {
    let mut shapes = Shapes::default();
    let bodies = [("Plate", plate(&mut shapes)), ("Knob", knob(&mut shapes)), ("Ball", ball(&mut shapes, 3.0))];
    let ours = read(&glb::write(&scene(&shapes, &bodies)).unwrap());
    let theirs = Json::read(&file(data("topology.json"))).unwrap();
    for mesh in &ours.meshes {
        let (ours, wanted) = (mesh.topology.as_ref().unwrap(), theirs.get(&mesh.name).unwrap());
        for (kind, free) in [("faces", &["id", "surface", "origin", "look"][..]), ("edges", &["id", "faces", "normal"])]
        {
            // The order of faces and edges is free, and so are the point of a plane and the side of a circle's normal.
            let strip = |entry: &Json| {
                let Json::Object(entries) = entry else { panic!("no object") };
                Json::Object(entries.iter().filter(|(key, _)| !free.contains(&key.as_str())).cloned().collect())
            };
            let mut left: Vec<Json> = list(wanted, kind).iter().map(strip).collect();
            for entry in list(ours, kind) {
                let entry = strip(entry);
                let same = left.iter().position(|other| close(other, &entry));
                let same = same.unwrap_or_else(|| panic!("{}: {} not in {left:?}", mesh.name, entry.write().unwrap()));
                left.remove(same);
            }
            assert!(left.is_empty(), "{}: {left:?}", mesh.name);
        }
    }
    let count = |i: usize| (list(ours.meshes[i].topology.as_ref().unwrap(), "edges").len(), ours.shapes[i].lines.len());
    assert_eq!(count(2), (0, 0));
}

/// Fewer triangles, but the same sizes, faces and edges, on corners and normals that the full mesh has as well.
#[test]
fn a_shape_for_the_eye_says_the_same() {
    let mut shapes = Shapes::default();
    let coarse = Coarse { distance: 0.05, angle: 0.2, normals: 0.3 };
    for body in [odd(&mut shapes), knob(&mut shapes), ball(&mut shapes, 3.0)] {
        let (full, facts) = Shape::new(&shapes, &body, &BTreeMap::new()).unwrap();
        let found = topology(&shapes, &body).unwrap();
        let light = Shape::light(&shapes, &body, &found, &BTreeMap::new(), &coarse).unwrap().unwrap();
        assert_eq!(light.topology, facts);
        let shape = light.shape;
        assert!(shape.triangles.len() < full.triangles.len() / 2 && shape.lines.len() <= full.lines.len());
        assert!((geom::DISTANCE..=1.5 * 0.05).contains(&light.distance), "{}", light.distance);
        assert_eq!([shape.normals.len(), shape.faces.len()], [shape.points.len(); 2]);
        assert_eq!(shape.edges.len(), shape.lines.len());
        let bits = |p: &[f32; 3]| p.map(f32::to_bits);
        let known: BTreeSet<_> = full.points.iter().map(bits).collect();
        assert!(shape.points.iter().chain(&shape.lines).all(|p| known.contains(&bits(p))));
        let edges = |shape: &Shape| shape.edges.iter().map(|edge| *edge as u32).collect::<BTreeSet<u32>>();
        assert_eq!(edges(&shape), edges(&full));
        assert!(shape.normals.iter().all(|normal| (vector(*normal).length() - 1.0).abs() < 1e-6));
    }
}

fn vector(p: [f32; 3]) -> Vec3 {
    v(p[0].into(), p[1].into(), p[2].into())
}

/// With KEEP as a folder, the file stays there for a program that checks GLB files.
#[test]
fn every_kind_of_edge_and_a_face_with_its_own_look() {
    let mut shapes = Shapes::default();
    let bodies = [("Odd", odd(&mut shapes)), ("Knob", knob(&mut shapes))];
    let mut scene = scene(&shapes, &bodies);
    scene.parts[0].faces = vec![(2, 1)];
    scene.items.push(Item {
        name: "Knob 2",
        part: 1,
        place: Some(Matrix { origin: Vec3::X * 30.0, ..Matrix::IDENTITY }),
    });
    let bytes = glb::write(&scene).unwrap();
    assert!(bytes == glb::write(&scene).unwrap(), "the same scene gives the same bytes");
    if let Ok(folder) = std::env::var("KEEP") {
        std::fs::write(format!("{folder}/ours.glb"), &bytes).unwrap();
    }
    let glb = read(&bytes);
    assert!(glb.write().unwrap() == bytes);
    assert_eq!((glb.shapes.len(), glb.meshes.len(), glb.nodes.len()), (2, 2, 3));
    let topology = glb.meshes[0].topology.as_ref().unwrap();
    let kinds: Vec<&str> = list(topology, "edges").iter().map(|edge| text(edge, "kind")).collect();
    for (kind, count) in [("ellipse", 2), ("circle", 1), ("arc", 2), ("spline", 0)] {
        assert_eq!(kinds.iter().filter(|other| **other == kind).count(), count, "{kind} in {kinds:?}");
    }
    let looks: Vec<Option<&str>> =
        list(topology, "faces").iter().map(|face| face.get("look").and_then(Json::as_text)).collect();
    assert!(looks.iter().enumerate().all(|(i, look)| *look == (i == 2).then_some("glass")), "{looks:?}");
    // Every normal has length 1 and lies on the outside of its triangles
    for shape in &glb.shapes {
        for t in shape.triangles.chunks(3) {
            let p = [0, 1, 2].map(|k| vector(shape.points[t[k] as usize]));
            let across = (p[1] - p[0]).cross(p[2] - p[0]).unit().unwrap();
            for &corner in t {
                let normal = vector(shape.normals[corner as usize]);
                assert!((normal.length() - 1.0).abs() < 1e-6 && normal.dot(across) > 0.99, "{normal:?} {across:?}");
            }
        }
    }
}

/// The axis of a cone points to where the cone is wider, whichever way it was made.
#[test]
fn the_axis_of_a_cone_points_to_its_wide_end() {
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let mut cone = |from: End, to: End| feature::cone(&mut shapes, from, to).unwrap();
    let bodies = [
        ("Up", cone(end(0.0, 2.0), end(4.0, 5.0))),
        ("Up, from above", cone(end(4.0, 5.0), end(0.0, 2.0))),
        ("Down", cone(end(0.0, 5.0), end(4.0, 2.0))),
        ("Down, from above", cone(end(4.0, 2.0), end(0.0, 5.0))),
    ];
    let glb = read(&glb::write(&scene(&shapes, &bodies)).unwrap());
    for (mesh, way) in glb.meshes.iter().zip([1.0, 1.0, -1.0, -1.0]) {
        let faces = list(mesh.topology.as_ref().unwrap(), "faces");
        let face = faces.iter().find(|face| text(face, "kind") == "cone").unwrap();
        let wanted = Json::List([0.0, 0.0, way].map(Json::Number).to_vec());
        let direction = face.get("axis").and_then(|axis| axis.get("direction")).unwrap();
        assert!(close(direction, &wanted), "{}: {}", mesh.name, face.write().unwrap());
    }
}

#[test]
fn a_body_without_known_faces_is_shown_as_triangles() {
    let mut shapes = Shapes::default();
    let bodies = [("Knob", knob(&mut shapes))];
    let none = Shapes::default();
    let glb = read(&glb::write(&scene(&none, &bodies)).unwrap());
    let topology = glb.meshes[0].topology.as_ref().unwrap();
    assert_eq!((text(topology, "basis"), list(topology, "edges").len()), ("facets", 0));
    assert!(text(&glb.about, "note").starts_with("Knob is shown as triangles only."));
}
