// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The same operations for the bodies of a design.

use crate::shapes::{cube, planes, volume};
use body::measure::{Overlap, Tree};
use body::{Body, Mesh, cut, intersect, join, pieces, solid};
use num::Fault;

fn solid_body(mesh: Mesh) -> Body {
    Body { mesh, solid: true }
}

#[test]
fn bodies_are_cut_joined_and_intersected() {
    let a = solid_body(cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0));
    let slot = solid_body(cube([3.0, -1.0, -1.0], [4.0, 11.0, 11.0], 10));
    let shapes = planes(&[&a.mesh, &slot.mesh]);
    let rest = cut(&shapes, &a, &[&slot]).unwrap();
    let parts = pieces(&rest).unwrap();
    // The larger one first, although the smaller one has the first triangles.
    assert_eq!(parts.iter().map(|part| volume(&part.mesh).round()).collect::<Vec<_>>(), [600.0, 300.0]);
    assert!(rest.solid && parts.iter().all(|part| part.solid));
    let taken = intersect(&shapes, &a, &slot).unwrap();
    let whole = join(&shapes, &[&parts[0], &parts[1], &taken]).unwrap();
    assert!((volume(&whole.mesh) - 1000.0).abs() < 1e-9);
    assert_eq!(pieces(&whole).unwrap().len(), 1);
    assert_eq!(pieces(&cut(&shapes, &a, &[&a]).unwrap()).unwrap(), []);
}

#[test]
fn a_surface_body_is_refused() {
    let a = solid_body(cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0));
    let shapes = planes(&[&a.mesh]);
    let sheet = Body { solid: false, ..a.clone() };
    let errors = [
        cut(&shapes, &sheet, &[&a]),
        cut(&shapes, &a, &[&a, &sheet]),
        join(&shapes, &[&a, &sheet]),
        intersect(&shapes, &a, &sheet),
    ]
    .map(|result| result.unwrap_err());
    assert!(errors.iter().all(|error| error.fault == Fault::Refused));
    assert_eq!(
        errors.map(|error| error.text),
        [
            "cut: the target is a surface body, not a solid",
            "cut: tool 2 is a surface body, not a solid",
            "join: body 2 is a surface body, not a solid",
            "intersect: the second body is a surface body, not a solid",
        ]
    );
}

#[test]
fn a_body_that_is_not_closed_is_our_fault() {
    let a = solid_body(cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0));
    let shapes = planes(&[&a.mesh]);
    let mut open = a.clone();
    open.mesh.triangles.pop();
    open.mesh.surfaces.pop();
    let error = join(&shapes, &[&a, &open]).unwrap_err();
    assert_eq!(error.fault, Fault::Broken);
    assert_eq!(
        error.text,
        "join: the second body is open between point 7 and point 4. \
         The bodies: 12 triangles in 10.000 x 10.000 x 10.000 mm; 11 triangles in 10.000 x 10.000 x 10.000 mm"
    );
    let case = error.case.expect("the bodies");
    assert!(case.starts_with("case join\nwhy the second body is open") && case.contains("solid b 8 11\nv 0 0 0\n"));
}

#[test]
fn measuring_gets_the_common_part_from_here() {
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], 0);
    let overlap = |b: &Mesh| {
        let [first, second] = [&a, b].map(|mesh| Tree::new(mesh).unwrap());
        first.overlap(&second, || solid::intersect(&[], &a, b)).unwrap()
    };
    match overlap(&cube([9.0, 8.0, 7.0], [20.0, 20.0, 20.0], 10)) {
        Overlap::Common { volume, .. } => assert!((volume - 6.0).abs() < 1e-9),
        other => panic!("{other:?}"),
    }
    assert_eq!(overlap(&cube([10.0, 0.0, 0.0], [20.0, 10.0, 10.0], 10)), Overlap::Touching);
    assert_eq!(overlap(&cube([11.0, 0.0, 0.0], [20.0, 10.0, 10.0], 10)), Overlap::Apart);
}
