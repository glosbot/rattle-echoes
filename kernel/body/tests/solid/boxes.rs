// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::shapes::{area, cube, cut, cylinder, extent, intersect, join, join_all, prism, surfaces, v, volume};
use body::Mesh;
use body::solid::pieces;

fn is(value: f64, wanted: f64) {
    assert!((value - wanted).abs() < 1e-9 * (1.0 + wanted.abs()), "{value} instead of {wanted}");
}

/// Volume, area, triangles and bodies.
fn has(mesh: &Mesh, wanted: (f64, f64), triangles: usize, bodies: usize) {
    assert_eq!(mesh.check(), Ok(()));
    is(volume(mesh), wanted.0);
    is(area(mesh), wanted.1);
    assert_eq!((mesh.triangles.len(), pieces(mesh).unwrap().len()), (triangles, bodies));
}

#[test]
fn two_boxes_that_overlap_in_a_corner() {
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0);
    let b = cube([5.0, 6.0, 7.0], [15.0, 16.0, 17.0], 10);
    has(&join(&a, &b).unwrap(), (2000.0 - 60.0, 1200.0 - 2.0 * (20.0 + 15.0 + 12.0)), 36, 1);
    has(&cut(&a, &[&b]).unwrap(), (1000.0 - 60.0, 600.0), 24, 1);
    has(&intersect(&a, &b).unwrap(), (60.0, 94.0), 12, 1);
    assert_eq!(surfaces(&cut(&a, &[&b]).unwrap()), [0, 1, 2, 3, 4, 5, 10, 12, 15]);
}

#[test]
fn two_boxes_that_share_a_face_become_one() {
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0);
    let b = cube([10.0, 0.0, 0.0], [15.0, 10.0, 10.0], 0);
    let both = join(&a, &b).unwrap();
    // Four sides have the same surface in both bodies and become one area each.
    has(&both, (1500.0, 800.0), 12, 1);
    assert_eq!(both.points.len(), 8);
    has(&cut(&a, &[&b]).unwrap(), (1000.0, 600.0), 12, 1);
    assert_eq!(intersect(&a, &b).unwrap(), Mesh::default());
    let small = cube([10.0, 2.0, 3.0], [12.0, 5.0, 7.0], 10);
    has(&join(&a, &small).unwrap(), (1024.0, 600.0 + 28.0), 28, 1);
    has(&join(&small, &a).unwrap(), (1024.0, 600.0 + 28.0), 28, 1);
}

#[test]
fn a_tool_that_ends_in_the_face_leaves_no_skin() {
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0);
    let through = cube([2.0, 3.0, 0.0], [5.0, 7.0, 10.0], 10);
    has(&cut(&a, &[&through]).unwrap(), (1000.0 - 120.0, 600.0 - 24.0 + 140.0), 32, 1);
    let pocket = cube([2.0, 3.0, 5.0], [5.0, 7.0, 10.0], 10);
    has(&cut(&a, &[&pocket]).unwrap(), (1000.0 - 60.0, 600.0 + 70.0), 28, 1);
    let corner = cube([0.0, 0.0, 0.0], [5.0, 5.0, 10.0], 10);
    has(&cut(&a, &[&corner]).unwrap(), (750.0, 2.0 * 75.0 + 400.0), 20, 1);
    let half = cube([0.0, 0.0, 0.0], [5.0, 10.0, 10.0], 10);
    has(&cut(&a, &[&half]).unwrap(), (500.0, 400.0), 12, 1);
    let slot = cube([4.0, 0.0, 0.0], [6.0, 10.0, 10.0], 10);
    has(&cut(&a, &[&slot]).unwrap(), (800.0, 720.0), 24, 2);
}

#[test]
fn a_body_and_itself() {
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0);
    assert_eq!(cut(&a, &[&a]).unwrap(), Mesh::default());
    has(&join(&a, &a).unwrap(), (1000.0, 600.0), 12, 1);
    has(&intersect(&a, &a).unwrap(), (1000.0, 600.0), 12, 1);
}

#[test]
fn bodies_that_share_only_an_edge_or_a_corner_stay_apart() {
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0);
    let edge = cube([10.0, 10.0, 0.0], [20.0, 20.0, 10.0], 10);
    has(&join(&a, &edge).unwrap(), (2000.0, 1200.0), 24, 2);
    let corner = cube([10.0, 10.0, 10.0], [20.0, 20.0, 20.0], 10);
    has(&join(&a, &corner).unwrap(), (2000.0, 1200.0), 24, 2);
    has(&cut(&a, &[&edge, &corner]).unwrap(), (1000.0, 600.0), 12, 1);
}

#[test]
fn parts_that_share_an_edge_and_hang_together_at_both_ends() {
    // Two posts between a floor and a roof touch in the line x = y = 1.
    let floor = cube([0.0, 0.0, 0.0], [2.0, 2.0, 1.0], 0);
    let roof = cube([0.0, 0.0, 2.0], [2.0, 2.0, 3.0], 0);
    let posts = [cube([0.0, 0.0, 1.0], [1.0, 1.0, 2.0], 0), cube([1.0, 1.0, 1.0], [2.0, 2.0, 2.0], 0)];
    let house = join_all(&[&floor, &roof, &posts[0], &posts[1]]).unwrap();
    assert_eq!(house.check(), Ok(()));
    is(volume(&house), 10.0);
    is(area(&house), 2.0 * 16.0 - 4.0 + 8.0);
    // A small box around the line takes everything away that touches there.
    let line = cube([0.5, 0.5, 1.0], [1.5, 1.5, 2.0], 10);
    is(volume(&cut(&house, &[&line]).unwrap()), 9.5);
    has(&join(&house, &cube([0.0, 0.0, 1.0], [2.0, 2.0, 2.0], 0)).unwrap(), (12.0, 32.0), 12, 1);
}

#[test]
fn a_box_inside_a_box() {
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0);
    let b = cube([2.0, 2.0, 2.0], [4.0, 4.0, 4.0], 10);
    let hollow = cut(&a, &[&b]).unwrap();
    has(&hollow, (992.0, 624.0), 24, 1);
    has(&join(&hollow, &b).unwrap(), (1000.0, 600.0), 12, 1);
    has(&join(&a, &b).unwrap(), (1000.0, 600.0), 12, 1);
    has(&intersect(&b, &a).unwrap(), (8.0, 24.0), 12, 1);
    assert_eq!(cut(&b, &[&a]).unwrap(), Mesh::default());
}

#[test]
fn many_tools_at_once() {
    let plate = cube([0.0, 0.0, 0.0], [100.0, 50.0, 5.0], 0);
    let mut holes = Vec::new();
    for i in 0..20 {
        for j in 0..10 {
            holes.push(cylinder(2.5 + 5.0 * i as f64, 2.5 + 5.0 * j as f64, 1.5, 24, -1.0, 6.0, 10));
        }
    }
    let round = 12.0 * 1.5 * 1.5 * (std::f64::consts::TAU / 24.0).sin();
    let sieve = cut(&plate, &holes.iter().collect::<Vec<_>>()).unwrap();
    assert_eq!(sieve.check(), Ok(()));
    is(volume(&sieve), 25000.0 - 200.0 * 5.0 * round);
    // The pins close the holes again and leave nothing behind.
    let pins: Vec<Mesh> = (0..200)
        .map(|i| cylinder(2.5 + 5.0 * (i / 10) as f64, 2.5 + 5.0 * (i % 10) as f64, 1.5, 24, 0.0, 5.0, 0))
        .collect();
    let full = join(&sieve, &join_all(&pins.iter().collect::<Vec<_>>()).unwrap()).unwrap();
    has(&full, (25000.0, 11500.0), 12, 1);
}

#[test]
fn boxes_that_cross_far_from_the_origin() {
    let a = cube([1000.0, 2000.0, 3000.0], [1010.1, 2010.1, 3010.1], 0);
    let b = cube([1003.3, 1999.0, 3003.3], [1006.7, 2011.0, 3006.7], 10);
    has(
        &cut(&a, &[&b]).unwrap(),
        (10.1 * 10.1 * 10.1 - 3.4 * 3.4 * 10.1, 6.0 * 102.01 - 2.0 * 11.56 + 4.0 * 34.34),
        32,
        1,
    );
    assert_eq!(extent(&join(&a, &b).unwrap())[0], v(1000.0, 1999.0, 3000.0));
}

#[test]
fn a_wrong_body_is_an_error_and_becomes_a_case() {
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0);
    let mut open = cube([5.0, 5.0, 5.0], [15.0, 15.0, 15.0], 10);
    open.triangles.pop();
    open.surfaces.pop();
    let fault = join(&a, &open).unwrap_err();
    assert_eq!(fault.to_string(), "join: the second body is open between point 7 and point 4");
    assert!(fault.case().contains("\nsolid b 8 11\nv 5 5 5\n"));
    open.points[3].x = f64::NAN;
    assert_eq!(cut(&open, &[&a]).unwrap_err().to_string(), "cut: the first body: point 3 is not finite");
}

/// Steps that are a little higher than the kernel can tell apart, as they come out of numbers that were rounded twice.
/// Between them walls remain that are thinner than the tolerance: they must not leave two triangles on each other.
#[test]
fn steps_near_the_tolerance_leave_no_skins() {
    // The steps cover less than 100 mm2.
    let near = |mesh: &Mesh, wanted: f64| {
        assert!((volume(mesh) - wanted).abs() < 100.0 * 4e-6, "{} instead of {wanted}", volume(mesh))
    };
    for step in [1.2e-6, 1.88e-6, 2.1e-6, 3e-6] {
        for turn in [0.0, 0.3, 1.0] {
            let post = |x: f64, y: f64, low: f64, high: f64, first: u32| {
                let corner = |i: u32| {
                    let angle = turn + i as f64 * std::f64::consts::FRAC_PI_3;
                    (x + 3.0 * angle.cos(), y + 2.0 * angle.sin())
                };
                prism(&(0..6).map(corner).collect::<Vec<_>>(), low, high, first)
            };
            let floor = cube([-10.0, -10.0, -4.0], [10.0, 10.0, -2.9], 0);
            let posts = [post(-4.0, 0.0, -4.0, -2.9 + step, 10), post(-1.0, 1.0, -4.0, -2.9 + step, 20)];
            let body = join_all(&[&floor, &posts[0], &posts[1]]).unwrap();
            let lid = cube([-6.0, -6.0, -2.9], [0.5, 6.0, 1.0], 30);
            let tools = [post(-2.0, -1.0, -2.9, 2.0, 40), post(3.0, 0.0, -2.9 + step, 2.0, 50), lid];
            for tool in &tools {
                near(&cut(&body, &[tool]).unwrap(), 440.0);
                near(&cut(tool, &[&body]).unwrap(), volume(tool));
            }
            let all = cut(&body, &tools.iter().collect::<Vec<_>>()).unwrap();
            near(&all, 440.0);
            let both = join(&tools[0], &tools[2]).unwrap();
            near(&join_all(&[&all, &tools[0], &tools[2]]).unwrap(), 440.0 + volume(&both));
        }
    }
}

/// A block with a spur too thin to be there: its two sides cancel out. What is left of the longer one still belongs to
/// its own surface, also when the block is a tool, whose faces are turned around in the result.
#[test]
fn a_face_beside_a_spur_without_thickness_keeps_its_surface() {
    let a = cube([-1.0, -1.0, 0.0], [7.0, 4.0, 1.0], 0);
    // Below, from x = 0 to 6, is surface 15; the upper side of the spur, back from 6 to 4, is surface 16.
    let base = [(4.0, 1.5e-6), (4.0, 3.0), (0.0, 3.0), (0.0, 0.0), (6.0, 0.0)];
    let b = prism(&base, -1.0, 2.0, 10);
    let left = cut(&a, &[&b]).unwrap();
    assert!((volume(&left) - 28.0).abs() < 1e-5, "{}", volume(&left));
    assert_eq!(surfaces(&left), [0, 1, 2, 3, 4, 5, 12, 13, 14, 15]);
    let both = intersect(&a, &b).unwrap();
    assert!((volume(&both) - 12.0).abs() < 1e-5, "{}", volume(&both));
    assert_eq!(surfaces(&both), [0, 1, 12, 13, 14, 15]);
}
