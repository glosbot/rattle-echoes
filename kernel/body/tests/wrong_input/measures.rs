// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Boxes, inertia, distances, overlaps, points inside a body and on a face.

use crate::{Call, NO_NUMBERS, broken, check, cube, error};
use body::measure::{
    Bounds, Patch, Thing, Tree, apart, bounds, deviation, exact_inertia, exact_place, inertia, point_on_face, values,
    values_between,
};
use body::{Body, Mesh, Shapes, topology};
use geom::{Curve, Frame, Segment};
use num::{Matrix, Vec3};

#[test]
fn broken_bodies_and_numbers_that_lead_nowhere() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let parts = topology(&shapes, &good).unwrap();
    let tree = Tree::new(&good.mesh).unwrap();
    let mut table: Vec<Call> = Vec::new();
    for (name, bad) in broken(&mut shapes) {
        if name == "foreign" || name == "surface" {
            continue;
        }
        let word = match name {
            "corner" => "does not exist",
            "fewer" => "one surface number",
            "huge" => "too large",
            _ => "not a finite",
        };
        if name != "huge" {
            table.push((format!("bounds, {name}"), error(bounds(&bad.mesh, &Frame::WORLD)), word));
            table.push((format!("tree, {name}"), error(Tree::new(&bad.mesh)), word));
            table.push((format!("deviation, {name}"), error(deviation(&shapes, &bad)), word));
        }
        table.push((format!("inertia, {name}"), error(inertia(&bad)), word));
        table.push((format!("exact_inertia, {name}"), error(exact_inertia(&shapes, &bad)), word));
    }
    // The topology of one body with the mesh of another
    let empty = Mesh::default();
    let mut short = good.mesh.clone();
    short.points.truncate(3);
    for (name, mesh) in [("empty", &empty), ("short", &short)] {
        let face = Thing::Face { shapes: &shapes, mesh, topology: &parts, face: 3 };
        let foreign = "does not belong";
        table.push((format!("patch, {name}"), error(Patch::new(&shapes, mesh, &parts, 3)), foreign));
        table.push((format!("point_on_face, {name}"), error(point_on_face(&shapes, mesh, &parts, 3)), foreign));
        table.push((format!("values, {name}"), error(values(&face, &Matrix::IDENTITY)), foreign));
        let point = Thing::Point(Vec3::ZERO);
        table.push((format!("apart, {name}"), error(apart(&face, &point, &Matrix::IDENTITY)), foreign));
        let both = [(&face, &Matrix::IDENTITY), (&point, &Matrix::IDENTITY)];
        table.push((format!("values_between, {name}"), error(values_between(both)), foreign));
    }
    for number in [6, usize::MAX] {
        let face = Thing::Face { shapes: &shapes, mesh: &good.mesh, topology: &parts, face: number };
        let foreign = "does not belong";
        table.push((format!("patch {number}"), error(Patch::new(&shapes, &good.mesh, &parts, number)), foreign));
        let found = point_on_face(&shapes, &good.mesh, &parts, number);
        table.push((format!("point_on_face {number}"), error(found), foreign));
        table.push((format!("values {number}"), error(values(&face, &Matrix::IDENTITY)), foreign));
    }
    let thing = Thing::Body { shapes: &shapes, mesh: &good.mesh, topology: &parts, tree: &tree };
    for tolerance in [-1.0, 0.006, 1e300].into_iter().chain(NO_NUMBERS) {
        let found = exact_place(&thing, Vec3::ZERO, tolerance);
        table.push((format!("exact_place, tolerance {tolerance}"), error(found), "tolerance"));
    }
    for x in NO_NUMBERS {
        let p = Vec3::X * x;
        table.push((format!("exact_place {x}"), error(exact_place(&thing, p, 0.0)), "finite"));
        let far = Matrix { origin: p, ..Matrix::IDENTITY };
        let line = Segment { curve: Curve::Line { origin: p, direction: Vec3::X }, start: 0.0, end: 1.0 };
        table.push((
            format!("apart to a point {x}"),
            error(apart(&thing, &Thing::Point(p), &Matrix::IDENTITY)),
            "finite",
        ));
        table.push((format!("apart moved by {x}"), error(apart(&thing, &thing, &far)), "keep their size"));
        let axis = Thing::Axis { origin: p, direction: Vec3::Z };
        table.push((format!("apart to an axis {x}"), error(apart(&thing, &axis, &Matrix::IDENTITY)), "finite"));
        let edge = Thing::Edge(line);
        table.push((format!("apart to an edge {x}"), error(apart(&thing, &edge, &Matrix::IDENTITY)), "finite"));
        table.push((format!("values moved by {x}"), error(values(&thing, &far)), "keep their size"));
        let both = [(&thing, &far), (&thing, &Matrix::IDENTITY)];
        table.push((format!("values_between moved by {x}"), error(values_between(both)), "keep their size"));
        let face = Patch::new(&shapes, &good.mesh, &parts, 0).unwrap();
        table.push((format!("patch bounds moved by {x}"), error(face.bounds(&far)), "shape of the face"));
    }
    let flat = Matrix { x: Vec3::ZERO, ..Matrix::IDENTITY };
    table.push(("apart flattened".into(), error(apart(&thing, &thing, &flat)), "keep their size"));
    table.push(("values flattened".into(), error(values(&thing, &flat)), "keep their size"));
    table.push(("values of a point".into(), error(values(&Thing::Point(Vec3::ZERO), &Matrix::IDENTITY)), "no size"));
    check(&table);
}

#[test]
fn harmless_values_where_no_error_can_be_given() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let parts = topology(&shapes, &good).unwrap();
    let tree = Tree::new(&good.mesh).unwrap();
    let face = Patch::new(&shapes, &good.mesh, &parts, 0).unwrap();
    let inside = Vec3::new(1.0, 1.0, 1.0);
    for x in NO_NUMBERS {
        assert_eq!(tree.place(Vec3::X * x, 0.0), None);
        assert_eq!(tree.place(inside, x), None);
        assert_eq!(tree.place_apart(Vec3::X * x), None);
        assert!(Tree::line(&[Vec3::X * x]).is_none());
        assert_eq!(face.point(x, 0.0), None);
        assert_eq!(face.normal(0.0, x), None);
        assert!(!face.has(x, 0.0) && !face.has(0.0, x));
    }
    assert!(Tree::line(&[]).is_none());
    assert!(Bounds::of_curves(std::iter::empty()).is_none());
    assert!(!face.has(1e300, -1e300));
    let sheet = Body { solid: false, ..good };
    let open = Tree::new(&sheet.mesh).unwrap();
    // Closed triangles are a volume whatever the body says.
    assert!(open.place(inside, 0.0).is_some() && tree.place(inside, 0.0).is_some());
}
