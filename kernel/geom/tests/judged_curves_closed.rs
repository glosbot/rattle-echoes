// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closed splines through points, with and without directions, against `cases/judged/curves_closed.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{points, told, vec};
use geom::{Curve, Segment, Spline};
use num::Vec3;

fn built(case: &judged::Case) -> num::Result<Spline> {
    let through = points(case, "points");
    // A row [1, x, y, z] is a direction, [0, 0, 0, 0] none
    let ways: Vec<Option<Vec3>> =
        case.rows("dirs").iter().map(|row| (row[0] == 1.0).then(|| vec([row[1], row[2], row[3]]))).collect();
    match case.word("what") {
        "with" => Spline::through_with(&through, case.number("closed") == 1.0, &ways),
        "at" => Spline::through_at(&through, &case.list("places"), &ways),
        other => panic!("{other}"),
    }
}

#[test]
fn curves_closed() {
    judged::compare("curves_closed", |case| {
        let spline = built(case)?;
        let (start, end) = spline.domain();
        told(&Segment { curve: Curve::Spline(spline.into()), start, end }, 5)
    });
}

// OpenCascade makes a closed curve of two points, a straight way there and back. We refuse it: a closed spline needs
// three points. So this is no case of the judges.
#[test]
fn two_points_close_no_curve() {
    let two = [Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0)];
    assert!(Spline::through_with(&two, true, &[None, None]).is_err());
    assert!(Spline::through_with(&two, true, &[Some(Vec3::new(0.0, 1.0, 0.0)), None]).is_err());
}

// OpenCascade takes points that are closer than the 1e-7 mm it was given for one point and refuses them. We refuse only
// below 1e-9 mm; without a direction the curve through them is still found.
#[test]
fn a_hundred_millionth_apart() {
    let near = [Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.000_000_01, 0.0, 0.0), Vec3::new(20.0, 8.0, 0.0)];
    for closed in [false, true] {
        let curve = Spline::through_with(&near, closed, &[None; 4]).unwrap();
        assert!((curve.point(10.0) - near[1]).length() < 1e-9);
    }
}

#[test]
fn counts_that_do_not_fit() {
    let three = [Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), Vec3::new(4.0, 7.0, 0.0)];
    assert!(Spline::through_with(&three, true, &[None; 2]).is_err());
    assert!(Spline::through_at(&three, &[0.0, 1.0], &[None; 3]).is_err());
    assert!(Spline::through_at(&three, &[0.0, 1.0, 2.0, 3.0, 4.0], &[None; 3]).is_err());
}
