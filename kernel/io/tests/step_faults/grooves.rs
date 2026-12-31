// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A narrow groove with a round end that runs out to the outline of a plate whose upper edges are rounded in one step:
//! between the two rounding cylinders lies a small spline patch, which touches one of them at its end.

use crate::make::{arc, line, outline, polygon, pushed, rounded, v};
use crate::seen;
use body::{Body, Shapes, cut};
use std::f64::consts::PI;

/// Half of the width of the groove.
const HALF: f64 = 0.2;

/// The wall of the plate is at y = 0, and the centre of the round end lies `inset` inside of it. The groove leans by an
/// angle from the direction straight into the plate.
pub fn grooved(shapes: &mut Shapes, lean: f64, inset: f64, floor: f64) -> Body {
    let plate = pushed(shapes, &[polygon(&[[-10.0, -10.0], [30.0, -10.0], [30.0, 0.0], [-10.0, 0.0]])], 0.0, 4.0);
    let way = v(lean.sin(), -lean.cos(), 0.0);
    let left = v(-lean.cos(), -lean.sin(), 0.0) * HALF;
    let centre = v(0.0, -inset, 0.0);
    let far = centre + way * (12.0 / lean.cos());
    let groove = outline(vec![
        arc(centre.x, centre.y, HALF, lean, lean + PI),
        line(centre + left, far + left),
        line(far + left, far - left),
        line(far - left, centre - left),
    ]);
    let groove = pushed(shapes, &[groove], floor, 6.0);
    cut(shapes, &plate, &[&groove]).unwrap()
}

pub fn plate(shapes: &mut Shapes, lean: f64, inset: f64) -> num::Result<Body> {
    let plate = grooved(shapes, lean, inset, 2.0);
    let is_left = |p: num::Vec3| (p.z - 4.0).abs() < 1e-9 && p.x < lean.tan() * -p.y && p.y > -9.9 && p.x > -9.0;
    let is_wall = |p: num::Vec3| (p.z - 4.0).abs() < 1e-9 && p.x < 0.0 && p.y.abs() < 1e-9;
    rounded(shapes, &plate, 0.3, |p| is_left(p) || is_wall(p))
}

/// The groove for which `left` mm of its round end are left.
pub fn short_end(shapes: &mut Shapes, lean: f64, left: f64) -> num::Result<Body> {
    plate(shapes, lean, HALF * (left / HALF - lean).sin())
}

/// The plate whose groove leaves `left` mm of its round end, with all chosen upper edges rounded: 0 all, 1 those on the left
/// of the groove, 2 the short ones of these.
fn all_around(shapes: &mut Shapes, floor: f64, radius: f64, lean: f64, left: f64, which: usize) -> num::Result<Body> {
    let plate = grooved(shapes, lean, HALF * (left / HALF - lean).sin(), floor);
    let is_left = |p: num::Vec3| p.x < lean.tan() * -p.y;
    rounded(shapes, &plate, radius, |p| (p.z - 4.0).abs() < 1e-9 && [true, is_left(p), p.y > -1.0 && is_left(p)][which])
}

/// How far an edge may lie beside its faces, in millimetres.
const EDGE: f64 = 1e-3;

#[test]
fn edges_lie_on_both_roundings_and_on_the_patch_between() {
    for (lean, left) in [(-0.07, 0.01), (-0.07, 0.014), (-0.07, 0.018), (0.2, 0.014), (-0.4, 0.012)] {
        let mut shapes = Shapes::default();
        let plate = short_end(&mut shapes, lean, left).unwrap();
        let (gap, p) = seen::written(&shapes, &plate).unwrap().gap();
        assert!(gap < 1e-4, "{lean} {left}: {gap} at {p:?}");
    }
    // Each of these had a corner up to 0.012 mm beside a face
    for (radius, lean, left) in [(0.3, -0.57, 0.005), (0.1, 0.43, 0.01)] {
        let mut shapes = Shapes::default();
        let plate = all_around(&mut shapes, 0.0, radius, lean, left, 0).unwrap();
        let (gap, p) = seen::written(&shapes, &plate).unwrap().gap();
        assert!(gap < EDGE, "{radius} {lean} {left}: {gap} at {p:?}");
    }
}

/// The wall of the groove crosses the rounding almost along it. One edge was stored as an arc of an ellipse that lies
/// 0.0029 mm beside the second of its faces; the writer lays such an edge again.
#[test]
fn a_steep_groove() {
    let mut shapes = Shapes::default();
    let plate = all_around(&mut shapes, 0.0, 0.25, 0.83, 0.1, 0).unwrap();
    let (gap, p) = seen::written(&shapes, &plate).unwrap().gap();
    assert!(gap < EDGE, "{gap} at {p:?}");
}

/// Prints every plate with an edge farther than `EDGE` beside its face.
#[test]
#[ignore = "about 6,000 plates, 12 minutes"]
fn many_grooves() {
    let (mut most, mut count, mut above, mut refused, mut errors) = (0.0f64, 0, 0, 0, 0);
    for floor in [0.0, 2.0, 3.8] {
        for radius in [0.1, 0.2, 0.25, 0.3, 0.35, 0.5] {
            for lean in (-12..=12).map(|i| f64::from(i) * 0.1 + 0.03) {
                for left in [0.002, 0.005, 0.01, 0.015, 0.018, 0.03, 0.06, 0.1, 0.2] {
                    for which in 0..3 {
                        let mut shapes = Shapes::default();
                        let Ok(body) = all_around(&mut shapes, floor, radius, lean, left, which) else {
                            refused += 1;
                            continue;
                        };
                        count += 1;
                        let file = match seen::written(&shapes, &body) {
                            Ok(file) => file,
                            Err(why) => {
                                println!("{floor} {radius} {lean} {left} {which}: {why}");
                                errors += 1;
                                continue;
                            }
                        };
                        let (gap, p) = file.gap();
                        most = most.max(gap);
                        if gap > EDGE {
                            above += 1;
                            println!("{floor} {radius} {lean} {left} {which}: {gap:.4} mm at {p:?}");
                        }
                    }
                }
            }
        }
    }
    println!("{count} plates, {refused} not rounded, {above} with an edge above {EDGE} mm, at most {most:.4} mm");
    assert!(most < 0.01 && errors == 0, "{errors} not written");
}
