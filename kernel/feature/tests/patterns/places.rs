// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::{near, v};
use feature::{
    Axis, Change, Row, circle, circle_level, combined, grid, onto_frames, onto_points, screw, varied, without,
};
use geom::Frame;
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const Z: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

fn row(direction: Vec3, count: u32, spacing: f64) -> Row {
    Row { direction, count, spacing, symmetric: false }
}

fn same(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-12, "{a:?} is not {b:?}");
}

#[test]
fn rows_by_their_whole_length_and_in_three_directions() {
    let over = Row::over(Vec3::X * 3.0, 5, 60.0, false).unwrap();
    assert_eq!(over.spacing, 15.0);
    assert_eq!(Row::over(Vec3::X, 1, 60.0, false).unwrap_err().fault, Fault::Argument);
    let all = grid(&[row(Vec3::X, 2, 10.0), row(Vec3::Y, 3, 5.0), row(Vec3::Z, 2, -1.0)]).unwrap();
    assert_eq!(all.len(), 12);
    let numbers: Vec<Vec3> = [0, 1, 2, 6, 11].iter().map(|i| all[*i].origin).collect();
    let by_hand = [[0.0; 3], [0.0, 0.0, -1.0], [0.0, 5.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, -1.0]];
    assert_eq!(numbers, by_hand.map(|[x, y, z]| Vec3::new(x, y, z)));
    assert_eq!(grid(&[]).unwrap(), [Matrix::IDENTITY]);
}

#[test]
fn copies_around_an_axis_that_keep_their_direction() {
    let all = circle_level(&Axis { origin: v(1.0, 1.0), ..Z }, v(4.0, 1.0), 4, TAU, false).unwrap();
    let by_hand = [v(0.0, 0.0), v(-3.0, 3.0), v(-6.0, 0.0), v(-3.0, -3.0)];
    for (place, by_hand) in all.iter().zip(by_hand) {
        assert_eq!(Matrix { origin: Vec3::ZERO, ..*place }, Matrix::IDENTITY);
        same(place.origin, by_hand);
    }
    assert_eq!(circle_level(&Z, Vec3::Z * 5.0, 4, TAU, false).unwrap_err().fault, Fault::Refused);
}

#[test]
fn a_staircase_goes_around_more_than_once() {
    let all = screw(&Z, 9, FRAC_PI_2, 2.0, false).unwrap();
    same(all[5].point(v(10.0, 0.0)), Vec3::new(0.0, 10.0, 10.0));
    same(all[8].point(v(10.0, 0.0)), Vec3::new(10.0, 0.0, 16.0));
    assert!(screw(&Z, 3, 1.0, 0.0, false).is_err());
    let both = screw(&Z, 3, FRAC_PI_2, 2.0, true).unwrap();
    same(both[1].point(v(10.0, 0.0)), Vec3::new(0.0, -10.0, -2.0));
}

#[test]
fn points_and_frames() {
    let points = [v(5.0, 5.0), v(9.0, 5.0), Vec3::new(5.0, 5.0, 8.0)];
    let all = onto_points(points[0], &points).unwrap();
    assert_eq!(all.iter().map(|m| m.origin).collect::<Vec<_>>(), [Vec3::ZERO, v(4.0, 0.0), Vec3::Z * 8.0]);
    let twice = onto_points(Vec3::ZERO, &[points[1], points[0], points[1]]).unwrap_err();
    assert!(twice.text.contains("9 5 0"), "{twice}");

    let from = Frame { origin: v(1.0, 2.0), ..Frame::WORLD };
    let to = Frame { origin: Vec3::new(7.0, 7.0, 7.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let all = onto_frames(&from, &[from, to]).unwrap();
    assert_eq!(all.len(), 2);
    let p = Vec3::new(0.3, 0.4, 0.5);
    same(all[1].point(from.point(p)), to.point(p));
    // A left-handed frame would turn the copy inside out.
    assert!(onto_frames(&from, &[Frame { z: -to.z, ..to }]).is_err());
}

#[test]
fn a_pattern_of_a_pattern() {
    let rows = grid(&[row(Vec3::X, 2, 100.0)]).unwrap();
    let ring = circle(&Z, 4, TAU, false).unwrap();
    let all = combined(&rows, &ring).unwrap();
    assert_eq!((all.len(), all[0]), (8, Matrix::IDENTITY));
    same(all[5].point(v(10.0, 0.0)), v(100.0, 10.0));
    let error =
        combined(&grid(&[row(Vec3::X, 3, 5.0)]).unwrap(), &grid(&[row(Vec3::X, 2, 10.0)]).unwrap()).unwrap_err();
    assert!(error.text.contains("copy 4"), "{error}");
}

#[test]
fn left_out_and_varied() {
    let all = grid(&[row(Vec3::X, 5, 10.0)]).unwrap();
    let some = without(&all, &[3, 1, 3]).unwrap();
    assert_eq!(some.iter().map(|m| m.origin.x).collect::<Vec<_>>(), [0.0, 20.0, 40.0]);
    assert_eq!(without(&all, &[5]).unwrap_err().fault, Fault::Argument);
    assert_eq!(without(&all, &[0]).unwrap_err().fault, Fault::Refused);

    let change = Change { centre: v(1.0, 0.0), growth: 0.5, axis: Vec3::Z, angle: FRAC_PI_2 };
    let varied = varied(&all, &change);
    let varied = varied.unwrap();
    assert_eq!(varied[0], Matrix::IDENTITY);
    // Twice as large, turned by half a turn, 20 mm on.
    same(varied[2].point(v(2.0, 0.0)), v(19.0, 0.0));
    near(varied[4].even_scale().unwrap(), 3.0, 1e-12);
    assert!(feature::varied(&all, &Change { growth: -0.25, ..change }).is_err());
    assert!(feature::varied(&all, &Change { angle: PI, axis: Vec3::Z * 2.0, ..change }).is_err());
}
