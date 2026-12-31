// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `Cage` itself: `new`, `check` and its methods.

use crate::bad::*;
use crate::table::{Row, run};
use form::{Cage, edge};
use num::{Matrix, Vec3};

#[test]
fn what_is_no_cage_is_refused() {
    let rows: &[Row] = &[
        ("new empty", || done(Cage::new(vec![], vec![])), "without faces"),
        ("new two corners", || done(Cage::new(vec![v(0.0, 0.0, 0.0); 2], vec![vec![0, 1]])), "fewer than three"),
        ("check no corners", || no_corners().check(), "fewer than three"),
        ("check missing point", || missing_point().check(), "not there"),
        ("check same corner twice", || raw(plate().points, vec![vec![0, 1, 1, 4]]).check(), "twice"),
        ("check edge with three faces", || three_faces_on_an_edge().check(), "same way"),
        ("check NaN", || not_a_number().check(), "not finite"),
        ("check huge", || huge().check(), "too far"),
        ("check unused point", || raw(plate().points, vec![vec![0, 1, 5, 4]]).check(), "no face"),
        (
            "check crease that is not there",
            || {
                let mut cage = cube();
                cage.creases.insert([NO - 1, NO], 1.0);
                cage.check()
            },
            "not in the cage",
        ),
        (
            "check sharpness NaN",
            || {
                let mut cage = cube();
                let e = cage.edges()[0];
                cage.creases.insert(e, NAN);
                cage.check()
            },
            "sharpness",
        ),
        (
            "check corner that is not there",
            || {
                let mut cage = cube();
                cage.corners.insert(NO, 1.0);
                cage.check()
            },
            "not in the cage",
        ),
        ("crossing", || done(form::crossing(&missing_point())), "not there"),
    ];
    run(rows);
}

/// The methods without a `Result` give something harmless on a broken cage.
#[test]
fn the_plain_methods_do_not_end_on_a_broken_cage() {
    for cage in [empty(), no_corners(), missing_point(), three_faces_on_an_edge(), huge(), not_a_number()] {
        cage.edges();
        cage.is_closed();
        cage.rims();
        let _ = cage.moved(&Matrix::IDENTITY);
        let _ = cage.clone().reversed();
        let _ = Cage::together(&[cage.clone(), cube(), cage.clone()]);
        for face in [0, 1, NO] {
            cage.middle(face);
            cage.normal(face);
        }
    }
    assert_eq!(cube().middle(NO), Vec3::ZERO);
    assert_eq!(cube().normal(NO), None);
    assert_eq!(missing_point().normal(0), None);
    assert_eq!(no_corners().normal(0), None);
    assert_eq!(edge(NO, 1), [1, NO]);
    assert!(Cage::together(&[missing_point(), missing_point()]).check().is_err());
}
