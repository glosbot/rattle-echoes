// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether smooth surfaces cross themselves.

use form::{Cage, crossing};
use num::{Fault, Matrix, Vec3};

fn cube(size: f64, at: Vec3) -> Cage {
    let points = (0..8).map(|i| {
        let half = |bit: usize| if i >> bit & 1 == 1 { size / 2.0 } else { -size / 2.0 };
        at + Vec3::new(half(0), half(1), half(2))
    });
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    Cage::new(points.collect(), faces.iter().map(|f| f.to_vec()).collect()).unwrap()
}

/// A flat strip of n faces of 10 mm, bent by `height` into a shape that the points give.
fn strip(points: &[(f64, f64)]) -> Cage {
    let all = points.iter().flat_map(|&(x, z)| [Vec3::new(x, 0.0, z), Vec3::new(x, 10.0, z)]);
    let faces = (0..points.len() as u32 - 1).map(|i| vec![2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1]);
    Cage::new(all.collect(), faces.collect()).unwrap()
}

fn meets(cage: &Cage) -> bool {
    crossing(cage).unwrap().is_some()
}

#[test]
fn a_cube_and_a_creased_cube_are_clean() {
    let round = cube(10.0, Vec3::ZERO);
    assert!(!meets(&round));
    let mut sharp = round.clone();
    sharp.edges().iter().for_each(|e| {
        sharp.creases.insert(*e, f64::INFINITY);
    });
    assert!(!meets(&sharp));
    let mut half = round.clone();
    half.creases.insert([0, 1], 2.5);
    half.corners.insert(7, f64::INFINITY);
    assert!(!meets(&half));
}

#[test]
fn cubes_apart_and_through_each_other() {
    let at = |x: f64| Cage::together(&[cube(10.0, Vec3::ZERO), cube(10.0, Vec3::new(x, 1.0, 2.0))]);
    assert!(!meets(&at(12.0)));
    let place = crossing(&at(5.0)).unwrap().expect("they overlap");
    // The smooth cube reaches to 5 * 5/9 at most along each axis, so the meeting is inside both boxes
    assert!(place.x > 0.0 && place.x < 5.0 && place.y.abs() < 5.0 && place.z.abs() < 5.0, "{place:?}");
}

#[test]
fn far_from_the_origin_and_tiny() {
    let far = Vec3::new(1e7, -1e7, 1e7);
    let both = |x: f64| Cage::together(&[cube(1.0, far), cube(0.001, far + Vec3::new(x, 0.0, 0.0))]);
    assert!(!meets(&both(1.0)));
    let surface = cube(1.0, far).on_surface().unwrap();
    assert!(surface.iter().all(|p| p.is_finite()));
    // The tiny cube sits across the wall of the large one, where the middle of its face comes to lie
    let fine = cube(1.0, far).refined(1).unwrap();
    let wall = fine
        .on_surface()
        .unwrap()
        .iter()
        .map(|p| *p - far)
        .fold(0.0, |m: f64, p| if p.y.abs() < 1e-6 && p.z.abs() < 1e-6 { m.max(p.x) } else { m });
    assert!(wall > 0.2 && wall < 0.5);
    assert!(meets(&both(wall)));
}

#[test]
fn a_touch_at_one_place_is_found() {
    let mut pair = Cage::together(&[cube(10.0, Vec3::ZERO), cube(10.0, Vec3::new(30.0, 0.0, 0.0))]);
    assert!(!meets(&pair));
    // The same cube twice lies on itself
    pair = Cage::together(&[cube(10.0, Vec3::ZERO), cube(10.0, Vec3::ZERO)]);
    assert!(meets(&pair));
}

#[test]
fn open_strips_that_fold_back_cross() {
    let flat = strip(&[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)]);
    assert!(!meets(&flat));
    let wave = strip(&[(0.0, 0.0), (10.0, 8.0), (20.0, -8.0), (30.0, 0.0)]);
    assert!(!meets(&wave));
    // The strip goes on, up and back through its own beginning
    let looped =
        strip(&[(0.0, 0.0), (20.0, 0.0), (40.0, 0.0), (40.0, 20.0), (20.0, 20.0), (20.0, -20.0), (20.0, -40.0)]);
    let place = crossing(&looped).unwrap().expect("it goes through itself");
    assert!(place.z.abs() < 3.0, "{place:?}");
}

#[test]
fn a_cage_pushed_through_itself() {
    let mut cage = cube(10.0, Vec3::ZERO).refined(1).unwrap();
    assert!(!meets(&cage));
    // The point in the middle of one face goes far through the face opposite
    let top = (0..cage.points.len())
        .max_by(|a, b| {
            let height = |i: usize| cage.points[i].z - cage.points[i].x.abs() - cage.points[i].y.abs();
            height(*a).total_cmp(&height(*b))
        })
        .unwrap();
    cage.points[top].z = -40.0;
    assert!(meets(&cage));
}

#[test]
fn moved_and_mirrored_cages_stay_clean() {
    let cage = cube(10.0, Vec3::new(3.0, 4.0, 5.0));
    let mirror = Matrix { x: -Vec3::X, y: Vec3::Y * 2.0, z: Vec3::Z * 3.0, origin: Vec3::X };
    assert!(!meets(&cage.moved(&mirror)));
}

#[test]
fn what_is_no_cage_is_refused() {
    assert_eq!(crossing(&Cage::default()).unwrap_err().fault, Fault::Refused);
    let mut cage = cube(1.0, Vec3::ZERO);
    cage.points[0].x = f64::NAN;
    assert_eq!(crossing(&cage).unwrap_err().fault, Fault::Refused);
    cage = cube(1.0, Vec3::ZERO);
    cage.faces[0][0] = 99;
    assert_eq!(crossing(&cage).unwrap_err().fault, Fault::Refused);
}
