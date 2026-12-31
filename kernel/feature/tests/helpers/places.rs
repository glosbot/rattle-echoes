// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places: points on points, faces on faces, axes on axes.

use crate::{close, plane, v};
use feature::Axis;
use feature::helpers::{align, align_axes, from_point_to_point, three_points, two_points};
use geom::Frame;
use num::{Fault, Matrix, Vec3};

/// Only moves and turns: all distances stay, and nothing is mirrored.
fn stiff(matrix: &Matrix) {
    assert_eq!(matrix.even_scale(), Some(1.0));
    assert!((matrix.determinant() - 1.0).abs() < 1e-12);
}

#[test]
fn points_on_points() {
    let (a, b, c) = (v(1.0, 2.0, 3.0), v(4.0, 6.0, 3.0), v(1.0, 9.0, -2.0));
    let (p, q, r) = (v(5000.0, 0.0, 10.0), v(5000.0, 9.0, 22.0), v(4900.0, 7.0, 1.0));
    assert_eq!(from_point_to_point(a, p).point(a), p);
    let two = two_points([a, b], [p, q]).unwrap();
    stiff(&two);
    close(two.point(a), p, 1e-9);
    // 5 mm on the way to a point 15 mm away
    close(two.point(b), p + (q - p) / 3.0, 1e-9);
    // The smallest turn leaves the hinge as it is
    let hinge = (b - a).cross(q - p).unit().unwrap();
    close(two.vector(hinge), hinge, 1e-12);
    let three = three_points([a, b, c], [p, q, r]).unwrap();
    stiff(&three);
    close(three.point(a), p, 1e-9);
    close(three.point(b), p + (q - p) / 3.0, 1e-9);
    let (goal, up) = (three.point(c) - p, (q - p).cross(r - p).unit().unwrap());
    assert!(goal.dot(up).abs() < 1e-9 && up.cross(q - p).dot(goal) > 0.0);
}

#[test]
fn the_same_way_and_against_it() {
    for way in [Vec3::X, Vec3::Y, Vec3::Z, v(1.0, 2.0, -2.0) / 3.0] {
        let same = two_points([Vec3::ZERO, way], [Vec3::X, Vec3::X + way * 7.0]).unwrap();
        stiff(&same);
        close(same.vector(v(0.3, 0.4, 0.5)), v(0.3, 0.4, 0.5), 1e-12);
        for tiny in [0.0, 1e-13, 1e-9] {
            let back = -way + v(0.2, 0.7, 0.1).cross(way) * tiny;
            let half = two_points([Vec3::ZERO, way], [Vec3::X, Vec3::X + back]).unwrap();
            stiff(&half);
            close(half.vector(way), -way, 2e-9);
        }
    }
    for wrong in [[Vec3::X, Vec3::X], [Vec3::X, Vec3::X + Vec3::Y * 1e-7]] {
        assert_eq!(two_points(wrong, [Vec3::ZERO, Vec3::X]).unwrap_err().fault, Fault::Refused);
        assert_eq!(two_points([Vec3::ZERO, Vec3::X], wrong).unwrap_err().fault, Fault::Refused);
    }
    let wrong = [Vec3::X * f64::NAN, Vec3::X];
    assert_eq!(two_points(wrong, [Vec3::ZERO, Vec3::X]).unwrap_err().fault, Fault::Argument);
    let line = [Vec3::ZERO, Vec3::X, Vec3::X * 2.0];
    assert_eq!(three_points(line, [Vec3::ZERO, Vec3::X, Vec3::Y]).unwrap_err().fault, Fault::Refused);
}

#[test]
fn faces_and_axes() {
    let from = Frame::new(v(1.0, 2.0, 3.0), v(1.0, 0.0, 1.0), Vec3::Y).unwrap();
    let to = Frame::new(v(-7.0, 0.0, 3.0), v(0.0, 2.0, 1.0), Vec3::X).unwrap();
    for (flush, sign) in [(false, -1.0), (true, 1.0)] {
        for angle in [0.0f64, 0.5, 4.0] {
            let matrix = align(&from, &to, flush, angle);
            stiff(&matrix);
            close(matrix.point(from.origin), to.origin, 1e-12);
            close(matrix.vector(from.z), to.z * sign, 1e-12);
            close(matrix.vector(from.x), to.x * angle.cos() + to.y * angle.sin(), 1e-12);
        }
        let axes = [&from, &to].map(|frame| Axis { origin: frame.origin, direction: frame.z });
        let matrix = align_axes(&axes[0], &axes[1], flush).unwrap();
        stiff(&matrix);
        close(matrix.point(from.origin), to.origin, 1e-12);
        close(matrix.vector(from.z), to.z * sign, 1e-12);
    }
    let wrong = Axis { origin: Vec3::ZERO, direction: Vec3::X * 2.0 };
    let right = Axis { origin: Vec3::ZERO, direction: plane(Vec3::ZERO, Vec3::Y).z };
    assert_eq!(align_axes(&wrong, &right, true).unwrap_err().fault, Fault::Argument);
}
