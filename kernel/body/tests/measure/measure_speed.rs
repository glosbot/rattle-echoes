// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How long the questions take for bodies with about 200,000 triangles. Not part of the usual tests:
//!
//!     cargo test --release -p body measure_speed -- --ignored --nocapture

use crate::measure_spline::{round_side, spline};
use crate::models::*;
use crate::shapes::*;
use body::Mesh;
use body::measure::{Patch, Place, Tree};
use geom::{Frame, Surface};
use num::{Matrix, Vec3};
use std::hint::black_box;
use std::time::Instant;

fn time<T>(what: &str, count: usize, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = black_box(work());
    let seconds = start.elapsed().as_secs_f64() / count as f64;
    if seconds < 1e-3 {
        println!("{what:<58} {:8.2} µs", seconds * 1e6);
    } else {
        println!("{what:<58} {:8.2} ms", seconds * 1e3);
    }
    result
}

fn one_body(name: &str, model: Model, half: Vec3) {
    let mesh = &model.body.mesh;
    println!("\n{name}: {} triangles", mesh.triangles.len());
    time("measure", 1, || model.measure());
    time("topology", 1, || body::topology(&model.shapes, &model.body).unwrap());
    let tree = time("tree", 1, || Tree::new(mesh).unwrap());
    let mut random = Random(1);
    let middle = tree.bounds().middle();
    let points: Vec<Vec3> = (0..2000)
        .map(|_| {
            let p = random.point(1.2);
            middle + v(p.x * half.x, p.y * half.y, p.z * half.z)
        })
        .collect();
    time("nearest point, per point", points.len(), || points.iter().map(|&p| tree.nearest(p).distance).sum::<f64>());
    let inside = time("inside or not, per point", points.len(), || {
        points.iter().filter(|&&p| tree.place(p, 1e-6) == Some(Place::Inside)).count()
    });
    println!("{:<58} {inside:8} of {}", "points inside", points.len());
}

fn two_bodies(name: &str, one: &Mesh, two: &Mesh, distance: f64) {
    let (a, b) = (Tree::new(one).unwrap(), Tree::new(two).unwrap());
    let gap = time(name, 1, || a.gap(&b));
    assert!((gap.distance - distance).abs() < 1e-9 * (1.0 + distance), "{} instead of {distance}", gap.distance);
}

#[test]
#[ignore = "measures time only"]
fn bodies_with_200_000_triangles() {
    let ball = ball(50.0, 317, 316);
    let sphere = Surface::Sphere { frame: Frame::WORLD, radius: 50.0 };
    let plate = plate(19, sides(3.0) / 4, 4.0);
    let bar = bar(20.0, 50_000, 0.0, 100.0);
    one_body("ball", Model::new(vec![sphere], ball.clone()), v(50.0, 50.0, 50.0));
    let flat = planes(Vec3::ZERO, v(190.0, 190.0, 4.0)).into_iter();
    let axis = |i: usize| v(10.0 * (i % 19) as f64 + 5.0, 10.0 * (i / 19) as f64 + 5.0, 0.0);
    let holes = (0..361).map(|i| cylinder(axis(i), Vec3::Z, 3.0));
    one_body("plate with 361 holes", Model::new(flat.chain(holes).collect(), plate.clone()), v(95.0, 95.0, 2.0));
    let surfaces = round_bar(20.0, 0.0, 100.0).shapes.surfaces;
    one_body("round bar of needles", Model::new(surfaces, bar.clone()), v(20.0, 20.0, 50.0));

    println!("\ndistance of two bodies with 200,000 triangles each, their trees at hand");
    let tilt = turn(v(1.0, 0.4, 0.2), 0.9);
    let along = |by: Matrix| by.then(&tilt);
    two_bodies("two balls side by side", &ball, &moved(ball.clone(), &shift(0.0, 0.0, 103.0)), 3.0);
    two_bodies(
        "two plates on each other, 1 mm apart, tilted",
        &moved(plate.clone(), &along(shift(0.0, 0.0, 0.0))),
        &moved(plate.clone(), &along(shift(3.0, 2.0, 5.0))),
        1.0,
    );
    two_bodies(
        "two plates that touch, tilted",
        &moved(plate.clone(), &along(shift(0.0, 0.0, 0.0))),
        &moved(plate.clone(), &along(shift(3.0, 2.0, 4.0))),
        0.0,
    );
    let hollow =
        together(&[block(v(-60.0, -60.0, -60.0), v(60.0, 60.0, 60.0)), inside_out(moved(ball.clone(), &scale(1.02)))]);
    let inner = moved(ball.clone(), &turn(v(1.0, 2.0, 3.0), 1.0));
    let (a, b) = (Tree::new(&hollow).unwrap(), Tree::new(&inner).unwrap());
    let gap = time("ball in a hollow with 1 mm all around", 1, || a.gap(&b));
    println!("{:<58} {:8.5} mm", "", gap.distance);
    let (a, b) = (Tree::new(&bar).unwrap(), Tree::new(&moved(ball, &shift(0.0, 0.0, 60.0))).unwrap());
    let gap = time("ball and bar that cross", 1, || a.gap(&b));
    assert_eq!(gap.distance, 0.0);
}

#[test]
#[ignore = "measures time only"]
fn questions_to_a_face_by_its_parameters() {
    let ways = |name: &str, model: Model| {
        let t = body::topology(&model.shapes, &model.body).unwrap();
        let mesh = &model.body.mesh;
        println!("\n{name}: {} triangles, {} edges", mesh.triangles.len(), t.edges.len());
        let side = face_on(&t, 0) as usize;
        let open = || Patch::new(&model.shapes, mesh, &t, side).unwrap();
        let place = v(3.0, 4.0, 3.0);
        time("a face, and the normal at a point", 20, || (0..20).map(|_| open().normal_at(place)).collect::<Vec<_>>());
        let [(u, _), (v, top)] =
            time("a face, and its range", 5, || (0..5).map(|_| open().range().unwrap()).last()).unwrap();
        let v = 0.5 * (v + top);
        time("a face, and the point at a parameter", 1000, || {
            (0..1000).map(|_| open().point(u, v)).collect::<Vec<_>>()
        });
        time("a face, and whether a parameter is on it", 20, || (0..20).filter(|_| open().has(u, v)).count());
        let patch = open();
        time("the same face, one more normal", 1000, || (0..1000).map(|_| patch.normal_at(place)).collect::<Vec<_>>());
        time("the same face, one more parameter", 1000, || (0..1000).filter(|_| patch.has(u, v)).count());
    };
    ways("a round side", round_bar(5.0, 0.0, 8.0));
    // Knots put into a round side do not move it: 4 by 1 pieces become 404 by 21.
    let mut fine = round_side(5.0, 0.0, 8.0, 0.0);
    let ((from, to), (low, high)) = (fine.domain_u(), fine.domain_v());
    for i in 1..=400 {
        fine = fine.with_knot_u(from + (to - from) * f64::from(i) / 401.0, 1);
    }
    for i in 1..=20 {
        fine = fine.with_knot_v(low + (high - low) * f64::from(i) / 21.0, 1);
    }
    let mut bar = round_bar(5.0, 0.0, 8.0);
    bar.shapes.surfaces[0] = spline(fine);
    ways("a side on a spline of 8,484 pieces", bar);
}
