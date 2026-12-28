// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges that turn more tightly than the facets are fine: a thin rod that comes out of a round bar at a small angle. Around
//! the highest line of the rod, the shortest ways from the mesh to the edge are longer than the turn is wide.

use crate::models::*;
use crate::shapes::*;
use body::{Body, Shapes, join};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const BAR: f64 = 1.5;
const ROD: f64 = 0.1;

/// The bar stands along z. The rod runs along x, with its highest line this far under the side of the bar at x = 0.
fn grazed(under: f64) -> Model {
    let bar = round_bar(BAR, -1.0, 1.0);
    let lying = turn(Vec3::Z, 0.01).then(&turn(Vec3::Y, FRAC_PI_2)).then(&shift(0.0, BAR - under - ROD, 0.0));
    let rod = round_bar(ROD, -2.0, 2.0).at(&lying);
    let mut shapes = Shapes::default();
    let bodies = [bar, rod].map(|Model { shapes: own, body: Body { mut mesh, solid } }| {
        let numbers: Vec<u32> = own.surfaces.into_iter().map(|surface| shapes.number(surface)).collect();
        mesh.surfaces.iter_mut().for_each(|surface| *surface = numbers[*surface as usize]);
        Body { mesh, solid }
    });
    let body = join(&shapes, &[&bodies[0], &bodies[1]]).unwrap();
    Model { shapes, body }
}

#[test]
fn a_rod_that_comes_out_of_a_bar_at_a_small_angle() {
    // The edge turns with a radius of 0.016 mm for the first rod and of 0.006 mm for the last one.
    for under in [0.02, 0.01, 0.006, 0.004, 0.003, 0.0025] {
        // Where the line of the rod at this angle from its highest one comes out of the bar
        let comes_out = |angle: f64| {
            let y = BAR - under - ROD + ROD * angle.cos();
            v((BAR * BAR - y * y).sqrt(), y, ROD * angle.sin())
        };
        let model = grazed(under);
        let t = body::topology(&model.shapes, &model.body).unwrap();
        assert_eq!(counts(&t), [7, 6, 0], "{under} mm under the side");
        let step = TAU / 2e5;
        let place = |i: i32| comes_out(step * f64::from(i));
        let length: f64 = (0..200_000).map(|i| (place(i + 1) - place(i)).length()).sum();
        let seams = between(&t, 0, 3);
        assert_eq!(seams.len(), 2);
        for seam in seams {
            assert!((seam.length - length).abs() < 1e-6, "{under}: {} instead of {length}", seam.length);
            let part = (seam.curve.end - seam.curve.start) / 5000.0;
            for i in 0..=5000 {
                let p = seam.curve.curve.point(seam.curve.start + part * f64::from(i));
                for surface in [0, 3] {
                    let off = model.shapes.surfaces[surface].nearest(p).distance.abs();
                    assert!(off < 1e-6, "{under}: {p:?} lies {off} beside surface {surface}");
                }
            }
        }
        let m = model.measure();
        let inside = around(|angle| comes_out(angle).x * (ROD * angle.sin()).powi(2));
        let volume = PI * (BAR * BAR * 2.0 + ROD * ROD * 4.0) - 2.0 * inside;
        assert!((m.volume / volume - 1.0).abs() < 2e-6, "{under}: {} instead of {volume}", m.volume);
        // The mesh has few points in the turns. What lies there between its border and the edge is missing, or too much.
        let hole = around(|angle| BAR * (ROD * angle.sin()).powi(2) / comes_out(angle).x);
        let (side, wanted) = (t.faces[face_on(&t, 0) as usize].area, TAU * BAR * 2.0 - 2.0 * hole);
        assert!((side - wanted).abs() < 1e-3, "{under}: {side} instead of {wanted}");
    }
}
