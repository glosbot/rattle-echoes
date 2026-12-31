// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Changes of curves: trim, extend, break, join, round, bevel, move, copy, patterns.

use crate::{BAD, square, untouched, v};
use num::{Matrix, Vec3};
use sketch::edit::*;
use sketch::round_corner;
use sketch::solver::Entity;

const FIRST: &[Entity] = &[Entity::Curve(0)];

fn corner() -> [(u32, Vec3); 2] {
    [(0, v(5.0, 0.0, 0.0)), (1, v(10.0, 4.0, 0.0))]
}

fn row(count: u32, spacing: f64) -> Row {
    Row { direction: Vec3::X, count, spacing, symmetric: false }
}

#[test]
fn table() {
    let [a, b] = corner();
    for bad in BAD {
        let p = v(bad, 3.0, 0.0);
        untouched("trim", "number", |d| trim(d, 0, p));
        untouched("split", "number", |d| split(d, 0, p));
        untouched("extend", "number", |d| extend(d, 0, p));
        untouched("extend to", "number", |d| extend_to(d, 0, p));
        untouched("round radius", "radius", |d| round_corner(d, a, b, bad));
        untouched("round place", "number", |d| round_corner(d, (0, p), b, 1.0));
        untouched("round place of the second", "number", |d| round_corner(d, a, (1, p), 1.0));
        untouched("bevel size", "bevel", |d| bevel_corner(d, a, b, Bevel::Distances(bad, 1.0)));
        untouched("bevel second size", "bevel", |d| bevel_corner(d, a, b, Bevel::Angle(1.0, bad)));
        untouched("bevel place", "number", |d| bevel_corner(d, (0, p), b, Bevel::Distances(1.0, 1.0)));
        untouched("copy far", "", |d| copy(d, FIRST, &Matrix { origin: p, ..Matrix::IDENTITY }));
        untouched("copy stretched", "", |d| copy(d, FIRST, &scaling(v(1.0, 1.0, 0.0), [bad, 1.0])));
        untouched("place far", "", |d| place(d, FIRST, &Matrix { origin: p, ..Matrix::IDENTITY }));
        untouched("place stretched", "", |d| place(d, FIRST, &scaling(v(1.0, 1.0, 0.0), [bad, 2.0])));
        untouched("shift", "", |d| d.shift(FIRST, &Matrix { origin: p, ..Matrix::IDENTITY }));
        untouched("row spacing", "", |d| pattern_rows(d, FIRST, &row(3, bad), None, &[]));
        untouched("pattern angle", "", |d| pattern_around(d, FIRST, 0, 3, bad, false, &[]));
    }
    untouched("turn by none", "", |d| copy(d, FIRST, &turning(Vec3::ZERO, f64::NAN)));
    untouched("trim no curve", "99", |d| trim(d, 99, Vec3::ZERO));
    untouched("break no curve", "99", |d| break_up(d, 99));
    untouched("split at its end", "end", |d| split(d, 0, Vec3::ZERO));
    untouched("extend no curve", "99", |d| extend(d, 99, Vec3::ZERO));
    untouched("join itself", "itself", |d| join(d, 0, 0));
    untouched("join no curve", "99", |d| join(d, 0, 99));
    untouched("round one curve", "different", |d| round_corner(d, a, a, 1.0));
    untouched("round radius 0", "radius", |d| round_corner(d, a, b, 0.0));
    untouched("round too large", "needs", |d| round_corner(d, a, b, 100.0));
    untouched("round no curve", "99", |d| round_corner(d, (99, a.1), b, 1.0));
    untouched("bevel one curve", "different", |d| bevel_corner(d, a, a, Bevel::Distances(1.0, 1.0)));
    untouched("bevel no curve", "99", |d| bevel_corner(d, (99, a.1), b, Bevel::Distances(1.0, 1.0)));
    untouched("copy no curve", "99", |d| copy(d, &[Entity::Curve(99)], &Matrix::IDENTITY));
    untouched("copy no point", "Point", |d| copy(d, &[Entity::Point(usize::MAX)], &Matrix::IDENTITY));
    untouched("place no curve", "99", |d| place(d, &[Entity::Curve(99)], &Matrix::IDENTITY));
    untouched("copy out of the plane", "plane", |d| copy(d, FIRST, &Matrix { x: Vec3::Z, ..Matrix::IDENTITY }));
    untouched("mirror at no line", "99", |d| mirror(d, FIRST, 99));
    untouched("mirror itself", "itself", |d| mirror(d, FIRST, 0));
    untouched("row of nothing", "", |d| pattern_rows(d, FIRST, &row(0, 2.0), None, &[]));
    untouched("row in one place", "one place", |d| pattern_rows(d, FIRST, &row(3, 0.0), None, &[]));
    untouched("row without end", "100000", |d| pattern_rows(d, FIRST, &row(u32::MAX, 1.0), None, &[]));
    untouched("leave out what is not there", "no copy", |d| pattern_rows(d, FIRST, &row(3, 2.0), None, &[[7, 0]]));
    untouched("around no point", "99", |d| pattern_around(d, FIRST, 99, 3, 1.0, false, &[]));
    untouched("around by nothing", "angle", |d| pattern_around(d, FIRST, 0, 3, 0.0, false, &[]));
    untouched("shift no curve", "99", |d| d.shift(&[Entity::Curve(99)], &Matrix::IDENTITY));
    untouched("erase no curve", "99", |d| d.erase(Entity::Curve(99), &[]));
    untouched("erase a used point", "hangs", |d| d.erase(Entity::Point(0), &[]));
    assert!(ends_of_curve(&square(), 99).is_err());
}

/// A long pattern comes to an end in a time that grows with its length, not with its square.
#[test]
fn a_long_row() {
    let mut drawing = square();
    let linked = pattern_rows(&mut drawing, FIRST, &row(5000, 20.0), None, &[]).unwrap();
    assert_eq!(linked.curves().len(), 4999);
    assert_eq!(drawing.curves.len(), 4 + 4999);
}

/// A pattern whose originals are gone says so and changes nothing.
#[test]
fn a_pattern_that_cannot_follow() {
    let mut drawing = square();
    let linked = pattern_rows(&mut drawing, FIRST, &row(3, 20.0), None, &[]).unwrap();
    let mut other = sketch::Drawing::default();
    assert!(linked.follow(&mut other).is_err());
    assert!(linked.constraints(&other).is_err());
    assert!(other == sketch::Drawing::default());
}
