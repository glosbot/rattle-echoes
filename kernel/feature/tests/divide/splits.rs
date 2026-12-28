// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids and surface bodies split by surfaces that end inside.

use crate::*;
use body::Mesh;
use body::partition::{common_sheet, split_solid};
use feature::{End, Knife, cone, sphere, split};

fn sizes(shapes: &Shapes, parts: &[Body]) -> Vec<f64> {
    parts.iter().map(|part| volume(shapes, part)).collect()
}

#[test]
fn a_block_by_walls_that_end_inside() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [0.0; 3], [10.0; 3]);
    // Two walls that only together divide it
    let one = wall(&mut shapes, path(&[(4.0, -1.0), (4.0, 6.0)]), -1.0, 11.0);
    let two = wall(&mut shapes, path(&[(-1.0, 6.0), (4.0, 6.0)]), -1.0, 11.0);
    same(&sizes(&shapes, &split_solid(&shapes, &a, &[&one, &two]).unwrap()), &[760.0, 240.0]);
    same(&sizes(&shapes, &split_solid(&shapes, &a, &[&one]).unwrap()), &[1000.0]);
    // One wall, made longer
    let small = wall(&mut shapes, path(&[(4.0, 3.0), (4.0, 6.0)]), 2.0, 5.0);
    assert!(split(&mut shapes, &a, Knife::Body { body: &small, extend: false }).is_err());
    let made = split(&mut shapes, &a, Knife::Body { body: &small, extend: true }).unwrap();
    let mut found = sizes(&shapes, &made);
    found.sort_by(f64::total_cmp);
    same(&found, &[400.0, 600.0]);
}

#[test]
fn a_block_by_an_angle_and_by_a_half_tube() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-10.0, -10.0, 0.0], [20.0, 20.0, 10.0]);
    let angle = wall(&mut shapes, path(&[(-3.0, 2.0), (2.0, 2.0), (2.0, -3.0)]), 3.0, 6.0);
    let made = split(&mut shapes, &a, Knife::Body { body: &angle, extend: true }).unwrap();
    let mut found = sizes(&shapes, &made);
    found.sort_by(f64::total_cmp);
    same(&found, &[1440.0, 2560.0]);
    // A part of a tube goes on around its axis
    let bow = wall(&mut shapes, vec![(0, arc(0.0, 0.0, 5.0, 0.3, 1.9))], 3.0, 6.0);
    let made = split(&mut shapes, &a, Knife::Body { body: &bow, extend: true }).unwrap();
    let mut found = sizes(&shapes, &made);
    found.sort_by(f64::total_cmp);
    same(&found, &[250.0 * PI, 4000.0 - 250.0 * PI]);
}

/// The faces of a body that lie on round surfaces, as a surface body.
fn round(shapes: &Shapes, body: &Body) -> Body {
    let flat = |i: &usize| matches!(shapes.surfaces[body.mesh.surfaces[*i] as usize], geom::Surface::Plane { .. });
    let own: Vec<usize> = (0..body.mesh.triangles.len()).filter(|i| !flat(i)).collect();
    let mesh = Mesh {
        points: body.mesh.points.clone(),
        triangles: own.iter().map(|&i| body.mesh.triangles[i]).collect(),
        surfaces: own.iter().map(|&i| body.mesh.surfaces[i]).collect(),
    };
    Body { mesh, solid: false }
}

#[test]
fn a_block_by_a_piece_of_a_cone_and_of_a_ball() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-10.0, -10.0, 0.0], [20.0, 20.0, 10.0]);
    let window = block(&mut shapes, [1.0, 1.0, 3.0], [8.0, 8.0, 2.0]);
    // Radius 2 at the bottom, 7 at the top
    let end = |z: f64, radius: f64| End { centre: Vec3::new(0.0, 0.0, z), radius };
    let whole = cone(&mut shapes, end(0.0, 2.0), end(10.0, 7.0)).unwrap();
    let side = round(&shapes, &whole);
    let piece = common_sheet(&mut shapes, &side, &window).unwrap().remove(0);
    let size = PI * 10.0 / 3.0 * (4.0 + 14.0 + 49.0);
    let made = split(&mut shapes, &a, Knife::Body { body: &piece, extend: true }).unwrap();
    same(&sizes(&shapes, &made), &[size, 4000.0 - size]);
    let ball = sphere(&mut shapes, Vec3::new(0.0, 0.0, 5.0), 4.0).unwrap();
    let side = round(&shapes, &ball);
    let piece = common_sheet(&mut shapes, &side, &window).unwrap().remove(0);
    let size = 256.0 / 3.0 * PI;
    let made = split(&mut shapes, &a, Knife::Body { body: &piece, extend: true }).unwrap();
    same(&sizes(&shapes, &made), &[size, 4000.0 - size]);
}

#[test]
fn a_block_by_a_piece_of_a_ring() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-10.0, -10.0, 0.0], [20.0, 20.0, 10.0]);
    let window = block(&mut shapes, [1.0, 1.0, 5.5], [8.0, 8.0, 2.0]);
    let axis = feature::Axis { origin: Vec3::new(0.0, 0.0, 5.0), direction: Vec3::Z };
    let ring = feature::torus(&mut shapes, &axis, 6.0, 2.0).unwrap();
    let side = round(&shapes, &ring);
    let piece = common_sheet(&mut shapes, &side, &window).unwrap().remove(0);
    let size = 48.0 * PI * PI;
    let made = split(&mut shapes, &a, Knife::Body { body: &piece, extend: true }).unwrap();
    let mut found = sizes(&shapes, &made);
    found.sort_by(f64::total_cmp);
    same(&found, &[size, 4000.0 - size]);
}

#[test]
fn a_block_by_a_piece_of_a_parabola() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [-10.0, -10.0, 0.0], [20.0, 20.0, 10.0]);
    let points = vec![Vec3::new(-3.0, 0.45, 0.0), Vec3::new(0.0, -0.45, 0.0), Vec3::new(3.0, 0.45, 0.0)];
    let bow = geom::Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    let bow = Segment { curve: Curve::Spline(std::sync::Arc::new(bow)), start: 0.0, end: 1.0 };
    let knife = wall(&mut shapes, vec![(0, bow)], 3.0, 6.0);
    let made = split(&mut shapes, &a, Knife::Body { body: &knife, extend: true }).unwrap();
    // y = x²/20 goes on as it is
    let below = 10.0 * (200.0 + 1000.0 / 30.0);
    let mut found = sizes(&shapes, &made);
    found.sort_by(f64::total_cmp);
    same(&found, &[4000.0 - below, below]);
}
