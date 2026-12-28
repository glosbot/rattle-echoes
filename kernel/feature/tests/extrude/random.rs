// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Random outlines from lines and arcs, in random places.

use crate::outlines::*;
use body::{Body, Shapes};
use geom::{Frame, Segment};
use num::Vec3;
use sketch::Border;
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

/// An arc from a to b that leaves the straight way by `angle` to the right.
fn bent(a: Vec3, b: Vec3, angle: f64) -> Segment {
    let (half, across) = ((b - a) * 0.5, v(a.y - b.y, b.x - a.x) * 0.5);
    let centre = a + half + across * (1.0 / angle.tan());
    let radius = half.length() / angle.sin().abs();
    let from = (a - centre).y.atan2((a - centre).x);
    arc(centre, radius, from, from + 2.0 * angle)
}

fn bits(p: Vec3) -> [u64; 3] {
    [p.x, p.y, p.z].map(f64::to_bits)
}

/// A rectangle, divided from bottom to top by a chain of lines and arcs. Both halves have the same points on the chain,
/// bit for bit, and are the whole block together.
#[test]
fn both_sides_of_a_curve_fit() {
    let mut random = Random(11);
    for round in 0..60 {
        let (wide, high) = (random.between(20.0, 90.0), random.between(20.0, 90.0));
        let count = 2 + random.between(0.0, 6.0) as usize;
        let sill = [line(v(0.0, 0.0), v(wide, 0.0)), line(v(wide, high), v(0.0, high))];
        let (low, top) = (random.between(0.3, 0.7) * wide, random.between(0.3, 0.7) * wide);
        let part = |piece: &Segment, start: f64, end: f64| Segment { start, end, ..piece.clone() };
        let mut corners = vec![part(&sill[0], 0.0, low).end_point()];
        for i in 1..count {
            corners.push(v(random.between(0.35, 0.65) * wide, high * i as f64 / count as f64));
        }
        corners.push(part(&sill[1], 0.0, wide - top).end_point());
        let chain: Vec<Segment> = corners
            .windows(2)
            .map(|c| {
                // An arc that never turns back downwards stays between the heights of its ends and meets no other piece.
                let steep = (c[1].y - c[0].y).atan2((c[1].x - c[0].x).abs());
                let angle = random.between(0.02, 0.5).min(0.9 * steep) * if random.chance(0.5) { 1.0 } else { -1.0 };
                if random.chance(0.6) { bent(c[0], c[1], angle) } else { line(c[0], c[1]) }
            })
            .collect();
        let mut left = vec![part(&sill[0], 0.0, low)];
        left.extend(chain.iter().cloned());
        left.extend([part(&sill[1], wide - top, wide), line(v(0.0, high), v(0.0, 0.0))]);
        let mut right =
            vec![part(&sill[0], low, wide), line(v(wide, 0.0), v(wide, high)), part(&sill[1], 0.0, wide - top)];
        right.extend(chain.iter().rev().map(Segment::reversed));

        let place = if round % 2 == 0 { Frame::WORLD } else { random.frame() };
        let height = random.between(0.2, 30.0);
        let mut shapes = Shapes::default();
        let halves = [left, right].map(|pieces| {
            let borders = [border(pieces)];
            let body = push(&mut shapes, place, &borders, 0.0, height).unwrap_or_else(|e| panic!("{round}: {e}"));
            let (exact, facets) = areas_in(&place, &borders);
            near(volume(&body), facets * height, 1e-9 * wide * high * height);
            let surface = size(&body.mesh).area;
            near(volume(&body), exact * height, (0.0005 * exact * height).max(0.0015 * surface));
            body
        });
        let points = |body: &Body| body.mesh.points.iter().map(|p| bits(*p)).collect::<BTreeSet<_>>();
        let [a, b] = [&halves[0], &halves[1]].map(points);
        // All points of the smaller body but its own four corners belong to the chain.
        assert_eq!(a.intersection(&b).count() + 4, a.len(), "round {round}");
        assert_eq!(b.len(), a.len(), "round {round}");
        let whole = body::join(&shapes, &[&halves[0], &halves[1]]).unwrap_or_else(|e| panic!("{round}: {e}"));
        near(volume(&whole), wide * high * height, 1e-6 * size(&whole.mesh).area);
        assert_eq!(body::pieces(&whole).unwrap().len(), 1);
        assert!(body::intersect(&shapes, &halves[0], &halves[1]).unwrap().mesh.triangles.is_empty(), "round {round}");
    }
}

/// Holes that touch the rim of a disc from inside, wherever and however large. Near the touching place the two circles
/// are closer together than their facets are to them.
#[test]
fn holes_touch_a_rim_anywhere() {
    let mut random = Random(5);
    for round in 0..150 {
        let (angle, rim) = (random.between(-PI, PI), random.between(3.0, 60.0));
        let hole = rim * random.between(0.05, 0.97);
        let centre = v((rim - hole) * angle.cos(), (rim - hole) * angle.sin());
        let borders: [Border; 2] = [
            border(vec![arc(v(0.0, 0.0), rim, angle, angle + TAU)]),
            border(vec![arc(centre, hole, angle + TAU, angle)]),
        ];
        let body = push(&mut Shapes::default(), Frame::WORLD, &borders, 0.0, 1.0);
        let body = body.unwrap_or_else(|e| panic!("round {round}, {rim} and {hole} at {angle}: {e}"));
        let exact = PI * (rim * rim - hole * hole);
        near(volume(&body), exact, 0.0015 * size(&body.mesh).area);
        assert_eq!(body::pieces(&body).unwrap().len(), 1);
    }
}

#[test]
fn the_same_input_gives_the_same_bits() {
    let borders = [rounded(v(0.0, 0.0), v(31.7, 22.3), 3.3), reversed(&circle(v(11.1, 9.9), 4.4))];
    let place = Random(9).frame();
    let made = || {
        let mut shapes = Shapes::default();
        let body = push(&mut shapes, place, &borders, -0.7, 2.9).unwrap();
        (body, shapes.surfaces, shapes.borders)
    };
    assert_eq!(made(), made());
}

/// A grille with 2,400 round holes.
#[test]
fn a_grille_is_quick() {
    let mut borders = vec![rectangle(v(0.0, 0.0), v(180.0, 120.0))];
    for i in 0..2400 {
        borders.push(reversed(&circle(v(1.5 + 3.0 * (i % 60) as f64, 1.5 + 3.0 * (i / 60) as f64), 1.0)));
    }
    let start = std::time::Instant::now();
    let body = push(&mut Shapes::default(), Frame::WORLD, &borders, 0.0, 2.0).unwrap();
    println!("{} triangles in {:?}", body.mesh.triangles.len(), start.elapsed());
    let (_, facets) = areas(&borders);
    near(volume(&body), 2.0 * facets, 1e-6);
}
