// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Good meshes, broken in known ways and repaired: then the answer is known.

use body::Mesh;
use mesh::repair::{Holes, Repair, faults, repair, reversed};
use num::{Fault, Vec3};

mod common;
use common::{ball, cuboid, heap, turned, volume};

/// Every triangle with three points of its own, as an STL file has them.
fn loose(mesh: &Mesh) -> Mesh {
    let points = mesh.triangles.iter().flatten().map(|&corner| mesh.points[corner as usize]).collect();
    let triangles = (0..mesh.triangles.len() as u32).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
    Mesh { points, triangles, surfaces: mesh.surfaces.clone() }
}

fn without(mesh: &Mesh, gone: impl Fn(usize) -> bool) -> Mesh {
    let kept: Vec<usize> = (0..mesh.triangles.len()).filter(|&i| !gone(i)).collect();
    Mesh {
        points: mesh.points.clone(),
        triangles: kept.iter().map(|&i| mesh.triangles[i]).collect(),
        surfaces: kept.iter().map(|&i| mesh.surfaces[i]).collect(),
    }
}

fn close(mesh: &Mesh, expected: f64) {
    assert_eq!(mesh.check(), Ok(()), "{} triangles", mesh.triangles.len());
    assert!((volume(mesh) - expected).abs() < 1e-11 * (1.0 + expected), "{} instead of {expected}", volume(mesh));
    assert!(faults(mesh).unwrap().is_clean(), "{:?}", faults(mesh));
}

fn cube() -> Mesh {
    turned(&cuboid([0.0; 3], [2.0; 3]), 0.3, 0.5, 0.7)
}

#[test]
fn a_clean_mesh_stays_as_it_is() {
    let cube = cube();
    assert!(faults(&cube).unwrap().is_clean());
    let (same, report) = repair(&cube, &Repair::default()).unwrap();
    assert_eq!((same.triangles.len(), same.points.len()), (12, 8));
    assert_eq!(report, Default::default());
    close(&same, 8.0);
    let (none, _) = repair(&Mesh::default(), &Repair::default()).unwrap();
    assert!(none.triangles.is_empty());
}

#[test]
fn points_of_an_stl_file_become_one() {
    let mut mesh = loose(&cube());
    assert_eq!(faults(&mesh).unwrap().points, 36 - 8);
    // Each a little beside its place
    for (i, p) in mesh.points.iter_mut().enumerate() {
        *p = *p + Vec3::new(1.0, -1.0, 0.5) * (1e-6 * (i % 3) as f64);
    }
    let (made, report) = repair(&mesh, &Repair::default()).unwrap();
    assert_eq!((made.points.len(), report.joined), (8, 28));
    assert_eq!(made.check(), Ok(()));
    assert!((volume(&made) - 8.0).abs() < 1e-4);
}

#[test]
fn wrong_sides_doubles_and_empty_triangles() {
    let mut mesh = loose(&cube());
    for i in [1, 4, 5, 9] {
        mesh.triangles[i].swap(0, 1);
    }
    mesh.triangles.extend([mesh.triangles[2], mesh.triangles[7], [0, 0, 1]]);
    let [a, b, c] = mesh.triangles[7];
    mesh.triangles.push([b, a, c]);
    mesh.surfaces.extend([0; 4]);
    let found = faults(&mesh).unwrap();
    assert_eq!((found.doubled, found.empty, found.turned, found.holes.len()), (3, 1, 4, 0));
    let (made, report) = repair(&mesh, &Repair::default()).unwrap();
    assert_eq!((report.dropped, report.turned), (4, 4));
    close(&made, 8.0);
    // All of it inside out
    let mut inwards = cube();
    inwards.triangles.iter_mut().for_each(|t| t.reverse());
    assert_eq!(faults(&inwards).unwrap().turned, 12);
    close(&repair(&inwards, &Repair::default()).unwrap().0, 8.0);
}

#[test]
fn a_hollow_stays_a_hollow() {
    let mut inner = cuboid([0.5; 3], [1.0; 3]);
    inner.triangles.iter_mut().for_each(|t| t.reverse());
    let mesh = heap(&[cuboid([0.0; 3], [2.0; 3]), inner]);
    close(&repair(&mesh, &Repair::default()).unwrap().0, 8.0 - 0.125);
}

#[test]
fn holes_in_a_box_are_closed_flat() {
    let cube = cube();
    // One triangle, a whole side, two sides beside each other, and one triangle that has only a corner in common with a side
    for (gone, count) in [(vec![3], 1), (vec![4, 5], 1), (vec![0, 1, 6, 7], 1), (vec![2, 8, 9], 2)] {
        let mesh = without(&cube, |i| gone.contains(&i));
        assert_eq!(faults(&mesh).unwrap().holes.len(), count, "{gone:?}");
        let (made, report) = repair(&mesh, &Repair::default()).unwrap();
        assert_eq!((report.closed.len(), report.left.len()), (count, 0));
        assert_eq!(made.check(), Ok(()));
        if gone.len() < 3 {
            close(&made, 8.0);
        }
    }
    let open = without(&cube, |i| i == 3);
    let (left, report) = repair(&open, &Repair { holes: Holes::Leave, ..Repair::default() }).unwrap();
    assert_eq!((left.triangles.len(), report.left.len()), (11, 1));
    let (left, _) = repair(&open, &Repair { longest: 1.0, ..Repair::default() }).unwrap();
    assert_eq!(left.triangles.len(), 11);
}

#[test]
fn the_ends_of_a_pipe_become_rings() {
    let mut inner = cuboid([1.0, 1.0, 0.0], [2.0, 2.0, 5.0]);
    inner.triangles.iter_mut().for_each(|t| t.reverse());
    let pipe = heap(&[without(&cuboid([0.0; 3], [3.0, 3.0, 5.0]), |i| i < 4), without(&inner, |i| i < 4)]);
    let how = Repair { inside: None, ..Repair::default() };
    let (made, report) = repair(&pipe, &how).unwrap();
    assert_eq!(report.closed.len(), 4);
    close(&made, 8.0 * 5.0);
}

#[test]
fn a_hole_in_a_ball_is_closed_round() {
    let whole = ball(Vec3::ZERO, 10.0, 48);
    let height = |p: u32| whole.points[p as usize].dot(Vec3::new(1.0, 2.0, 2.0)) / 3.0;
    let top = |i: usize| whole.triangles[i].map(height).iter().sum::<f64>() / 3.0 > 8.0;
    let mesh = without(&whole, top);
    let (flat, _) = repair(&mesh, &Repair::default()).unwrap();
    let (round, report) = repair(&mesh, &Repair { holes: Holes::Smooth, ..Repair::default() }).unwrap();
    assert_eq!((flat.check(), round.check(), report.closed.len()), (Ok(()), Ok(()), 1));
    let missing = [&flat, &round].map(|mesh| 1.0 - volume(mesh) / volume(&whole));
    // What a flat patch leaves out lies between the caps above the lowest and the highest point
    // of the jagged border: a cap of the height h has h² (3 r - h) / (4 r³) of the ball
    let (gone, kept): (Vec<usize>, Vec<usize>) = (0..whole.triangles.len()).partition(|&i| top(i));
    let points = |list: &[usize]| list.iter().flat_map(|&i| whole.triangles[i]).collect::<Vec<u32>>();
    let kept = points(&kept);
    let border = || points(&gone).into_iter().filter(|p| kept.contains(p)).map(height);
    let share = |z: f64| (10.0 - z) * (10.0 - z) * (20.0 + z) / 4000.0;
    let [most, least] = [border().fold(10.0, f64::min), border().fold(0.0, f64::max)].map(share);
    assert!(missing[0] > least && missing[0] < most, "{missing:?} {least} {most}");
    println!("a ball without a cap: {missing:?} of its volume missing");
    let farthest = round.points.iter().map(|p| (p.length() - 10.0).abs()).fold(0.0, f64::max);
    // A thin plate over a disc of the radius a that goes on with the slope s is s a / 2 high: over
    // a cap that is 2 high (a = 6, s = 6 / 8) it is 0.25 away from the ball. The first guess in
    // this place, 0.06, had no reason behind it
    assert!(farthest < 0.25, "{farthest}");
    assert!(missing[1].abs() < missing[0] / 10.0, "{missing:?}");
}

#[test]
fn borders_that_nearly_meet_are_sewn() {
    // Two halves of a box, 0.02 mm apart, one of them with more points on its border
    let half = |low: f64, high: f64, open: [usize; 2]| {
        without(&cuboid([low, 0.0, 0.0], [high, 2.0, 2.0]), |i| open.contains(&i))
    };
    let mut left = half(0.0, 1.0, [10, 11]);
    let right = half(1.02, 2.0, [8, 9]);
    // Triangle by triangle, those with a side along x = 1 between y = 0 and y = 2 at z = 0 get its middle
    let middle = left.points.len() as u32;
    left.points.push(Vec3::new(1.0, 1.0, 0.0));
    let (i, k) = (0..left.triangles.len())
        .flat_map(|i| (0..3).map(move |k| (i, k)))
        .find(|&(i, k)| {
            let [a, b] = [k, (k + 1) % 3].map(|k| left.points[left.triangles[i][k] as usize]);
            [a, b].iter().all(|p| p.x == 1.0 && p.z == 0.0)
        })
        .unwrap();
    let t = left.triangles[i];
    left.triangles[i][(k + 1) % 3] = middle;
    left.triangles.push([middle, t[(k + 1) % 3], t[(k + 2) % 3]]);
    left.surfaces.push(left.surfaces[i]);
    let mesh = heap(&[left, right]);
    assert_eq!(faults(&mesh).unwrap().holes.len(), 2);
    let (made, report) = repair(&mesh, &Repair { gap: 0.05, ..Repair::default() }).unwrap();
    assert_eq!((report.closed.len(), report.sewn), (0, 5));
    assert_eq!(made.check(), Ok(()));
    assert!((volume(&made) - 8.0).abs() < 0.081, "{}", volume(&made));
    // Without sewing, both halves are closed for themselves
    let (two, report) = repair(&mesh, &Repair::default()).unwrap();
    assert_eq!(report.closed.len(), 2);
    close(&two, 4.0 + 0.98 * 4.0);
}

#[test]
fn parts_that_cross_become_one() {
    let mesh = heap(&[cuboid([0.0; 3], [2.0; 3]), cuboid([1.0; 3], [3.0; 3]), cuboid([0.5; 3], [0.75; 3])]);
    let (made, report) = repair(&loose(&mesh), &Repair::default()).unwrap();
    assert!(report.crossings > 0);
    close(&made, 15.0);
    let crumbs = heap(&[cuboid([0.0; 3], [2.0; 3]), cuboid([5.0; 3], [5.1; 3])]);
    let (made, report) = repair(&crumbs, &Repair { crumbs: 0.01, ..Repair::default() }).unwrap();
    assert_eq!(report.crumbs, 1);
    close(&made, 8.0);
}

#[test]
fn thin_triangles_go() {
    // A point 0.0001 mm beside a side, and one as close to a corner
    let mut mesh = cuboid([0.0; 3], [2.0; 3]);
    let t = mesh.triangles[2];
    let [a, b, c] = t.map(|p| mesh.points[p as usize]);
    let on = mesh.points.len() as u32;
    mesh.points.push((a + b) / 2.0 * 0.9999 + c * 0.0001);
    mesh.triangles[2] = [t[0], t[1], on];
    mesh.triangles.extend([[t[1], t[2], on], [t[2], t[0], on]]);
    mesh.surfaces.extend([mesh.surfaces[2]; 2]);
    let s = mesh.triangles[7];
    let near = mesh.points.len() as u32;
    let [a, b, c] = s.map(|p| mesh.points[p as usize]);
    mesh.points.push(a * 0.9999 + (b + c) * 0.00005);
    mesh.triangles[7] = [s[0], s[1], near];
    mesh.triangles.extend([[s[1], s[2], near], [s[2], s[0], near]]);
    mesh.surfaces.extend([mesh.surfaces[7]; 2]);
    close(&mesh, 8.0);
    let (made, report) = repair(&mesh, &Repair { thin: 0.001, ..Repair::default() }).unwrap();
    assert_eq!(report.thin[1], 0);
    assert_eq!(made.points.len(), 9);
    close(&made, 8.0);
}

#[test]
fn what_nobody_can_repair_is_refused() {
    // A ribbon that is turned by half before its ends meet
    let count = 24;
    let mut ribbon = Mesh::default();
    for i in 0..count {
        let turn = f64::from(i) / f64::from(count) * std::f64::consts::TAU;
        let out = Vec3::new(turn.cos(), turn.sin(), 0.0);
        let way = out * (turn / 2.0).cos() + Vec3::Z * (turn / 2.0).sin();
        ribbon.points.extend([out * 10.0 - way, out * 10.0 + way]);
    }
    for i in 0..count {
        let [a, b] = [2 * i, 2 * i + 1];
        let [c, d] = if i + 1 < count { [a + 2, b + 2] } else { [1, 0] };
        ribbon.triangles.extend([[a, b, c], [b, d, c]]);
        ribbon.surfaces.extend([0; 2]);
    }
    let error = repair(&ribbon, &Repair::default()).unwrap_err();
    assert!(error.fault == Fault::Refused && error.text.contains("one side"), "{error}");
    assert_eq!(repair(&cube(), &Repair { near: -1.0, ..Repair::default() }).unwrap_err().fault, Fault::Refused);
    let mut wrong = cube();
    wrong.triangles[0][0] = 99;
    assert_eq!(repair(&wrong, &Repair::default()).unwrap_err().fault, Fault::Argument);
    assert_eq!(faults(&wrong).unwrap_err().fault, Fault::Argument);
}

#[test]
fn a_ball_broken_in_every_way_at_once() {
    let whole = ball(Vec3::new(50.0, 0.0, 0.0), 10.0, 100);
    let mut mesh = loose(&whole);
    let mut state = 12345u64;
    let mut next = |most: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % most
    };
    let count = mesh.triangles.len();
    for _ in 0..500 {
        mesh.triangles[next(count)].reverse();
    }
    for _ in 0..300 {
        let copy = mesh.triangles[next(count)];
        mesh.triangles.push(copy);
        mesh.surfaces.push(0);
    }
    let gone: Vec<usize> = (0..40).map(|_| next(count)).collect();
    let mesh = without(&mesh, |i| gone.contains(&i));
    let begin = std::time::Instant::now();
    let (made, report) = repair(&mesh, &Repair::default()).unwrap();
    println!("{} triangles repaired in {:.2} s: {} holes", count, begin.elapsed().as_secs_f64(), report.closed.len());
    assert_eq!(made.check(), Ok(()));
    assert!(report.closed.len() > 20);
    assert!((volume(&made) / volume(&whole) - 1.0).abs() < 1e-5);
}

#[test]
fn a_turned_part_that_sticks_out_is_no_hollow() {
    // It lies half in the box and half above it: only one place on it would not say which of the two it is
    let block = cuboid([0.0; 3], [10.0; 3]);
    for first in 0..12 {
        let mut post = reversed(&cuboid([2.0, 2.0, 8.0], [8.0, 8.0, 12.0]));
        post.triangles.rotate_left(first);
        let (made, report) = repair(&heap(&[block.clone(), post]), &Repair::default()).unwrap();
        assert_eq!(report.turned, 12);
        close(&made, 1000.0 + 36.0 * 2.0);
    }
}

#[test]
fn a_double_triangle_at_an_open_border_leaves_one() {
    let square = |double: [u32; 3]| {
        let points = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]].map(|[x, y]| Vec3::new(x, y, 0.0)).to_vec();
        Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3], double], surfaces: vec![0; 3] }
    };
    let how = Repair { holes: Holes::Leave, ..Repair::default() };
    for double in [[0, 2, 3], [2, 3, 0], [3, 2, 0]] {
        let (made, report) = repair(&square(double), &how).unwrap();
        assert_eq!((made.triangles.len(), report.dropped), (2, 1), "{double:?}");
    }
}

/// A box of 10 mm from six loose sheets of 2 x 2 squares: its corners lie on each other but are not the same points.
fn loose_box() -> Mesh {
    let mut mesh = Mesh::default();
    let sheets = [
        [Vec3::ZERO, Vec3::Y, Vec3::X],
        [Vec3::Z, Vec3::X, Vec3::Y],
        [Vec3::ZERO, Vec3::X, Vec3::Z],
        [Vec3::Y, Vec3::Z, Vec3::X],
        [Vec3::ZERO, Vec3::Z, Vec3::Y],
        [Vec3::X, Vec3::Y, Vec3::Z],
    ];
    for ([from, along, up], surface) in sheets.into_iter().zip(0..) {
        let at = |i: u32, j: u32| from * 10.0 + along * (5.0 * f64::from(i)) + up * (5.0 * f64::from(j));
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let first = mesh.points.len() as u32;
            mesh.points.extend([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
            mesh.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
            mesh.surfaces.extend([surface; 2]);
        }
    }
    mesh
}

#[test]
fn doubled_neighbours_leave_no_hole() {
    // Moved apart by less than the gap, so that the sheets have borders when the doubles are looked for
    let mut open = loose_box();
    for (p, i) in open.points.iter_mut().zip(0..) {
        let middle = [Vec3::new(5.0, 5.0, 0.0), Vec3::new(5.0, 5.0, 10.0), Vec3::new(5.0, 0.0, 5.0)];
        let others = [Vec3::new(5.0, 10.0, 5.0), Vec3::new(0.0, 5.0, 5.0), Vec3::new(10.0, 5.0, 5.0)];
        let middle = [middle, others].concat()[i / 16];
        *p = middle + (*p - middle) * 0.99;
    }
    for start in [loose_box(), open] {
        let how = Repair { gap: 0.3, ..Repair::default() };
        let (clean, report) = repair(&start, &how).unwrap();
        assert!(report.closed.is_empty());
        // One triangle, both of a square and a whole sheet twice; the copies look the same way or the other; a sheet turned
        for doubled in [0..1, 8..10, 10..12, 14..16, 0..8, 0..48] {
            for (copies_turned, sheet_turned) in [(false, false), (true, false), (false, true), (true, true)] {
                let mut mesh = start.clone();
                if sheet_turned {
                    mesh.triangles[8..16].iter_mut().for_each(|t| t.swap(1, 2));
                }
                for t in doubled.clone() {
                    let [a, b, c] = mesh.triangles[t];
                    mesh.triangles.push(if copies_turned { [a, c, b] } else { [b, c, a] });
                    mesh.surfaces.push(mesh.surfaces[t]);
                }
                let what = format!("{doubled:?} {copies_turned} {sheet_turned}");
                if copies_turned && doubled == (0..48) {
                    // Nothing says that a skin is meant: a whole box, and the same one inside out
                    continue;
                }
                let (made, report) = repair(&mesh, &how).unwrap();
                assert!(report.closed.is_empty() && report.dropped == doubled.len(), "{what}: {report:?}");
                let numbers = |mesh: &Mesh| (0..7).map(|s| mesh.surfaces.iter().filter(|n| **n == s).count()).collect();
                let [ours, clean]: [Vec<usize>; 2] = [numbers(&made), numbers(&clean)];
                assert_eq!(ours, clean, "{what}");
            }
        }
    }
}

#[test]
fn a_loose_sheet_with_two_sides_goes() {
    // It lies far from every border, so nothing needs it
    let mut mesh = cube();
    let first = mesh.points.len() as u32;
    mesh.points.extend([Vec3::new(9.0, 0.0, 0.0), Vec3::new(12.0, 0.0, 0.0), Vec3::new(12.0, 3.0, 0.0)]);
    mesh.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 1]]);
    mesh.surfaces.extend([1; 2]);
    let (made, report) = repair(&mesh, &Repair { gap: 0.3, ..Repair::default() }).unwrap();
    assert_eq!((made.triangles.len(), report.dropped, report.closed.len()), (12, 2, 0));
}
