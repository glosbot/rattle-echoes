// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::*;
use body::{cut, join};
use feature::deform::{scale_along, transformed};
use feature::{Axis, allow_shrinkage, mirror, moved, scale, sphere, torus, turn};
use num::Matrix;
use std::f64::consts::PI;

/// Uneven, sheared and turned at once.
fn skewed() -> Matrix {
    Matrix { x: v(1.7, 0.2, -0.3), y: v(0.4, 0.8, 0.1), z: v(-0.2, 0.5, 2.3), origin: v(3.0, -4.0, 5.0) }
}

#[test]
fn every_kind_of_face_grows_by_the_determinant() {
    let mut shapes = Shapes::default();
    let axis = Axis { origin: v(1.0, 2.0, 3.0), direction: v(1.0, 2.0, 2.0) / 3.0 };
    let bodies = [
        (block(&mut shapes, v(0.0, 0.0, 0.0), v(3.0, 4.0, 5.0)), 60.0),
        (rod(&mut shapes, v(1.0, 0.0, 0.0), v(1.0, 6.0, 8.0), 3.0), 90.0 * PI),
        (
            cone(
                &mut shapes,
                End { centre: v(0.0, 0.0, 0.0), radius: 4.0 },
                End { centre: v(0.0, 0.0, 9.0), radius: 0.0 },
            )
            .unwrap(),
            48.0 * PI,
        ),
        (sphere(&mut shapes, v(2.0, 1.0, 0.0), 3.0).unwrap(), 36.0 * PI),
        (torus(&mut shapes, &axis, 8.0, 2.0).unwrap(), 64.0 * PI * PI),
    ];
    for matrix in [skewed(), Matrix { x: -skewed().x, ..skewed() }] {
        for (body, volume) in &bodies {
            let new = transformed(&mut shapes, body, &matrix).unwrap();
            sound(&shapes, &new, volume * matrix.determinant().abs(), FACETS);
        }
    }
}

#[test]
fn a_part_with_holes_keeps_its_faces_and_edges() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-20.0, -10.0, 0.0), v(20.0, 10.0, 6.0));
    let hole = rod(&mut shapes, v(-8.0, 0.0, -1.0), v(-8.0, 0.0, 7.0), 4.0);
    let knob = sphere(&mut shapes, v(9.0, 0.0, 6.0), 5.0).unwrap();
    let whole = join(&shapes, &[&cut(&shapes, &plate, &[&hole]).unwrap(), &knob]).unwrap();
    let old = topology(&shapes, &whole).unwrap();
    let volume = measure(&shapes, &whole).unwrap().volume;
    let matrix = scale_along(&Frame::WORLD, [1.0, 2.0, 0.5]).unwrap();
    let new = transformed(&mut shapes, &whole, &matrix).unwrap();
    sound(&shapes, &new, volume, FACETS);
    let parts = topology(&shapes, &new).unwrap();
    assert_eq!((parts.faces.len(), parts.edges.len()), (old.faces.len(), old.edges.len()));
    let ellipses = parts.edges.iter().filter(|edge| {
        matches!(edge.curve.curve, Curve::Ellipse { major, minor, .. }
            if (major - 8.0).abs() < 1e-6 && (minor - 4.0).abs() < 1e-6)
    });
    assert_eq!(ellipses.count(), 2);
    // There and back again
    let back = transformed(&mut shapes, &new, &scale_along(&Frame::WORLD, [1.0, 0.5, 2.0]).unwrap()).unwrap();
    sound(&shapes, &back, volume, FACETS);
    assert_eq!(kinds(&shapes, &back)[0], kinds(&shapes, &whole)[0]);
}

#[test]
fn round_walls_along_the_axis_stay_round() {
    let mut shapes = Shapes::default();
    let pin = rod(&mut shapes, v(0.0, 0.0, 0.0), v(0.0, 0.0, 10.0), 3.0);
    let long = scale_along(&Frame::WORLD, [2.0, 2.0, 5.0]).unwrap();
    let new = transformed(&mut shapes, &pin, &long).unwrap();
    assert_eq!(kinds(&shapes, &new), [2, 1, 0, 0, 0, 0]);
    sound(&shapes, &new, 1800.0 * PI, 1e-9);
    let flat = scale_along(&Frame::WORLD, [2.0, 1.0, 1.0]).unwrap();
    let new = transformed(&mut shapes, &pin, &flat).unwrap();
    assert_eq!(kinds(&shapes, &new), [2, 0, 0, 0, 0, 1]);
}

#[test]
fn small_round_bodies_grow_as_much_as_one_likes() {
    let mut shapes = Shapes::default();
    // The smallest input of the note in `made/faults/mesh_make.md`
    let pin = rod(&mut shapes, v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 0.3);
    for factor in [1.2, 1.26, 10.0, 1000.0] {
        let new = moved(&mut shapes, &pin, &scale(Vec3::ZERO, factor).unwrap()).unwrap();
        assert_eq!(kinds(&shapes, &new), [2, 1, 0, 0, 0, 0]);
        sound(&shapes, &new, 0.09 * PI * factor.powi(3), 1e-8);
        // The facets are as fine as those of a pin made at that size
        let far = |p: &Vec3| p.x.hypot(p.y) - 0.3 * factor;
        let off = new.mesh.triangles.iter().map(|t| {
            let [a, b, c] = t.map(|i| new.mesh.points[i as usize]);
            [(a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0]
                .iter()
                .filter(|p| (p.z - 0.5 * factor).abs() < 0.499 * factor)
                .map(|p| far(p).abs())
                .fold(0.0, f64::max)
        });
        assert!(off.fold(0.0, f64::max) <= geom::DISTANCE * 1.25 + 1e-9, "{factor}");
    }
    // Larger and mirrored at once
    let ball = sphere(&mut shapes, v(1.0, 0.0, 0.0), 0.5).unwrap();
    let cap = block(&mut shapes, v(0.0, -1.0, 0.1), v(2.0, 1.0, 1.0));
    let cap = cut(&shapes, &ball, &[&cap]).unwrap();
    let volume = PI * 0.6 * 0.6 * (1.5 - 0.6) / 3.0;
    let large = mirror(&Frame::WORLD).unwrap().then(&scale(v(5.0, 5.0, 5.0), 30.0).unwrap());
    let new = moved(&mut shapes, &cap, &large).unwrap();
    sound(&shapes, &new, volume * 27000.0, FACETS);
}

#[test]
fn shrinkage_is_the_same_change() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 10.0).unwrap();
    let parts = topology(&shapes, &ball).unwrap();
    let one = allow_shrinkage(&mut shapes, &ball, &parts, &Frame::WORLD, [0.5, 0.0, 0.0]).unwrap();
    let two = transformed(&mut shapes, &ball, &scale_along(&Frame::WORLD, [2.0, 1.0, 1.0]).unwrap()).unwrap();
    assert_eq!(measure(&shapes, &one).unwrap(), measure(&shapes, &two).unwrap());
}

#[test]
fn a_flat_or_endless_change_is_refused() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 1.0).unwrap();
    let flat = Matrix { z: Vec3::ZERO, ..Matrix::IDENTITY };
    refused(transformed(&mut shapes, &ball, &flat), "flat");
    refused(transformed(&mut shapes, &ball, &Matrix { x: v(1.0, 1.0, 1.0), y: v(1.0, 1.0, 1.0), ..flat }), "flat");
    refused(transformed(&mut shapes, &ball, &Matrix { x: v(f64::NAN, 0.0, 0.0), ..Matrix::IDENTITY }), "not finite");
    refused(scale_along(&Frame::WORLD, [1.0, 0.0, 1.0]), "scaled");
    refused(scale_along(&Frame::WORLD, [1.0, -1.0, 1.0]), "scaled");
    // A turn is a change that keeps shapes
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turned = transformed(&mut shapes, &ball, &turn(&axis, 1.0).unwrap()).unwrap();
    assert_eq!(kinds(&shapes, &turned), [0, 0, 0, 1, 0, 0]);
    let nothing = Body { mesh: body::Mesh::default(), solid: true };
    assert!(transformed(&mut shapes, &nothing, &skewed()).unwrap().mesh.triangles.is_empty());
}
