// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::{circle, rectangle, reversed, v};
use feature::{hexagonal, random, square};
use geom::Frame;
use num::Vec3;

#[test]
fn squares_in_a_rectangle() {
    let outline = [rectangle(v(0.0, 0.0), v(40.0, 20.0))];
    // The border counts as inside.
    assert_eq!(square(&Frame::WORLD, &outline, 10.0, 0.0, 0.0).unwrap().len(), 5 * 3);
    assert_eq!(square(&Frame::WORLD, &outline, 10.0, 0.0, 1.0).unwrap().len(), 3);
    let place = Frame { origin: Vec3::Z * 5.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let up = square(&place, &outline, 10.0, 0.0, 10.0).unwrap();
    assert_eq!(up, [10.0, 20.0, 30.0].map(|y| Vec3::new(0.0, y, 15.0)));
    for (spacing, angle, margin) in [(0.0, 0.0, 0.0), (1.0, f64::NAN, 0.0), (1.0, 0.0, -1.0), (0.001, 0.0, 0.0)] {
        assert!(square(&Frame::WORLD, &outline, spacing, angle, margin).is_err());
    }
}

/// Around a point of a hexagonal grid lie 6 at the distance 1, 6 at sqrt 3, 6 at 2, 12 at sqrt 7 ...
#[test]
fn hexagons_in_a_ring() {
    let ring = [circle(v(0.0, 0.0), 2.1), reversed(&circle(v(0.0, 0.0), 0.5))];
    for angle in [0.0, 0.3, 2.0] {
        let points = hexagonal(&Frame::WORLD, &ring, 1.0, angle, 0.0).unwrap();
        assert_eq!(points.len(), 18);
        let six = points.iter().filter(|p| (points[0] - **p).length() < 1.0 + 1e-9).count();
        assert!(six > 2);
    }
    assert_eq!(hexagonal(&Frame::WORLD, &ring, 1.0, 0.0, 0.3).unwrap().len(), 12);
}

#[test]
fn random_points_keep_their_distance() {
    let ring = [circle(v(3.0, 4.0), 30.0), reversed(&circle(v(3.0, 4.0), 10.0))];
    let points = random(&Frame::WORLD, &ring, 100, 3.0, 1.0, 7).unwrap();
    assert_eq!(points.len(), 100);
    for (i, p) in points.iter().enumerate() {
        let far = (*p - v(3.0, 4.0)).length();
        assert!((11.0 - 1e-5..=29.0 + 1e-5).contains(&far));
        assert!(points[..i].iter().all(|q| (*p - *q).length() >= 3.0));
    }
    assert_eq!(points, random(&Frame::WORLD, &ring, 100, 3.0, 1.0, 7).unwrap());
    assert_ne!(points, random(&Frame::WORLD, &ring, 100, 3.0, 1.0, 8).unwrap());
    let full = random(&Frame::WORLD, &ring, 1000, 3.0, 1.0, 7).unwrap_err();
    assert!(full.text.contains("of 1000"), "{full}");
}
