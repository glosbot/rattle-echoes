// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Straight roofs, beside formulas and beside the offsets of their outlines.

use body::{Shapes, measure};
use feature::sew;
use num::{Fault, Vec3};
use sketch::{Area, Corners, Curve, CurveKind, Drawing, Roof, areas, offset_areas, roof};
use std::f64::consts::{FRAC_PI_4, PI, TAU};

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn add(drawing: &mut Drawing, kind: CurveKind) {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
}

/// The area inside the first outline and outside of the others.
fn area(outlines: &[&[Vec3]]) -> Area {
    let mut drawing = Drawing::default();
    for places in outlines {
        let points: Vec<u32> = places.iter().map(|&place| drawing.point(place)).collect();
        for i in 0..points.len() {
            add(&mut drawing, CurveKind::Line { start: points[i], end: points[(i + 1) % points.len()] });
        }
    }
    areas(&drawing).unwrap().into_iter().find(|area| area.borders.len() == outlines.len()).unwrap()
}

fn size(corners: &[Vec3]) -> f64 {
    (0..corners.len()).map(|i| corners[i].cross(corners[(i + 1) % corners.len()]).z).sum::<f64>() / 2.0
}

/// How much of a face lies higher than this, seen from above.
fn above(corners: &[(Vec3, f64)], height: f64) -> f64 {
    let mut kept = Vec::new();
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        if a.1 >= height {
            kept.push(a.0);
        }
        if (a.1 >= height) != (b.1 >= height) {
            kept.push(a.0 + (b.0 - a.0) * ((height - a.1) / (b.1 - a.1)));
        }
    }
    size(&kept)
}

/// Every corner of a face lies as far from its side as it says, the faces fill the outline, the solid is closed, and at
/// every height the roof is as wide as the front of its outline.
fn check(area: &Area) -> (Roof, f64) {
    let roof = roof(area).unwrap();
    let faces: Vec<Vec<(Vec3, f64)>> = roof
        .faces
        .iter()
        .map(|face| face.corners.iter().map(|&n| roof.nodes[n as usize]).map(|n| (n.place, n.distance)).collect())
        .collect();
    for face in &faces {
        let way = (face[1].0 - face[0].0).unit().unwrap();
        for (place, distance) in face {
            let off = way.cross(*place - face[0].0).z;
            assert!((off - distance).abs() < 1e-6, "a corner is {off} mm from its side instead of {distance}");
        }
    }
    // The offset goes on from its own result at every height where the roof has a corner. In one step it would be smaller:
    // a corner that points inwards then sticks out also after both of its sides have vanished.
    let mut heights: Vec<f64> = roof.nodes.iter().map(|node| node.distance).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup_by(|a, b| *a - *b < 1e-3);
    let (mut inside, mut at) = (vec![area.clone()], 0.0);
    for pair in heights.windows(2) {
        for height in [(pair[0] + pair[1]) / 2.0, pair[1]] {
            inside = offset_areas(&inside, at - height, Corners::Sharp).unwrap();
            at = height;
            let wide: f64 = faces.iter().map(|face| above(face, height)).sum();
            let left: f64 = inside.iter().map(|area| area.size).sum();
            assert!((wide - left).abs() < 1e-5 * area.size, "{wide} mm2 instead of {left} at {height} mm");
        }
    }
    let mut shapes = Shapes::default();
    let body = sew(&mut shapes, &roof.solid(FRAC_PI_4).unwrap()).unwrap();
    assert!(body.solid);
    let volume = measure(&shapes, &body).unwrap().volume;
    (roof, volume)
}

#[test]
fn hips_and_a_ridge() {
    let (roof, volume) = check(&area(&[&[p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 30.0)]]));
    assert_eq!((roof.nodes.len(), roof.edges.len(), roof.faces.len()), (6, 5, 4));
    // Width squared, times three lengths less the width, by 12.
    assert!((volume - 900.0 * (120.0 - 30.0) / 12.0).abs() < 1e-8, "{volume}");
}

#[test]
fn a_pyramid() {
    let (roof, volume) = check(&area(&[&[p(0.0, 0.0), p(30.0, 0.0), p(30.0, 30.0), p(0.0, 30.0)]]));
    assert_eq!((roof.nodes.len(), roof.edges.len()), (5, 4));
    assert!((volume - 4500.0).abs() < 1e-8, "{volume}");
}

#[test]
fn a_valley() {
    let corners = [p(0.0, 0.0), p(60.0, 0.0), p(60.0, 20.0), p(20.0, 20.0), p(20.0, 60.0), p(0.0, 60.0)];
    let (roof, volume) = check(&area(&[&corners]));
    assert_eq!((roof.nodes.len(), roof.edges.len()), (9, 8));
    // Two roofs of 60 x 20, less the hipped end that they share: one of 20 x 20.
    let hipped = |length: f64| 400.0 * (3.0 * length - 20.0) / 12.0;
    let sum = 2.0 * hipped(60.0) - hipped(20.0);
    assert!((volume - sum).abs() < 1e-8, "{volume} instead of {sum}");
}

#[test]
fn outlines_that_fall_apart() {
    // Two rooms with a passage, a passage off the middle, a U, a cross, a comb, a T.
    let all: [&[[f64; 2]]; 6] = [
        &[
            [0., 0.],
            [20., 0.],
            [20., 8.],
            [40., 8.],
            [40., 0.],
            [60., 0.],
            [60., 20.],
            [40., 20.],
            [40., 12.],
            [20., 12.],
            [20., 20.],
            [0., 20.],
        ],
        &[
            [0., 0.],
            [20., 0.],
            [20., 3.],
            [40., 3.],
            [40., 0.],
            [60., 0.],
            [60., 24.],
            [40., 24.],
            [40., 8.],
            [20., 8.],
            [20., 20.],
            [0., 20.],
        ],
        &[[0., 0.], [40., 0.], [40., 40.], [28., 40.], [28., 10.], [12., 10.], [12., 40.], [0., 40.]],
        &[
            [10., 0.],
            [20., 0.],
            [20., 10.],
            [30., 10.],
            [30., 20.],
            [20., 20.],
            [20., 30.],
            [10., 30.],
            [10., 20.],
            [0., 20.],
            [0., 10.],
            [10., 10.],
        ],
        &[
            [0., 0.],
            [50., 0.],
            [50., 30.],
            [40., 30.],
            [40., 10.],
            [30., 10.],
            [30., 30.],
            [20., 30.],
            [20., 10.],
            [10., 10.],
            [10., 30.],
            [0., 30.],
        ],
        &[[0., 0.], [60., 0.], [60., 20.], [40., 20.], [40., 50.], [20., 50.], [20., 20.], [0., 20.]],
    ];
    for outline in all {
        let places: Vec<Vec3> = outline.iter().map(|&[x, y]| p(x, y)).collect();
        check(&area(&[&places]));
    }
}

#[test]
fn a_yard_in_the_middle() {
    let square = |low: f64, high: f64| [p(low, low), p(high, low), p(high, high), p(low, high)];
    let (roof, volume) = check(&area(&[&square(0.0, 40.0), &square(10.0, 30.0)]));
    assert_eq!(roof.faces.len(), 8);
    // The ridge runs 5 mm inside: a triangle of 25 mm2 around a square of 30 x 30.
    assert!((volume - 25.0 * 120.0).abs() < 1e-8, "{volume}");
    check(&area(&[&square(0.0, 60.0), &[p(12.0, 14.0), p(33.0, 9.0), p(25.0, 41.0)]]));
}

#[test]
fn polygons_with_many_corners() {
    for count in [5, 6, 12, 31] {
        let at =
            |i: usize| p(20.0 * (TAU * i as f64 / count as f64).cos(), 20.0 * (TAU * i as f64 / count as f64).sin());
        let places: Vec<Vec3> = (0..count).map(at).collect();
        let (roof, volume) = check(&area(&[&places]));
        assert_eq!(roof.nodes.len(), count + 1);
        let inner = 20.0 * (PI / count as f64).cos();
        let formula = size(&places) * inner / 3.0;
        assert!((volume - formula).abs() < 1e-7, "{volume} instead of {formula}");
    }
}

#[test]
fn stars_of_every_kind() {
    let mut seed = 11u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    for round in 0..200 {
        let count = 3 + round % 30;
        let at = |i: usize, radius: f64| {
            let (sin, cos) = (TAU * i as f64 / count as f64).sin_cos();
            p(radius * cos, radius * sin)
        };
        let places: Vec<Vec3> = (0..count).map(|i| at(i, 10.0 + 30.0 * random())).collect();
        check(&area(&[&places]));
    }
}

#[test]
fn what_has_no_straight_roof() {
    let mut drawing = Drawing::default();
    let centre = drawing.point(p(0.0, 0.0));
    add(&mut drawing, CurveKind::Circle { centre, radius: 5.0 });
    assert_eq!(roof(&areas(&drawing).unwrap()[0]).unwrap_err().fault, Fault::Missing);
    let touching =
        area(&[&[p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 30.0)], &[p(20.0, 0.0), p(26.0, 9.0), p(14.0, 9.0)]]);
    assert_eq!(roof(&touching).unwrap_err().fault, Fault::Refused);
    let (roof, _) = check(&area(&[&[p(0.0, 0.0), p(4.0, 0.0), p(0.0, 3.0)]]));
    assert_eq!(roof.solid(0.0).unwrap_err().fault, Fault::Refused);
    assert_eq!(roof.solid(PI / 2.0).unwrap_err().fault, Fault::Refused);
}

/// Plates of squares of a grid, each side of a square a line of its own: sides lie on one line, and much happens at one
/// moment. Those that touch themselves in a corner have no such line, and there are holes.
#[test]
fn plates_of_squares() {
    let mut seed = 5u64;
    let mut random = |below: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % below
    };
    let (mut sound, mut holes) = (0, 0);
    for _ in 0..400 {
        let mut full = [[false; 8]; 8];
        full[3][3] = true;
        for _ in 0..90 {
            let (i, j) = (1 + random(6) as usize, 1 + random(6) as usize);
            let beside =
                [full[i - 1][j], full[i + 1][j], full[i][j - 1], full[i][j + 1]].iter().filter(|is| **is).count();
            full[i][j] |= beside == 1 || (beside > 1 && random(6) == 0);
        }
        let mut drawing = Drawing::default();
        let corner: Vec<u32> =
            (0..64).map(|n| drawing.point(p(10.0 * (n / 8) as f64, 10.0 * (n % 8) as f64))).collect();
        let mut line = |a: usize, b: usize| {
            add(&mut drawing, CurveKind::Line { start: corner[a], end: corner[b] });
        };
        for i in 1..8 {
            for j in 1..8 {
                if full[i][j] != full[i - 1][j] {
                    line(8 * i + j, 8 * i + j + 1);
                }
                if full[i][j] != full[i][j - 1] {
                    line(8 * i + j, 8 * i + 8 + j);
                }
            }
        }
        let size = 100.0 * full.iter().flatten().filter(|is| **is).count() as f64;
        let touches = (1..8).any(|i| {
            (1..8).any(|j| {
                let [a, b, c, d] = [full[i - 1][j - 1], full[i][j], full[i - 1][j], full[i][j - 1]];
                a == b && c == d && a != c
            })
        });
        let found = areas(&drawing).unwrap().into_iter().find(|area| (area.size - size).abs() < 1e-6);
        if touches {
            continue;
        }
        let area = found.unwrap();
        check(&area);
        sound += 1;
        holes += usize::from(area.borders.len() > 1);
    }
    assert!(sound > 40 && holes > 2, "{sound} plates, {holes} with holes");
}
