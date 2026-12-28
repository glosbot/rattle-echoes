// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The example in README.md, word for word.

use body::measure::{Place, Tree};
use body::{Body, Mesh, Shapes, measure, topology};
use geom::{Frame, Surface};
use num::Vec3;

#[test]
fn the_example() {
    // A corner cut off a cube of 6 mm: three faces along the axes and a slanted one.
    let corners = [Vec3::ZERO, Vec3::X * 6.0, Vec3::Y * 6.0, Vec3::Z * 6.0];
    let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    let mesh = Mesh { points: corners.to_vec(), triangles, surfaces: vec![0, 1, 2, 3] };
    let plane = |through, normal| Surface::Plane { frame: Frame::around(through, normal).unwrap() };
    let slanted = plane(corners[1], Vec3::new(1.0, 1.0, 1.0));
    let planes = vec![plane(Vec3::ZERO, -Vec3::Z), plane(Vec3::ZERO, -Vec3::Y), plane(Vec3::ZERO, -Vec3::X), slanted];
    let (shapes, body) = (Shapes { surfaces: planes, borders: Vec::new() }, Body { mesh, solid: true });

    let size = measure(&shapes, &body).unwrap();
    assert!((size.volume - 36.0).abs() < 1e-9);
    assert!((size.centre - Vec3::new(1.5, 1.5, 1.5)).length() < 1e-9);
    let faces = topology(&shapes, &body).unwrap();
    assert_eq!((faces.faces.len(), faces.edges.len(), faces.corners.len()), (4, 6, 4));
    let tree = Tree::new(&body.mesh).unwrap();
    assert_eq!(tree.place(Vec3::new(1.0, 1.0, 1.0), 1e-6), Some(Place::Inside));
    assert!((tree.nearest(Vec3::new(6.0, 6.0, 6.0)).distance - 12.0 / 3f64.sqrt()).abs() < 1e-9);
}
