// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closed spaces between surfaces, planes and solids.

use crate::*;
use feature::{Wall, spaces, sphere};

/// Planes square to an axis, looking along it.
fn across(axis: usize, height: f64) -> Frame {
    let ways = [Vec3::X, Vec3::Y, Vec3::Z];
    let (z, x, y) = (ways[axis], ways[(axis + 1) % 3], ways[(axis + 2) % 3]);
    Frame { origin: z * height, x, y, z }
}

#[test]
fn six_planes_and_one_more() {
    let mut shapes = Shapes::default();
    let planes: Vec<Frame> =
        [(0, 0.0), (0, 3.0), (1, 0.0), (1, 4.0), (2, 0.0), (2, 5.0), (2, 1.0)].map(|(a, h)| across(a, h)).to_vec();
    let walls: Vec<Wall> = planes.iter().map(Wall::Plane).collect();
    let made = spaces(&mut shapes, &walls).unwrap();
    let mut sizes: Vec<f64> = made.all(&shapes).unwrap().iter().map(|s| volume(&shapes, &s.body)).collect();
    sizes.sort_by(f64::total_cmp);
    same(&sizes, &[12.0, 48.0]);
    let whole = made.filled(&shapes, &[0, 1]).unwrap();
    same(&[volume(&shapes, &whole)], &[60.0]);
    assert_eq!(topology(&shapes, &whole).unwrap().faces.len(), 6);
    let number = made.around(&shapes, Vec3::new(1.0, 1.0, 0.5)).unwrap().unwrap();
    same(&[volume(&shapes, &made.filled(&shapes, &[number]).unwrap())], &[12.0]);
    assert_eq!(made.around(&shapes, Vec3::new(9.0, 1.0, 0.5)).unwrap(), None);
    // Open on top
    assert_eq!(spaces(&mut shapes, &walls[..5]).unwrap().count(), 0);
    assert!(spaces(&mut shapes, &[]).is_err());
}

#[test]
fn a_tube_with_planes_and_a_ball() {
    let mut shapes = Shapes::default();
    let tube = tube(&mut shapes, 5.0, -20.0, 20.0);
    let (low, high) = (across(2, -8.0), across(2, 8.0));
    let ball = sphere(&mut shapes, Vec3::ZERO, 3.0).unwrap();
    let walls = [Wall::Body(&tube), Wall::Plane(&low), Wall::Plane(&high), Wall::Body(&ball)];
    let made = spaces(&mut shapes, &walls).unwrap().all(&shapes).unwrap();
    let mut found: Vec<(Vec<u32>, f64)> =
        made.iter().map(|space| (space.inside.clone(), volume(&shapes, &space.body))).collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(found.iter().map(|f| f.0.clone()).collect::<Vec<_>>(), [vec![], vec![3]]);
    same(&[found[0].1, found[1].1], &[400.0 * PI - 36.0 * PI, 36.0 * PI]);
}
