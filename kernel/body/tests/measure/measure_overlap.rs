// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::shapes::*;
use body::Mesh;
use body::measure::{Overlap, Tree};
use num::{Error, Matrix, Vec3};
use std::convert::Infallible;

/// What two boxes along the axes share. `body::intersect` has tests of its own.
fn stand_in_for_boxes(a: &Tree, b: &Tree) -> Result<Mesh, Infallible> {
    let (a, b) = (a.bounds(), b.bounds());
    let min = v(a.min.x.max(b.min.x), a.min.y.max(b.min.y), a.min.z.max(b.min.z));
    let max = v(a.max.x.min(b.max.x), a.max.y.min(b.max.y), a.max.z.min(b.max.z));
    let some = min.x < max.x && min.y < max.y && min.z < max.z;
    Ok(if some { block(min, max) } else { Mesh::default() })
}

fn of_boxes(min: Vec3, max: Vec3) -> Overlap {
    let one = Tree::new(&block(v(0.0, 0.0, 0.0), v(10.0, 10.0, 10.0))).unwrap();
    let two = Tree::new(&block(min, max)).unwrap();
    one.overlap(&two, || stand_in_for_boxes(&one, &two)).unwrap()
}

fn volume(overlap: &Overlap) -> f64 {
    match overlap {
        Overlap::Common { volume, .. } => *volume,
        _ => panic!("{overlap:?}"),
    }
}

#[test]
fn boxes_that_overlap_touch_or_are_apart() {
    assert_eq!(volume(&of_boxes(v(8.0, 7.0, 6.0), v(20.0, 20.0, 20.0))), 2.0 * 3.0 * 4.0);
    assert_eq!(volume(&of_boxes(v(0.0, 0.0, 0.0), v(10.0, 10.0, 10.0))), 1000.0);
    assert_eq!(volume(&of_boxes(v(2.0, 2.0, 2.0), v(3.0, 3.0, 3.0))), 1.0);
    assert_eq!(of_boxes(v(10.0, 0.0, 0.0), v(20.0, 10.0, 10.0)), Overlap::Touching);
    assert_eq!(of_boxes(v(10.0, 10.0, 10.0), v(20.0, 20.0, 20.0)), Overlap::Touching);
    assert_eq!(of_boxes(v(10.0 + 1e-7, 0.0, 0.0), v(20.0, 10.0, 10.0)), Overlap::Touching);
    assert_eq!(of_boxes(v(10.0 + 1e-5, 0.0, 0.0), v(20.0, 10.0, 10.0)), Overlap::Apart);
    // One lies 1e-7 mm deep in the other: that is contact, however large the face.
    assert_eq!(of_boxes(v(10.0 - 1e-7, 0.0, 0.0), v(20.0, 10.0, 10.0)), Overlap::Touching);
    assert!((volume(&of_boxes(v(10.0 - 1e-4, 0.0, 0.0), v(20.0, 10.0, 10.0))) - 1e-2).abs() < 1e-12);
}

#[test]
fn nothing_is_cut_for_bodies_that_are_apart() {
    // Their boxes overlap, but the bar stands in the hole.
    let hole = Tree::new(&drilled(5.0, 2.0, 8, 0.0, 4.0)).unwrap();
    let pin = Tree::new(&bar(1.9, 32, -1.0, 5.0)).unwrap();
    let never = || -> Result<Mesh, Infallible> { panic!("asked for the common solid") };
    assert_eq!(hole.overlap(&pin, never), Ok(Overlap::Apart));
}

#[test]
fn a_real_overlap_beside_a_large_film() {
    // What two faces on each other can leave behind: a film of 1000 x 1000 mm that is 1e-9 mm thick, and a small lump.
    let film = block(v(0.0, 0.0, 0.0), v(1000.0, 1000.0, 1e-9));
    let lump = block(v(0.0, 0.0, 5.0), v(0.1, 0.1, 5.1));
    let one = Tree::new(&block(v(0.0, 0.0, -1.0), v(1000.0, 1000.0, 10.0))).unwrap();
    let find = |common: Mesh| one.overlap(&one, || Ok::<Mesh, Infallible>(common)).unwrap();
    assert_eq!(find(film.clone()), Overlap::Touching);
    assert!((volume(&find(together(&[film, lump]))) - 2e-3).abs() < 1e-12);
}

#[test]
fn faults_are_passed_on() {
    let mesh = block(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0));
    let mut sheet = mesh.clone();
    sheet.triangles.pop();
    sheet.surfaces.pop();
    let (closed, open) = (Tree::new(&mesh).unwrap(), Tree::new(&sheet).unwrap());
    let good = || Ok::<Mesh, &str>(mesh.clone());
    let no_volume = Error::refused("a surface body has no volume to overlap with");
    assert_eq!(closed.overlap(&open, good), Err(no_volume.clone()));
    assert_eq!(open.overlap(&closed, good), Err(no_volume));
    let failed = Error::broken("what the two bodies share could not be computed: no");
    assert_eq!(closed.overlap(&closed, || Err("no")), Err(failed));
    let broken = closed.overlap(&closed, || Ok::<Mesh, &str>(sheet.clone())).unwrap_err();
    assert!(broken.text.contains("the solid is open at the edge"), "{broken:?}");
}

#[test]
fn turned_and_far_away() {
    let by = Matrix { origin: v(2e3, 1e3, -500.0), ..turn(v(1.0, 1.0, 0.2), 0.9) };
    let at = |min: Vec3, max: Vec3| Tree::new(&moved(block(min, max), &by)).unwrap();
    let one = at(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0));
    let common = || Ok::<Mesh, Infallible>(moved(block(v(0.5, 0.0, 0.0), v(1.0, 1.0, 1.0)), &by));
    let overlap = one.overlap(&at(v(0.5, 0.0, 0.0), v(3.0, 1.0, 1.0)), common).unwrap();
    assert!((volume(&overlap) - 0.5).abs() < 1e-11);
    let nothing = || Ok::<Mesh, Infallible>(Mesh::default());
    assert_eq!(one.overlap(&at(v(1.0, 0.0, 0.0), v(3.0, 1.0, 1.0)), nothing), Ok(Overlap::Touching));
    assert_eq!(one.overlap(&at(v(1.01, 0.0, 0.0), v(3.0, 1.0, 1.0)), nothing), Ok(Overlap::Apart));
}
