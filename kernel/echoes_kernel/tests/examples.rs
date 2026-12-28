// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The programs in `examples/`, against what they give by hand. They write no files here.

#[path = "../examples/bracket.rs"]
#[allow(dead_code)]
mod bracket;
#[path = "../examples/constraints.rs"]
#[allow(dead_code)]
mod constraints;
#[path = "../examples/cup.rs"]
#[allow(dead_code)]
mod cup;
#[path = "../examples/edges.rs"]
#[allow(dead_code)]
mod edges;
#[path = "../examples/flange.rs"]
#[allow(dead_code)]
mod flange;
#[path = "../examples/holes.rs"]
#[allow(dead_code)]
mod holes;
#[path = "../examples/letters.rs"]
#[allow(dead_code)]
mod letters;
#[path = "../examples/moon.rs"]
#[allow(dead_code)]
mod moon;
#[path = "../examples/plate.rs"]
#[allow(dead_code)]
mod plate;
#[path = "../examples/rail.rs"]
#[allow(dead_code)]
mod rail;
#[path = "../examples/sections.rs"]
#[allow(dead_code)]
mod sections;
#[path = "../examples/word.rs"]
#[allow(dead_code)]
mod word;

use constraints::{SIDE, triangle};
use echoes_kernel::{
    Body, Result, Shapes, area,
    file::{self, font::Face},
    measure,
    sketch::{self, CurveKind},
    surface::Surface,
    topology,
};
use std::f64::consts::PI;

/// The number of faces and the volume.
fn made(make: fn(&mut Shapes) -> Result<Body>) -> (usize, f64) {
    let mut shapes = Shapes::default();
    let body = make(&mut shapes).expect("the example runs");
    assert_eq!(body.mesh.check(), Ok(()));
    (topology(&shapes, &body).expect("faces").faces.len(), measure(&shapes, &body).expect("a size").volume)
}

fn near(given: f64, by_hand: f64) {
    assert!((given - by_hand).abs() < 1e-6 * by_hand, "{given}, by hand {by_hand}");
}

#[test]
fn a_plate_with_a_row_of_holes() {
    let (faces, volume) = made(holes::plate);
    assert_eq!(faces, 6 + 4);
    near(volume, 80.0 * 20.0 * 5.0 - 4.0 * PI * 2.0 * 2.0 * 5.0);
}

#[test]
fn a_cup_is_one_cone_without_another() {
    let (faces, volume) = made(cup::cup);
    // Two floors, two walls and the rim
    assert_eq!(faces, 5);
    let cone = |height: f64, low: f64, high: f64| PI / 3.0 * height * (low * low + low * high + high * high);
    near(volume, cone(90.0, 30.0, 40.0) - cone(86.0, 27.0, 37.0));
}

#[test]
fn a_bar_keeps_its_size_at_every_height() {
    let (faces, volume) = made(rail::bar);
    assert_eq!(faces, 3);
    // One rail takes the whole outline with it, so every level is a circle of the same size
    near(volume, PI * rail::RADIUS * rail::RADIUS * rail::HEIGHT);
}

#[test]
fn a_block_loses_its_corners_and_a_bevel() {
    let (faces, volume) = made(edges::block);
    // Top and bottom, four sides, four round edges, and eight pieces of the bevel
    assert_eq!(faces, 2 + 4 + 4 + 8);
    let (size, r, d) = (edges::SIZE, edges::ROUND, edges::BEVEL);
    let floor = size.x * size.y - (4.0 - PI) * r * r;
    let around = 2.0 * (size.x + size.y) - 8.0 * r + 2.0 * PI * r;
    // Moved inwards by t the outline loses `around` t - π t², which is added up from 0 to d
    near(volume, floor * size.z - (around * d * d / 2.0 - PI * d * d * d / 3.0));
}

#[test]
fn a_bored_block_is_cut_and_throws_its_shadow() {
    let [cut, dark, thrown] = sections::numbers().expect("the example runs");
    near(cut, 2400.0 - 25.0 * PI);
    near(dark, 2400.0 - 25.0 * PI);
    // Two thirds of the circle lie beside the bore, above and below; where it goes over the edge, a line runs down
    near(thrown, 2.0 * 10.0 * PI * 2.0 / 3.0 + 2.0 * 20.0);
}

/// The area to the left of a closed walk after each of its sides has moved to the left by t, corners kept.
fn moved_in(walk: &[(f64, f64)], t: f64) -> f64 {
    let at = |i: usize| walk[i % walk.len()];
    // Each side as the line n · p = c, n being its unit normal to the left
    let side = |i: usize| {
        let ((x, y), (a, b)) = (at(i), at(i + 1));
        let long = (a - x).hypot(b - y);
        let (n, m) = ((y - b) / long, (a - x) / long);
        (n, m, n * x + m * y + t)
    };
    let corner = |i: usize| {
        let ((n, m, c), (p, q, d)) = (side(i), side(i + 1));
        let turn = n * q - m * p;
        ((c * q - m * d) / turn, (n * d - c * p) / turn)
    };
    let corners: Vec<(f64, f64)> = (0..walk.len()).map(corner).collect();
    let cross = |i: usize| {
        let ((x, y), (a, b)) = (corners[i], corners[(i + 1) % corners.len()]);
        (x * b - a * y) / 2.0
    };
    (0..corners.len()).map(cross).sum()
}

#[test]
fn letters_are_their_areas_pushed_and_bevelled() {
    let one = |number: usize| {
        let mut shapes = Shapes::default();
        let body = &letters::letters(&mut shapes).expect("the example runs")[number];
        assert_eq!(body.mesh.check(), Ok(()));
        (topology(&shapes, body).expect("faces").faces.len(), measure(&shapes, body).expect("a size").volume)
    };
    // The bevel is a stack of outlines that get smaller. Their area is a parabola, so three of them give the sum
    let (high, bevel) = (letters::DEPTH, letters::BEVEL);

    // The C: a ring without a sector. Its ends move in too, which takes a thin strip from each. That is no parabola
    let ring = |t: f64| {
        let (wide, narrow, open) = (50.0 - t, 27.0 + t, letters::OPEN.to_radians());
        let strip = |r: f64| (r * r * (t / r).asin() + t * (r * r - t * t).sqrt()) / 2.0;
        (PI - open) * (wide * wide - narrow * narrow) - 2.0 * (strip(wide) - strip(narrow))
    };
    let (faces, size) = one(0);
    assert_eq!(faces, 2 + 2 * 4);
    let step = bevel / 100.0;
    let slices = (0..100).map(|i| {
        step / 6.0
            * (ring(step * f64::from(i)) + 4.0 * ring(step * (f64::from(i) + 0.5)) + ring(step * f64::from(i + 1)))
    });
    near(size, ring(0.0) * (high - bevel) + slices.sum::<f64>());

    let volume = |area: &dyn Fn(f64) -> f64| {
        area(0.0) * (high - bevel) + bevel / 6.0 * (area(0.0) + 4.0 * area(bevel / 2.0) + area(bevel))
    };

    let feet = [(-48.0, -50.0), (-20.0, -50.0), (-14.73, -33.0), (14.73, -33.0), (20.0, -50.0), (48.0, -50.0)];
    let outside: Vec<(f64, f64)> = feet.into_iter().chain([(17.0, 50.0), (-17.0, 50.0)]).collect();
    let hole = [(-8.53, -13.0), (-2.0, 24.0), (2.0, 24.0), (8.53, -13.0)];
    let (faces, size) = one(1);
    assert_eq!(faces, 2 + 2 * (8 + 4));
    near(size, volume(&|t| moved_in(&outside, t) + moved_in(&hole, t)));

    // A rectangle with half a circle at its end
    let shape = |wide: f64, radius: f64| wide * 2.0 * radius + PI * radius * radius / 2.0;
    let (faces, size) = one(2);
    assert_eq!(faces, 2 + 2 * (4 + 4));
    near(size, volume(&|t| shape(38.0 - t, 50.0 - t) - shape(11.0 + t, 27.0 + t)));
}

#[test]
fn a_flange_is_what_turning_and_drilling_leave() {
    let (faces, volume) = made(flange::flange);
    // The floor, the disc with its wall and bevel, the round corner, the neck with its bevel and end, the bore, six holes
    assert_eq!(faces, 1 + 3 + 1 + 3 + 1 + 6);
    let bar = |radius: f64, height: f64| PI * radius * radius * height;
    let (disc, neck, holes) = (flange::DISC, flange::NECK, flange::HOLES);
    let turned = bar(disc.0, disc.1) + bar(neck.0, neck.1 - disc.1) - bar(flange::BORE, neck.1);
    let drilled = f64::from(holes.0) * bar(holes.2, disc.1);
    // What a flat piece makes when it is turned around the axis: its area, times the way of its centre (Pappus).
    // The corner is a square without a quarter of a circle, whose centre lies 4 r / 3 π from the middle of the circle.
    let (r, b) = (flange::ROUND, flange::BEVEL);
    let quarter = PI * r * r / 4.0;
    let corner = 2.0 * PI * (r * r * (neck.0 + r / 2.0) - quarter * (neck.0 + r - 4.0 * r / (3.0 * PI)));
    let bevel = |radius: f64| 2.0 * PI * (b * b / 2.0) * (radius - b / 3.0);
    near(volume, turned - drilled + corner - bevel(disc.0) - bevel(neck.0));
}

#[test]
fn a_bracket_has_four_holes_and_a_round_corner() {
    let mut shapes = Shapes::default();
    let body = bracket::bracket(&mut shapes).expect("the example runs");
    assert_eq!(body.mesh.check(), Ok(()));
    // Eight flat faces, four holes, and the rounding of 3 mm along the 30 mm of the inner corner
    assert_eq!(topology(&shapes, &body).expect("faces").faces.len(), 8 + 4 + 1);
    let plates = (40.0 + 36.0) * 30.0 * bracket::THICK;
    let holes = 4.0 * PI * 2.5 * 2.5 * bracket::THICK;
    near(measure(&shapes, &body).expect("a size").volume, plates - holes + (1.0 - PI / 4.0) * 9.0 * 30.0);
}

#[test]
fn a_plate_goes_into_two_files() {
    let mut shapes = Shapes::default();
    let body = plate::plate(&mut shapes).expect("the example runs");
    let holes: f64 = plate::HOLES.iter().map(|hole| PI * hole.2 * hole.2).sum();
    let [length, width, height] = plate::SIZE;
    near(measure(&shapes, &body).expect("a size").volume, (length * width - holes) * height);

    let [step, stl] = plate::files(&shapes, &body).expect("files");
    let read = file::step::read(&step).expect("our own file");
    let [product] = &read.model.products[..] else { panic!("one product") };
    let faces: Vec<_> = product.bodies.iter().flat_map(|body| &body.faces).collect();
    let mut radii: Vec<f64> = Vec::new();
    for face in &faces {
        if let Surface::Cylinder { radius, .. } = face.surface {
            radii.push(radius);
        }
    }
    radii.sort_by(f64::total_cmp);
    assert_eq!((faces.len(), radii), (6 + 5, vec![2.5, 2.5, 2.5, 2.5, 12.0]));
    // A title of 80 bytes, the count in 4, and 50 for each triangle
    assert_eq!(stl.len(), 84 + 50 * body.mesh.triangles.len());
}

#[test]
fn a_word_stands_up() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../io/tests/font/lines.ttf");
    let font = Face::read(std::fs::read(file).expect("the invented font"), 0).expect("a font");
    let mut shapes = Shapes::default();
    let bodies = word::letters(&mut shapes, &font, "HO").expect("the example runs");
    assert_eq!(bodies.len(), 2);
    // In this font an H is two posts of 190 x 1433 and a bar of 720 x 169, and as high as an A.
    let unit = word::HEIGHT / 1433.0;
    let area = (2.0 * 190.0 * 1433.0 + 720.0 * 169.0) * unit * unit;
    near(measure(&shapes, &bodies[0]).expect("a size").volume, area * word::THICKNESS);
    assert_eq!(bodies[1].mesh.check(), Ok(()));

    let archive = word::file(&shapes, &bodies, "HO").expect("a file");
    let archive = file::zip::Archive::open(&archive).expect("our own archive");
    assert!(archive.names().any(|name| name.ends_with(".model")));
}

#[test]
fn a_triangle_with_its_inner_circle() {
    let (drawing, state) = triangle().expect("the example runs");
    assert!(state.is_fully_defined() && !state.is_over_constrained());
    let near = |given: f64, by_hand: f64| assert!((given - by_hand).abs() < 1e-9, "{given}, by hand {by_hand}");
    let height = SIDE * 0.75_f64.sqrt();
    let radius = height / 3.0;
    for (point, by_hand) in
        drawing.points.iter().zip([(0.0, 0.0), (SIDE, 0.0), (SIDE / 2.0, height), (SIDE / 2.0, radius)])
    {
        near(point.x, by_hand.0);
        near(point.y, by_hand.1);
    }
    let CurveKind::Circle { radius: solved, .. } = drawing.curves[3].kind else { panic!("no circle") };
    near(solved, radius);

    // The circle touches the sides, so three corners stay beside it: from small to large, each corner, then the circle.
    let sizes: Vec<f64> = sketch::areas(&drawing).expect("areas").iter().map(|area| area.size).collect();
    let circle = PI * radius * radius;
    let corner = (SIDE * height / 2.0 - circle) / 3.0;
    assert_eq!(sizes.len(), 4);
    sizes.iter().zip([corner, corner, corner, circle]).for_each(|(&size, by_hand)| near(size, by_hand));
}

#[test]
fn two_circles_enclose_a_lens_and_two_moons() {
    // Two circles of the radius 1 whose centres are 1 apart: twice a third of the circle less a triangle
    let lens = 2.0 * PI / 3.0 - 3f64.sqrt() / 2.0;
    let near = |ours: f64, right: f64| assert!((ours - right).abs() < 1e-12, "{ours} instead of {right}");
    near(moon::moon().expect("the example runs").size, PI - lens);
    let mut sizes: Vec<f64> = area::enclosed(&[(1, moon::circle(0.0)), (2, moon::circle(1.0))])
        .expect("areas")
        .iter()
        .map(|a| a.size)
        .collect();
    sizes.sort_by(f64::total_cmp);
    assert_eq!(sizes.len(), 3);
    [lens, PI - lens, PI - lens].iter().zip(sizes).for_each(|(&right, ours)| near(ours, right));
}
