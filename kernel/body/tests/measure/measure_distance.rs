// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::shapes::*;
use body::Mesh;
use body::measure::{Gap, Tree};
use num::{Matrix, Vec3};
use std::f64::consts::PI;

fn tree(mesh: &Mesh) -> Tree {
    Tree::new(mesh).unwrap()
}

/// The points must be as far apart as the distance says, and the order of the bodies must not matter.
fn gap(a: &Tree, b: &Tree) -> Gap {
    let gap = a.gap(b);
    let [p, q] = gap.points;
    assert!(((p - q).length() - gap.distance).abs() < 1e-12 * (1.0 + gap.distance), "{gap:?}");
    let back = b.gap(a);
    assert!((back.distance - gap.distance).abs() <= 1e-11 * (1.0 + gap.distance), "{gap:?} {back:?}");
    gap
}

#[test]
fn boxes_face_to_face_edge_to_edge_corner_to_corner() {
    let one = tree(&block(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0)));
    let cases = [
        (v(3.0, 0.2, 0.2), v(4.0, 0.8, 0.8), 2.0),
        (v(4.0, 5.0, -1.0), v(5.0, 6.0, 2.0), 5.0),
        (v(3.0, 4.0, 2.0), v(4.0, 5.0, 9.0), 14f64.sqrt()),
        (v(1.0, 0.0, 0.0), v(2.0, 1.0, 1.0), 0.0),
        (v(-3.0, -3.0, -1e-9), v(-1e-9, -1e-9, 1.0), 2f64.sqrt() * 1e-9),
    ];
    for (min, max, distance) in cases {
        let found = gap(&one, &tree(&block(min, max)));
        assert!((found.distance - distance).abs() < 1e-15 * (1.0 + 10.0 * distance), "{found:?} instead of {distance}");
    }
    let corners = gap(&one, &tree(&block(v(3.0, 4.0, 2.0), v(4.0, 5.0, 9.0))));
    assert_eq!(corners.points, [v(1.0, 1.0, 1.0), v(3.0, 4.0, 2.0)]);
}

#[test]
fn edges_that_cross_in_the_air() {
    // Two square bars standing on an edge, at right angles to each other: only the insides of their edges are near.
    let r = 2f64.sqrt();
    let upright = turn(Vec3::X, PI / 4.0);
    let along_x = moved(block(v(-9.0, -1.0, -1.0), v(11.0, 1.0, 1.0)), &upright);
    let along_y = moved(along_x.clone(), &turn(Vec3::Z, PI / 2.0).then(&shift(1.0, 0.5, 2.0 * r + 0.25)));
    let found = gap(&tree(&along_x), &tree(&along_y));
    assert!(near(found.distance, 0.25, 1.0), "{found:?}");
    assert!(near_point(found.points[0], v(1.0, 0.0, r), 10.0), "{found:?}");
    assert!(near_point(found.points[1], v(1.0, 0.0, r + 0.25), 10.0), "{found:?}");
}

#[test]
fn turned_boxes_against_going_to_and_fro() {
    // For two convex bodies, going from one to the nearest point of the other and back again ends at the nearest pair.
    let mut random = Random(11);
    for size in [1.0, 1e-3, 1e4] {
        let half = [v(3.0, 1.0, 0.5) * size, v(0.7, 2.0, 1.5) * size];
        let nearest = |i: usize, by: &Matrix, p: Vec3| {
            let d = p - by.origin;
            let on = |axis: Vec3, half: f64| axis * d.dot(axis).clamp(-half, half);
            by.origin + on(by.x, half[i].x) + on(by.y, half[i].y) + on(by.z, half[i].z)
        };
        let mut apart = 0;
        for _ in 0..150 {
            let by = [random.place(3.0 * size), random.place(3.0 * size)];
            let trees = [0, 1].map(|i| tree(&moved(block(-half[i], half[i]), &by[i])));
            let mut p = by[0].origin;
            let mut q = p;
            for _ in 0..20_000 {
                q = nearest(1, &by[1], p);
                p = nearest(0, &by[0], q);
            }
            // Bodies that overlap or nearly touch are where going to and fro takes too long.
            let expected = (p - q).length() / size;
            let found = gap(&trees[0], &trees[1]);
            let same = if expected < 1e-2 { 1e-3 } else { 1e-9 };
            assert!((found.distance / size - expected).abs() < same, "{found:?} instead of {expected}, size {size}");
            for i in 0..2 {
                let beside = (nearest(i, &by[i], found.points[i]) - found.points[i]).length();
                assert!(beside < 1e-14 * size * 10.0, "{found:?} lies {beside} beside body {i}, size {size}");
            }
            apart += (expected > 1e-2) as usize;
        }
        assert!((30..120).contains(&apart), "{apart}");
    }
}

#[test]
fn lines_against_a_search() {
    // The distance from one line to a point that runs along the other has a single lowest place.
    let from_line = |p: Vec3, [a, b]: [Vec3; 2]| {
        let along = b - a;
        (a + along * ((p - a).dot(along) / along.dot(along)).clamp(0.0, 1.0) - p).length()
    };
    let mut random = Random(23);
    let mut at_ends = 0;
    for _ in 0..500 {
        let [one, two] = [0, 1].map(|_| [random.point(5.0), random.point(5.0)]);
        let at = |s: f64| from_line(two[0] + (two[1] - two[0]) * s, one);
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..100 {
            let third = (high - low) / 3.0;
            if at(low + third) < at(high - third) {
                high -= third;
            } else {
                low += third;
            }
        }
        at_ends += (low == 0.0 || high == 1.0) as usize;
        let found = gap(&Tree::line(&one).unwrap(), &Tree::line(&two).unwrap());
        assert!((found.distance - at(low)).abs() < 1e-12, "{found:?} instead of {}", at(low));
    }
    assert!((50..450).contains(&at_ends), "{at_ends}");
    // A line with several stretches is as near as its nearest stretch.
    let bent = Tree::line(&[v(0.0, 9.0, 0.0), v(0.0, 0.0, 0.0), v(5.0, 0.0, 0.0), v(5.0, 0.0, 9.0)]).unwrap();
    assert_eq!(gap(&bent, &Tree::line(&[v(3.0, 2.0, 0.0)]).unwrap()).distance, 2.0);
    assert_eq!(gap(&bent, &Tree::line(&[v(8.0, 0.0, 7.0)]).unwrap()).distance, 3.0);
}

#[test]
fn axis_to_the_wall_of_its_hole() {
    let (radius, sides) = (2.0, 32);
    let by = Matrix { origin: v(300.0, -20.0, 5.0), ..turn(v(3.0, -1.0, 2.0), 0.7) };
    let body = tree(&moved(drilled(5.0, radius, sides / 4, 0.0, 4.0), &by));
    let axis = Tree::line(&[v(0.0, 0.0, -1e4), v(0.0, 0.0, 1e4)].map(|p| by.point(p))).unwrap();
    // The middle of a facet is nearer than its corners.
    let flat = radius * (PI / sides as f64).cos();
    assert!((gap(&body, &axis).distance - flat).abs() < 1e-10);
    let point = Tree::line(&[by.point(v(1.0, 0.0, 6.0))]).unwrap();
    let found = gap(&body, &point);
    // 2 mm above the hole, 1 mm beside the axis towards a corner: the nearest point is on the rim, on the facet beside.
    let beside = flat - (PI / sides as f64).cos();
    assert!((found.distance - beside.hypot(2.0)).abs() < 1e-12, "{found:?}");
    assert!(Tree::line(&[]).is_none());
}

#[test]
fn a_solid_is_full_and_its_hollow_is_not() {
    let outer = block(v(0.0, 0.0, 0.0), v(10.0, 10.0, 10.0));
    let hollow = inside_out(block(v(1.0, 1.0, 1.0), v(9.0, 9.0, 9.0)));
    let guest = tree(&block(v(4.0, 4.0, 2.0), v(5.0, 5.0, 3.0)));
    let inside = gap(&tree(&outer), &guest);
    assert_eq!(inside.distance, 0.0);
    let found = gap(&tree(&together(&[outer, hollow])), &guest);
    assert_eq!((found.distance, found.points[0].z, found.points[1].z), (1.0, 1.0, 2.0));
    // For one point the surface counts with `nearest`, the full solid with `gap`.
    let solid = tree(&block(v(0.0, 0.0, 0.0), v(10.0, 10.0, 10.0)));
    let p = v(4.0, 5.0, 8.5);
    assert_eq!(solid.nearest(p).distance, 1.5);
    assert_eq!(solid.nearest(p).point, v(4.0, 5.0, 10.0));
    assert_eq!(gap(&solid, &Tree::line(&[p]).unwrap()).distance, 0.0);
}

#[test]
fn bodies_that_cross_have_a_common_point() {
    // The bar goes through the block; no corner of either lies in the other.
    let one = tree(&block(v(-3.0, -3.0, -1.0), v(3.0, 3.0, 1.0)));
    let two = tree(&moved(bar(1.0, 5, -4.0, 4.0), &turn(v(1.0, 0.3, 0.0), 0.2)));
    let found = gap(&one, &two);
    assert_eq!(found.distance, 0.0);
    assert!(
        one.nearest(found.points[0]).distance < 1e-14 && two.nearest(found.points[0]).distance < 1e-14,
        "{found:?}"
    );
}

#[test]
fn nearest_point_of_a_ball_looks_at_every_triangle() {
    let mesh = moved(ball(5.0, 40, 40), &shift(1e3, 0.0, 0.0));
    let body = tree(&mesh);
    let mut random = Random(3);
    for _ in 0..200 {
        let p = v(1e3, 0.0, 0.0) + random.point(12.0);
        let found = body.nearest(p);
        // No triangle alone is nearer, and the one that is named is as near as the answer.
        let alone = |t: usize| {
            let own = Mesh { points: mesh.points.clone(), triangles: vec![mesh.triangles[t]], surfaces: vec![0] };
            tree(&own).nearest(p).distance
        };
        assert_eq!(alone(found.triangle as usize), found.distance);
        for t in (0..mesh.triangles.len()).step_by(97) {
            assert!(alone(t) >= found.distance, "{p:?} {t}");
        }
        assert!(near((found.point - p).length(), found.distance, 100.0));
        // The same answer when it is asked for only up to a distance, and none when that is too small.
        assert_eq!(body.nearest_within(p, found.distance * (1.0 + 1e-12)), Some(found));
        assert_eq!(body.nearest_within(p, found.distance * (1.0 - 1e-12)), None);
    }
}

#[test]
fn needles_do_not_disturb_the_distance() {
    // Squares cut into needles, some as thin as 1e-9 mm, must be as far as the squares.
    let sheet = |z: f64| {
        let mut xs = vec![0.0, 1e-9, 2e-9, 1e-6, 0.3, 0.3 + 1e-9, 77.0, 100.0];
        xs.dedup();
        let points = xs.iter().flat_map(|&x| [v(x, 0.0, z), v(x, 100.0, z)]).collect();
        let quads = 0..xs.len() as u32 - 1;
        let triangles: Vec<[u32; 3]> =
            quads.flat_map(|i| [[2 * i, 2 * i + 2, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 1]]).collect();
        Mesh { points, surfaces: vec![0; triangles.len()], triangles }
    };
    let by = turn(v(1.0, 2.0, 3.0), 1.0);
    let (low, high) = (tree(&moved(sheet(0.0), &by)), tree(&moved(sheet(0.125), &by)));
    assert!((gap(&low, &high).distance - 0.125).abs() < 1e-12);
    let mut random = Random(5);
    for _ in 0..500 {
        let p = random.point(100.0);
        let out = |c: f64| (c - c.clamp(0.0, 100.0)).abs();
        let expected = out(p.x).hypot(out(p.y)).hypot(p.z);
        assert!((low.nearest(by.point(p)).distance - expected).abs() < 1e-11, "{p:?}");
    }
}

#[test]
fn only_what_is_nearer_than_a_limit() {
    // Two blocks 3 mm apart
    let cube = |x: f64| tree(&block(v(x, 0.0, 0.0), v(x + 10.0, 10.0, 10.0)));
    let (one, two) = (cube(0.0), cube(13.0));
    for reach in [3.0 + 1e-9, 4.0, 100.0] {
        let near = one.gap_within(&two, reach).expect("nearer than that");
        assert!((near.distance - 3.0).abs() < 1e-12, "{reach}: {near:?}");
    }
    for reach in [3.0, 2.0, 1e-9, 0.0, -1.0] {
        assert_eq!(one.gap_within(&two, reach), None, "{reach}");
    }
}
