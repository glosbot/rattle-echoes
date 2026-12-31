// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sharp edges and points.

mod shapes;

use form::{crease, crease_angle, crease_border, sharp_points, uncrease, unsharp_points};
use shapes::{cube, sheet, sound, torus};

#[test]
fn edges_become_sharp_and_smooth() {
    let sharp = crease(&cube(), &[[1, 0], [0, 2]], 2.0).unwrap();
    assert_eq!(sharp.creases.iter().collect::<Vec<_>>(), vec![(&[0, 1], &2.0), (&[0, 2], &2.0)]);
    sound(&sharp, 2, true);
    // The new sharpness takes the place of the old one
    assert_eq!(crease(&sharp, &[[0, 1]], f64::INFINITY).unwrap().creases[&[0, 1]], f64::INFINITY);
    assert_eq!(uncrease(&sharp, &[[0, 1], [4, 5]]).unwrap().creases.len(), 1);
    for bad in [0.0, -1.0, 9.0, f64::NAN] {
        assert!(crease(&cube(), &[[0, 1]], bad).is_err());
    }
    assert!(crease(&cube(), &[[0, 7]], 1.0).is_err());
    assert!(crease(&cube(), &[], 1.0).is_err());
    assert!(uncrease(&cube(), &[[0, 8]]).is_err());
    assert_eq!(crease(&sheet(2, 2), &[[0, 1]], 8.0).unwrap().creases.len(), 1);
}

#[test]
fn by_the_angle_between_faces() {
    // All twelve edges of a cube turn by 90 degrees
    let (sharp, found) = crease_angle(&cube(), 1.5, 3.0).unwrap();
    assert_eq!((found.len(), sharp.creases.len()), (12, 12));
    // Not by more than 90
    assert!(crease_angle(&cube(), std::f64::consts::FRAC_PI_2, 3.0).unwrap().1.is_empty());
    assert!(crease_angle(&sheet(3, 3), 0.0, 1.0).unwrap().1.is_empty());
    // Around the z axis 8 faces turn by less than 45 degrees, around the tube by 60
    let (_, found) = crease_angle(&torus(8, 6), 50f64.to_radians(), 1.0).unwrap();
    assert_eq!(found.len(), 48);
    for bad in [-0.1, 3.2, f64::NAN] {
        assert!(crease_angle(&cube(), bad, 1.0).is_err());
    }
    assert!(crease_angle(&cube(), 1.0, 0.0).is_err());
    let mut flat = sheet(2, 1);
    for i in 0..3 {
        flat.points[i + 3] = flat.points[i];
    }
    assert!(crease_angle(&flat, 1.0, 1.0).is_err());
}

#[test]
fn around_faces_and_at_points() {
    let top = crease_border(&cube(), &[1], 1.5).unwrap();
    assert_eq!(top.creases.keys().copied().collect::<Vec<_>>(), vec![[4, 5], [4, 6], [5, 7], [6, 7]]);
    assert!(crease_border(&cube(), &[0, 1, 2, 3, 4, 5], 1.0).is_err());
    assert!(crease_border(&cube(), &[], 1.0).is_err());
    assert!(crease_border(&cube(), &[1], -2.0).is_err());
    let points = sharp_points(&cube(), &[7, 0, 7], f64::INFINITY).unwrap();
    assert_eq!(points.corners.len(), 2);
    assert_eq!(points.on_surface().unwrap()[7], points.points[7]);
    assert_eq!(unsharp_points(&points, &[0, 1]).unwrap().corners.len(), 1);
    assert!(sharp_points(&cube(), &[8], 1.0).is_err());
    assert!(sharp_points(&cube(), &[], 1.0).is_err());
    assert!(sharp_points(&cube(), &[0], 8.5).is_err());
    assert!(unsharp_points(&cube(), &[9]).is_err());
}
