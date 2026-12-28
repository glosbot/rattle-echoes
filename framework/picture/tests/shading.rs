// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How light walls are: after the exact surface, whatever the triangles on it, in the light of the whole room.

mod common;

use body::{Body, Mesh, Shapes};
use common::{dot, from_the_front, on_a_screen, pictured};
use geom::{SplineSurface, Surface};
use num::Vec3;
use picture::{Lens, Picture};
use std::sync::Arc;

/// The light for matt walls as the crate describes it, seen by an eye that looks along y: how far a lamp lies to the right,
/// along y and up, its light, and how narrow it is.
const LAMPS: [(Vec3, f64, f64); 2] =
    [(Vec3::new(-0.078, -0.996, -0.034), 1.857, 8.3), (Vec3::new(-0.248, -0.053, 0.967), 1.74, 9.4)];
/// The light from straight below and from straight above.
const ROOM: [f64; 2] = [0.05, 0.279];

/// The light that comes from a direction.
fn arriving(from: Vec3) -> f64 {
    let lamps = LAMPS.map(|(lamp, light, narrow)| light * (narrow * (from.dot(lamp / lamp.length()) - 1.0)).exp());
    ROOM[0] + (ROOM[1] - ROOM[0]) * (0.5 + from.z / 2.0) + lamps.iter().sum::<f64>()
}

/// How light a white matt wall with this normal is, from 0 to 255: the light from all directions, each times its cosine,
/// summed up in many small steps.
fn expected(normal: Vec3) -> f64 {
    let normal = normal / normal.length();
    let beside = normal.cross(if normal.x.abs() < 0.7 { Vec3::X } else { Vec3::Y });
    let beside = beside / beside.length();
    let across = normal.cross(beside);
    let (rings, steps) = (40, 80);
    let mut sum = 0.0;
    for ring in 0..rings {
        // Rings that all count the same: the square of the sine goes up evenly
        let square = (f64::from(ring) + 0.5) / f64::from(rings);
        for step in 0..steps {
            let (sine, cosine) = ((f64::from(step) + 0.5) / f64::from(steps) * std::f64::consts::TAU).sin_cos();
            sum += arriving(normal * (1.0 - square).sqrt() + (beside * cosine + across * sine) * square.sqrt());
        }
    }
    on_a_screen(sum / f64::from(rings * steps))
}

/// The largest difference to what is expected, in the dots for which a normal is given.
fn worst(picture: &Picture, normal: impl Fn(f64, f64) -> Option<Vec3>) -> f64 {
    let places = (0..picture.width * picture.height).map(|i| (i % picture.width, i / picture.width));
    let off = places.filter_map(|(column, row)| {
        let normal = normal(column as f64 + 0.5 - 50.0, 50.0 - row as f64 - 0.5)?;
        Some((f64::from(dot(picture, column, row)[0]) - expected(normal)).abs())
    });
    off.fold(0.0, f64::max)
}

/// How far a dot lies beside the mean of those to its left and to its right, at most, in these columns of the middle row.
fn roughest(picture: &Picture, columns: std::ops::Range<usize>) -> f64 {
    let red = |column| f64::from(dot(picture, column, picture.height / 2)[0]);
    columns.map(|column| ((red(column - 1) + red(column + 1)) / 2.0 - red(column)).abs()).fold(0.0, f64::max)
}

/// The formula for the light of the lamps is right to 0.005, which is 3 steps of the screen where it is darkest. From dot to
/// dot the light changes evenly, although the facets are smaller than a dot: at most a step for whole numbers and half a one
/// for how it bends.
#[test]
fn a_ball_is_round() {
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::ZERO, 40.0).unwrap();
    let camera = from_the_front(Lens::Flat { height: 100.0 });
    let picture = pictured(&shapes, &[(&ball, "#ffffff")], &camera, 100, 100);
    let off = worst(&picture, |x, z| {
        let beside = x * x + z * z;
        (beside < 30.0 * 30.0).then(|| Vec3::new(x, -(1600.0 - beside).sqrt(), z))
    });
    assert!(off < 3.0, "{off}");
    let rough = roughest(&picture, 20..80);
    assert!(rough <= 1.5, "{rough}");
}

/// A quarter of a tube as a spline surface, on which only four triangles lie. The exact normals at their corners are 45°
/// apart and point away from the axis; what goes evenly from one to the other does so too. By the triangles alone the light
/// would jump in the middle.
#[test]
fn a_spline_surface_is_round() {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let arc = [[-half, -half, 1.0], [0.0, -2.0 * half, half], [half, -half, 1.0]];
    let points = arc.iter().flat_map(|&[x, y, _]| [-30.0, 30.0].map(|z| Vec3::new(40.0 * x, 40.0 * y, z))).collect();
    let weights = arc.iter().flat_map(|&[_, _, weight]| [weight; 2]).collect();
    let surface = SplineSurface {
        degree_u: 2,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        points,
        weights,
    };
    let mut shapes = Shapes::default();
    shapes.surfaces.push(Surface::Spline(Arc::new(surface)));
    let corners = [-half, 0.0, half]
        .into_iter()
        .flat_map(|x| [-30.0, 30.0].map(|z| Vec3::new(40.0 * x, -40.0 * (1.0 - x * x).sqrt(), z)));
    let mesh = Mesh {
        points: corners.collect(),
        triangles: vec![[0, 2, 1], [1, 2, 3], [2, 4, 3], [3, 4, 5]],
        surfaces: vec![0; 4],
    };
    let camera = from_the_front(Lens::Flat { height: 100.0 });
    let picture = pictured(&shapes, &[(&Body { mesh, solid: false }, "#ffffff")], &camera, 100, 100);
    let off = worst(&picture, |x, z| {
        // On the triangles, from the middle at a depth of 40 to the ends
        let depth = 40.0 - x.abs() * (1.0 - half) / half;
        (x.abs() < 27.0 && z.abs() < 29.0).then_some(Vec3::new(x, -depth, 0.0))
    });
    assert!(off < 3.0, "{off}");
    let rough = roughest(&picture, 24..76);
    assert!(rough <= 1.5, "{rough}");
}
