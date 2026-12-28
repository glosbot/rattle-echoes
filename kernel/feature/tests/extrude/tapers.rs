// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions whose sides lean. An outline that grows outwards by g has the area A + P g + k g²: P is the length of
//! its border, and k is the sum over its corners: tan(half the turn) for a corner, half the angle for an arc.

use crate::outlines::*;
use crate::sound::sound;
use body::{Body, Shapes};
use feature::{Extrude, extrude};
use geom::{Frame, Surface};
use num::{Fault, Result};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

pub fn lean(place: Frame, borders: &[Border], ends: [f64; 2], taper: [f64; 2]) -> (Shapes, Result<Body>) {
    let mut shapes = Shapes::default();
    let [start, end] = ends;
    let body = extrude(&mut shapes, &Extrude { place, borders, start, end, taper, solid: true });
    (shapes, body)
}

/// The volume over a height h when the outline grows by tan(angle) per millimetre.
fn volume_of([area, length, corners]: [f64; 3], h: f64, angle: f64) -> f64 {
    let t = angle.tan();
    area * h + length * t * h * h / 2.0 + corners * t * t * h * h * h / 3.0
}

fn radius_at(body: &Body, height: f64) -> f64 {
    let points = body.mesh.points.iter().filter(|p| (p.z - height).abs() < 1e-9);
    points.map(|p| p.x.hypot(p.y)).fold(0.0, f64::max)
}

/// The hole for the head of a screw.
#[test]
fn a_countersink() {
    let mut random = Random(81);
    for place in [Frame::WORLD, random.frame()] {
        for ends in [[0.0, 2.0], [0.0, -2.0], [2.0, 0.0], [-2.0, 0.0]] {
            let (shapes, body) = lean(place, &[circle(v(5.0, 1.0), 3.0)], ends, [-FRAC_PI_4; 2]);
            let body = body.unwrap();
            // A frustum from 3 to 1 mm. On cones `body::measure` is right to a millionth.
            let expected = PI * 2.0 / 3.0 * (9.0 + 3.0 + 1.0);
            near(sound(&shapes, &body).volume, expected, 1e-6 * expected);
            assert_eq!(shapes.surfaces.iter().filter(|s| matches!(s, Surface::Cone { .. })).count(), 1);
            assert_eq!(shapes.surfaces.len(), 3);
        }
    }
}

/// The body has the size of the outline in the plane of the outline, or at `start` when that plane lies outside.
#[test]
fn where_it_has_its_own_size() {
    let angle = 0.1f64;
    let at = |by: f64| 6.0 + by * angle.tan();
    let cases = [
        ([5.0, 10.0], at(0.0), at(5.0)),
        ([10.0, 5.0], at(5.0), at(0.0)),
        ([-3.0, 4.0], at(3.0), at(4.0)),
        ([4.0, -3.0], at(3.0), at(4.0)),
        ([-8.0, -2.0], at(0.0), at(6.0)),
    ];
    for (ends, low, high) in cases {
        let (shapes, body) = lean(Frame::WORLD, &[circle(v(0.0, 0.0), 6.0)], ends, [angle; 2]);
        let body = body.unwrap();
        sound(&shapes, &body);
        near(radius_at(&body, ends[0].min(ends[1])), low, 1e-12);
        near(radius_at(&body, ends[0].max(ends[1])), high, 1e-12);
    }
}

#[test]
fn both_sides_lean_on_their_own() {
    let square = rectangle(v(-5.0, -5.0), v(5.0, 5.0));
    let size = [100.0, 40.0, 4.0];
    for (taper, faces) in [([0.2, -0.3], 10), ([0.0, 0.25], 10), ([-0.1, -0.1], 10), ([0.0, 0.0], 6)] {
        let (shapes, body) = lean(Frame::WORLD, std::slice::from_ref(&square), [-3.0, 4.0], taper);
        let body = body.unwrap();
        let expected = volume_of(size, 3.0, taper[0]) + volume_of(size, 4.0, taper[1]);
        near(sound(&shapes, &body).volume, expected, 1e-10 * expected);
        assert_eq!(shapes.surfaces.len(), faces);
        // Walked from the other end it is the same body.
        let (_, turned) = lean(Frame::WORLD, std::slice::from_ref(&square), [4.0, -3.0], [taper[1], taper[0]]);
        assert_eq!(turned.unwrap(), body);
    }
}

#[test]
fn outlines_with_corners_arcs_and_holes() {
    let mut random = Random(82);
    // Five corners to the left and one to the right.
    let angular = polygon(&[v(0.0, 0.0), v(20.0, 0.0), v(20.0, 8.0), v(9.0, 8.0), v(9.0, 15.0), v(0.0, 15.0)]);
    let holes = [
        reversed(&circle(v(8.0, 1.0), 2.5)),
        reversed(&rectangle(v(-8.0, -4.0), v(-3.0, 4.0))),
        reversed(&rounded(v(-1.0, -5.0), v(1.5, 5.0), 1.0)),
    ];
    // Outwards from the area is inwards for a hole.
    let shrink = |[area, length, corners]: [f64; 3]| [-area, length, -corners];
    let sizes = [
        [384.0 - (4.0 - PI) * 9.0, 2.0 * 40.0 - 24.0 + TAU * 3.0, PI],
        shrink([PI * 6.25, TAU * 2.5, PI]),
        shrink([40.0, 26.0, 4.0]),
        shrink([25.0 - (4.0 - PI), 25.0 - 8.0 + TAU, PI]),
    ];
    let sum = |k: usize| sizes.iter().map(|size| size[k]).sum::<f64>();
    let plate = [vec![rounded(v(-12.0, -8.0), v(12.0, 8.0), 3.0)], holes.to_vec()].concat();
    let cases = [(vec![angular], [20.0 * 8.0 + 63.0, 70.0, 4.0]), (plate, [sum(0), sum(1), sum(2)])];
    for (borders, size) in cases {
        for angle in [0.15, -0.12, 1e-4, -1e-7] {
            for place in [Frame::WORLD, random.frame()] {
                let (shapes, body) = lean(place, &borders, [0.0, 3.0], [0.0, angle]);
                let expected = volume_of(size, 3.0, angle);
                near(sound(&shapes, &body.unwrap()).volume, expected, 1e-7 * expected);
            }
        }
    }
}

/// Where a leaning wall goes on into a cone without a corner, the edge between them is stored.
#[test]
fn smooth_edges_are_stored() {
    let soft = rounded(v(-12.0, -8.0), v(12.0, 8.0), 3.0);
    let (shapes, body) = lean(Frame::WORLD, &[soft], [-2.0, 5.0], [0.3, 0.2]);
    sound(&shapes, &body.unwrap());
    assert_eq!(shapes.borders.len(), 16);
}

#[test]
fn what_is_wrong() {
    let plate = rectangle(v(0.0, 0.0), v(9.0, 4.0));
    let cases = [
        // A tip and a ridge before the end
        (vec![circle(v(0.0, 0.0), 2.0)], -FRAC_PI_4, Fault::Refused),
        (vec![plate.clone()], -FRAC_PI_4, Fault::Refused),
        (vec![plate.clone()], FRAC_PI_2, Fault::Refused),
        (vec![plate], f64::NAN, Fault::Refused),
    ];
    for (borders, angle, fault) in cases {
        let (_, body) = lean(Frame::WORLD, &borders, [0.0, 3.0], [angle; 2]);
        assert_eq!(body.unwrap_err().fault, fault, "{angle}");
    }
}
