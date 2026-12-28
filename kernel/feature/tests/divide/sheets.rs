// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies with each other and with solids, and parts to choose from.

use crate::*;
use body::partition::{Choice, common_sheet, crossings, cut_sheet, divide, join_sheets, select};
use feature::sphere;

#[test]
fn two_walls_that_cross_and_that_overlap() {
    let mut shapes = Shapes::default();
    let a = wall(&mut shapes, path(&[(-10.0, 0.0), (10.0, 0.0)]), 0.0, 5.0);
    let b = wall(&mut shapes, path(&[(0.0, -10.0), (0.0, 10.0)]), 0.0, 5.0);
    let parts = divide(&mut shapes, &[&a, &b]).unwrap();
    assert!(parts.solids.is_empty());
    let areas: Vec<f64> = parts.sheets.iter().map(|part| area(&shapes, &part.body)).collect();
    same(&areas, &[50.0; 4]);
    let lines = crossings(&shapes, &a, &b).unwrap();
    same(&lines.iter().map(Segment::length).collect::<Vec<_>>(), &[5.0]);
    let c = wall(&mut shapes, path(&[(4.0, 0.0), (20.0, 0.0)]), 1.0, 3.0);
    let common = common_sheet(&mut shapes, &a, &c).unwrap();
    same(&common.iter().map(|b| area(&shapes, b)).collect::<Vec<_>>(), &[12.0]);
    let joined = join_sheets(&mut shapes, &[&a, &c]).unwrap();
    same(&joined.iter().map(|b| area(&shapes, b)).collect::<Vec<_>>(), &[120.0]);
    let left = cut_sheet(&mut shapes, &a, &[&c]).unwrap();
    same(&left.iter().map(|b| area(&shapes, b)).collect::<Vec<_>>(), &[88.0]);
}

#[test]
fn a_plate_with_a_ball() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes, at(0.0, 0.0, 3.0), 10.0);
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let inside = common_sheet(&mut shapes, &sheet, &ball).unwrap();
    same(&[area(&shapes, &inside[0])], &[PI * 16.0]);
    let left = cut_sheet(&mut shapes, &sheet, &[&ball]).unwrap();
    same(&[area(&shapes, &left[0])], &[400.0 - PI * 16.0]);
    let lines = crossings(&shapes, &sheet, &ball).unwrap();
    same(&[lines.iter().map(Segment::length).sum()], &[8.0 * PI]);
    let parts = divide(&mut shapes, &[&sheet, &ball]).unwrap();
    let cap = PI * 4.0 * (15.0 - 2.0) / 3.0;
    let whole = 4.0 / 3.0 * PI * 125.0;
    let mut sizes: Vec<f64> = parts.solids.iter().map(|part| volume(&shapes, &part.body)).collect();
    sizes.sort_by(f64::total_cmp);
    same(&sizes, &[cap, whole - cap]);
    assert_eq!(parts.sheets.len(), 2);
}

#[test]
fn two_materials_keep_the_wall_between_them() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [0.0; 3], [10.0; 3]);
    let b = block(&mut shapes, [5.0, 0.0, 0.0], [10.0; 3]);
    let choose = |take: &[u32], avoid: &[u32]| Choice { take: take.to_vec(), avoid: avoid.to_vec() };
    let made = select(&shapes, &[&a, &b], &[vec![choose(&[0], &[])], vec![choose(&[1], &[0])]]).unwrap();
    same(&[volume(&shapes, &made[0]), volume(&shapes, &made[1])], &[1000.0, 500.0]);
    // One of two materials that both want the same part
    assert!(select(&shapes, &[&a, &b], &[vec![choose(&[0], &[])], vec![choose(&[1], &[])]]).is_err());
    // Exactly one of the two (exclusive or), as one body without a wall
    let one = select(&shapes, &[&a, &b], &[vec![choose(&[0], &[1]), choose(&[1], &[0])]]).unwrap();
    same(&[volume(&shapes, &one[0])], &[1000.0]);
    let all = select(&shapes, &[&a, &b], &[vec![choose(&[], &[])]]).unwrap();
    same(&[volume(&shapes, &all[0]), area(&shapes, &all[0])], &[1500.0, 800.0]);
    assert_eq!(topology(&shapes, &all[0]).unwrap().faces.len(), 6);
}
