// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body from a table of heights: its refusals, its floors and many cells.

use body::{Shapes, measure, topology};
use feature::{Floor, Heights, MAX_CELLS, Pixels, heights_facets, heights_smooth, picture_heights};
use num::{Fault, Vec3};

fn table(rows: &[Vec<f64>]) -> Heights<'_> {
    Heights { rows, cell: [1.0, 1.0], floor: Floor::Below(1.0), centred: false }
}

fn refused(table: &Heights) {
    for make in [heights_facets, heights_smooth] {
        let error = make(&mut Shapes::default(), table).unwrap_err();
        assert!(matches!(error.fault, Fault::Refused | Fault::Limit), "{error}");
    }
}

#[test]
fn wrong_tables_are_refused() {
    for rows in [
        vec![],
        vec![vec![1.0, 2.0]],
        vec![vec![1.0], vec![2.0]],
        vec![vec![1.0, 2.0], vec![1.0]],
        vec![vec![1.0, f64::NAN], vec![1.0, 2.0]],
        vec![vec![1.0, f64::INFINITY], vec![1.0, 2.0]],
        vec![vec![1.0, 1e10], vec![1.0, 2.0]],
    ] {
        refused(&table(&rows));
    }
    let rows = vec![vec![1.0, 2.0], vec![3.0, 4.0]];
    for floor in [Floor::Below(0.0), Floor::Below(-1.0), Floor::At(1.0), Floor::At(f64::NAN)] {
        refused(&Heights { floor, ..table(&rows) });
    }
    for cell in [[0.0, 1.0], [1.0, -1.0], [f64::INFINITY, 1.0]] {
        refused(&Heights { cell, ..table(&rows) });
    }
    let side = 2 + (MAX_CELLS as f64).sqrt() as usize;
    let rows = vec![vec![0.0; side]; side];
    assert_eq!(heights_facets(&mut Shapes::default(), &table(&rows)).unwrap_err().fault, Fault::Limit);
}

/// A single high value: the spline through 5, 5, 9, 5, 5 dips to 2.69 between the fives, below a floor at 4.
#[test]
fn a_smooth_top_that_comes_down_to_the_floor_is_refused() {
    let mut rows = vec![vec![5.0; 5]; 5];
    rows[2][2] = 9.0;
    let cell = [4.0, 4.0];
    let at = |floor| Heights { cell, floor: Floor::At(floor), ..table(&rows) };
    assert!(heights_smooth(&mut Shapes::default(), &at(4.0)).is_err());
    assert!(heights_smooth(&mut Shapes::default(), &at(2.7)).is_err());
    let mut shapes = Shapes::default();
    let body = heights_smooth(&mut shapes, &at(2.6)).unwrap();
    assert_eq!(topology(&shapes, &body).unwrap().faces.len(), 6);
}

/// The volume of the faceted body is the sum of the mean heights, for a table with many cells.
#[test]
fn many_cells_have_the_volume_of_their_means() {
    let rows: Vec<Vec<f64>> = (0..151)
        .map(|j| (0..151).map(|i| 3.0 + (f64::from(i) / 9.0).sin() * (f64::from(j) / 7.0).cos()).collect())
        .collect();
    let mut shapes = Shapes::default();
    let table = Heights { floor: Floor::At(0.0), cell: [0.5, 0.5], ..table(&rows) };
    let body = heights_facets(&mut shapes, &table).unwrap();
    let mut volume = 0.0;
    for j in 0..150 {
        for i in 0..150 {
            volume += (rows[j][i] + rows[j][i + 1] + rows[j + 1][i] + rows[j + 1][i + 1]) / 16.0;
        }
    }
    let measured = measure(&shapes, &body).unwrap();
    assert!((measured.volume - volume).abs() < 1e-7 * volume, "{} {volume}", measured.volume);
    assert_eq!(measured.low, Vec3::ZERO);
}

#[test]
fn pictures_are_read_from_the_top_row_down() {
    let grey = [0, 255, 128, 64];
    let rows = picture_heights(2, 2, Pixels::Grey(&grey), 10.0, false).unwrap();
    assert_eq!(rows[1], [0.0, 10.0]);
    assert!((rows[0][0] - 10.0 * 128.0 / 255.0).abs() < 1e-12);
    let shades = picture_heights(2, 2, Pixels::Shade(&[0.0, 1.0, 0.5, 0.25]), 10.0, false).unwrap();
    assert_eq!(shades, [[5.0, 2.5], [0.0, 10.0]]);
    let dots = [[255, 0, 0, 0], [0, 255, 0, 9], [0, 0, 255, 255], [10, 10, 10, 255]];
    let rows = picture_heights(2, 2, Pixels::Dots(&dots), 255.0, false).unwrap();
    assert!((rows[1][0] - 0.2126 * 255.0).abs() < 1e-9 && (rows[1][1] - 0.7152 * 255.0).abs() < 1e-9);
    for wrong in [
        picture_heights(2, 2, Pixels::Grey(&grey[..3]), 1.0, false),
        picture_heights(0, 2, Pixels::Grey(&[]), 1.0, false),
        picture_heights(2, 2, Pixels::Grey(&grey), 0.0, false),
        picture_heights(2, 2, Pixels::Shade(&[0.0, 2.0, 0.0, 0.0]), 1.0, false),
        picture_heights(usize::MAX, 2, Pixels::Grey(&grey), 1.0, false),
    ] {
        assert_eq!(wrong.unwrap_err().fault, Fault::Refused);
    }
}
