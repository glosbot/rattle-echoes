// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Meshes that are not clean, joined, cut and intersected: volumes by hand, and that the result is sound.

use body::Mesh;
use mesh::unclean::{Arranged, Inside, common, cut, join, touches};
use num::Vec3;

mod common;
use common::{ball, cuboid, heap, turned, volume};

fn close(mesh: &Mesh, expected: f64) {
    assert_eq!(mesh.check(), Ok(()), "{} triangles", mesh.triangles.len());
    let found = volume(mesh);
    assert!((found - expected).abs() < 1e-11 * (1.0 + expected), "{found} instead of {expected}");
}

const ALL: Inside = Inside::Positive;

#[test]
fn two_boxes_that_overlap_at_a_corner() {
    let (a, b) = (cuboid([0.0; 3], [2.0; 3]), cuboid([1.0; 3], [3.0; 3]));
    close(&join(&[&a, &b], ALL).unwrap(), 15.0);
    close(&cut(&a, &[&b], ALL).unwrap(), 7.0);
    close(&common(&[&a, &b], ALL).unwrap(), 1.0);
    // The same two in one mesh
    let both = heap(&[a, b]);
    assert!(!touches(&both).unwrap().is_empty());
    let one = join(&[&both], ALL).unwrap();
    close(&one, 15.0);
    assert_eq!(touches(&one).unwrap(), []);
    close(&join(&[&both], Inside::Odd).unwrap(), 14.0);
    close(&Arranged::new(&[&both]).unwrap().solid(|turns| turns[0] > 1).unwrap(), 1.0);
}

#[test]
fn boxes_that_touch_in_a_face_a_side_and_a_corner() {
    let a = cuboid([0.0; 3], [1.0; 3]);
    for (low, high) in [
        ([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]),
        ([1.0, 0.25, 0.25], [2.0, 0.75, 0.75]),
        ([1.0, 0.5, 0.5], [2.0, 1.5, 1.5]),
        ([1.0, 1.0, 0.0], [2.0, 2.0, 1.0]),
        ([1.0, 1.0, 0.5], [2.0, 2.0, 1.5]),
        ([1.0, 1.0, 1.0], [2.0, 2.0, 2.0]),
        ([3.0, 0.0, 0.0], [4.0, 1.0, 1.0]),
    ] {
        let b = cuboid(low, high);
        let size = volume(&b);
        close(&join(&[&a, &b], ALL).unwrap(), 1.0 + size);
        close(&cut(&a, &[&b], ALL).unwrap(), 1.0);
        assert!(common(&[&a, &b], ALL).unwrap().triangles.is_empty(), "{low:?}");
    }
    assert!(cut(&a, &[&a], ALL).unwrap().triangles.is_empty());
    close(&join(&[&a, &a, &a], ALL).unwrap(), 1.0);
}

#[test]
fn eight_boxes_around_one_point_and_a_ring_that_closes_on_its_own_side() {
    let mut boxes = Vec::new();
    for i in 0..8 {
        let low = [0, 1, 2].map(|k| f64::from(i >> k & 1));
        if (i as u32).count_ones() % 2 == 0 {
            boxes.push(cuboid(low, low.map(|x| x + 1.0)));
        }
    }
    // Four of eight, which touch along sides only and all in the middle
    close(&join(&[&heap(&boxes)], ALL).unwrap(), 4.0);
    // Beams in a ring; the first and the last one share only a side, and both its ends are joined by the ring
    let ring = [
        cuboid([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
        cuboid([-1.0, -3.0, 0.0], [0.5, 0.0, 1.0]),
        cuboid([0.0, -3.0, 0.0], [4.0, -2.0, 1.0]),
        cuboid([3.0, -3.0, 0.0], [4.0, 2.0, 1.0]),
        cuboid([1.0, 1.0, 0.0], [4.0, 2.0, 1.0]),
    ];
    // 1 + 4.5 + 4 + 5 + 3 without what lies in two: 0.5 and 1 and 1
    close(&join(&[&heap(&ring)], ALL).unwrap(), 15.0);
}

#[test]
fn a_part_inside_out_is_a_hollow() {
    let outer = cuboid([0.0; 3], [3.0; 3]);
    let mut inner = cuboid([1.0; 3], [2.0; 3]);
    close(&join(&[&heap(&[outer.clone(), inner.clone()])], ALL).unwrap(), 27.0);
    inner.triangles.iter_mut().for_each(|t| t.reverse());
    let hollow = heap(&[outer, inner.clone()]);
    close(&join(&[&hollow], ALL).unwrap(), 26.0);
    close(&common(&[&hollow, &cuboid([1.5; 3], [9.0; 3])], ALL).unwrap(), 27.0 / 8.0 - 1.0 / 8.0);
    assert!(join(&[&inner], ALL).unwrap().triangles.is_empty());
    close(&join(&[&inner], Inside::NotZero).unwrap(), 1.0);
}

#[test]
fn turned_boxes_keep_the_sum_of_their_volumes() {
    let a = cuboid([-1.0; 3], [1.0; 3]);
    for i in 0..40 {
        let i = f64::from(i);
        // At 0 the faces lie on each other; later nothing is even
        let b = turned(&a, 0.37 * i, 0.11 * i * i, 1.3 * i);
        let c = turned(&b, 1e-9 * i, 0.0, 1e-7);
        let made = Arranged::new(&[&a, &b, &c]).unwrap();
        let all = made.solid(|t| t.iter().any(|n| *n > 0)).unwrap();
        let twice = made.solid(|t| t.iter().filter(|n| **n > 0).count() > 1).unwrap();
        let thrice = made.solid(|t| t.iter().all(|n| *n > 0)).unwrap();
        for mesh in [&all, &twice, &thrice] {
            assert_eq!(mesh.check(), Ok(()), "{i}");
        }
        let sum = volume(&all) + volume(&twice) + volume(&thrice);
        assert!((sum - 24.0).abs() < 1e-10, "{i}: {sum}");
    }
}

#[test]
fn many_boxes_in_one_heap() {
    // A row of steps, each on half of the one before it: 100 boxes of 1 with 99 overlaps of 1/8
    let boxes: Vec<Mesh> = (0..100).map(|i| f64::from(i) / 2.0).map(|x| cuboid([x; 3], [x + 1.0; 3])).collect();
    let one = join(&[&heap(&boxes)], ALL).unwrap();
    close(&one, 100.0 - 99.0 / 8.0);
}

#[test]
fn a_mesh_that_is_open_is_refused_with_the_place() {
    let mut open = cuboid([0.0; 3], [1.0; 3]);
    open.triangles.pop();
    open.surfaces.pop();
    let error = join(&[&open], ALL).unwrap_err();
    assert!(error.fault == num::Fault::Refused && error.text.contains("not closed"), "{error}");
    let whole = cuboid([0.0; 3], [1.0; 3]);
    assert!(cut(&whole, &[&open], ALL).unwrap_err().text.contains("mesh 2"));
    assert_eq!(common(&[], ALL).unwrap_err().fault, num::Fault::Refused);
    assert!(join(&[], ALL).unwrap().triangles.is_empty());
    let mut wrong = whole.clone();
    wrong.points[3].x = f64::NAN;
    assert_eq!(join(&[&wrong], ALL).unwrap_err().fault, num::Fault::Argument);
}

#[test]
fn far_away_and_tiny_on_huge() {
    let far = [1e6, -2e6, 3e6];
    let box_at = |low: f64, high: f64| cuboid(far.map(|x| x + low), far.map(|x| x + high));
    let one = join(&[&box_at(0.0, 2.0), &box_at(1.0, 3.0)], ALL).unwrap();
    assert_eq!(one.check(), Ok(()));
    let near = Mesh { points: one.points.iter().map(|p| *p - Vec3::new(far[0], far[1], far[2])).collect(), ..one };
    close(&near, 15.0);
    let huge = cuboid([-1e4; 3], [1e4, 1e4, 0.0]);
    let tiny = cuboid([0.0, 0.0, -0.001], [0.001; 3]);
    let all = join(&[&huge, &tiny], ALL).unwrap();
    assert_eq!(all.check(), Ok(()));
    assert_eq!(all.triangles.len() % 2, 0);
    assert!((volume(&common(&[&huge, &tiny], ALL).unwrap()) - 1e-9).abs() < 1e-15);
}

#[test]
fn balls_with_many_facets() {
    let (a, b) = (ball(Vec3::ZERO, 10.0, 150), ball(Vec3::new(3.0, 4.0, 5.0), 10.0, 150));
    let begin = std::time::Instant::now();
    let made = Arranged::new(&[&a, &b]).unwrap();
    let all = made.solid(|t| t[0] > 0 || t[1] > 0).unwrap();
    let both = made.solid(|t| t[0] > 0 && t[1] > 0).unwrap();
    println!("two balls of {} triangles: {:.2} s", a.triangles.len(), begin.elapsed().as_secs_f64());
    assert_eq!((all.check(), both.check()), (Ok(()), Ok(())));
    let sum = volume(&a) + volume(&b);
    assert!((volume(&all) + volume(&both) - sum).abs() < 1e-10 * sum);
}

#[test]
fn tetrahedra_between_few_points_meet_in_every_way() {
    // Corners at 0 to 4 along each axis: sides on sides, corners in faces, faces in one plane, all of it often
    let mut state = 88_172_645_463_325_252u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 20) % 5
    };
    for round in 0..150 {
        let mut all = Vec::new();
        let mut sum = 0.0;
        while all.len() < 3 + round % 12 {
            let points: Vec<Vec3> = (0..4).map(|_| Vec3::new(next() as f64, next() as f64, next() as f64)).collect();
            let mut mesh =
                Mesh { points, triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]], surfaces: vec![0; 4] };
            if volume(&mesh) < 0.0 {
                mesh.triangles.iter_mut().for_each(|t| t.reverse());
            }
            if volume(&mesh) > 0.0 {
                sum += volume(&mesh);
                all.push(mesh);
            }
        }
        let made = Arranged::new(&[&heap(&all)]).unwrap_or_else(|e| panic!("{round}: {e}"));
        let mut found = 0.0;
        for deep in 0..all.len() as i32 {
            let mesh = made.solid(|t| t[0] > deep).unwrap_or_else(|e| panic!("{round}: {e}"));
            assert_eq!(mesh.check(), Ok(()), "{round}");
            found += volume(&mesh);
        }
        assert!((found - sum).abs() < 1e-11 * sum, "{round}: {found} instead of {sum}");
    }
}
