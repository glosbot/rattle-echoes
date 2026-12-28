// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions whose sides lean until straight ones have vanished: their neighbours go on until they cross. The volumes
//! come from the area of the outline at every height, written down for the whole shape.

use crate::corners::{check, volume_of};
use crate::outlines::*;
use crate::tapers::lean;
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, SQRT_2};

/// A rectangle from the origin without its corner there, which `count` lines cut off: they touch a circle that touches
/// both sides.
fn cut(wide: f64, high: f64, radius: f64, count: usize) -> Border {
    let step = FRAC_PI_2 / (count + 1) as f64;
    let mut points = vec![v(wide, 0.0), v(wide, high), v(0.0, high)];
    for i in 0..=count {
        // Where two neighbours of the lines around the circle cross
        let (angle, far) = (PI + step * (i as f64 + 0.5), radius / (step / 2.0).cos());
        points.push(v(radius + far * angle.cos(), radius + far * angle.sin()));
    }
    polygon(&points)
}

/// The corner that is cut off has this area for a circle with radius 1.
fn corner(count: usize) -> f64 {
    let turns = (count + 1) as f64;
    1.0 - turns * (FRAC_PI_4 / turns).tan()
}

fn cut_area(wide: f64, high: f64, radius: f64, count: usize) -> impl Fn(f64) -> f64 {
    move |by| (wide + 2.0 * by) * (high + 2.0 * by) - corner(count) * (radius + by).max(0.0).powi(2)
}

#[test]
fn a_corner_that_is_cut_off() {
    for count in [1, 2, 5] {
        for height in [1.0, 3.0] {
            let shapes = check(
                &[cut(20.0, 12.0, 1.7, count)],
                &cut_area(20.0, 12.0, 1.7, count),
                [0.0, height],
                [0.0, -FRAC_PI_4],
            );
            assert_eq!(shapes.surfaces.len(), 6 + count, "{count} {height}");
        }
    }
}

/// Just before the end, at the end, and just not.
#[test]
fn at_the_end() {
    let area = cut_area(20.0, 12.0, 1.7, 1);
    for more in [-1e-3, -5e-6, 0.0, 5e-6, 1e-3] {
        check(&[cut(20.0, 12.0, 1.7, 1)], &area, [0.0, 1.7 + more], [0.0, -FRAC_PI_4]);
    }
    // Here what is left of a side, or of the way, is shorter than two places that count as one. So a corner may stand
    // beside its wall by that much, which `sound` does not allow.
    for more in [-2e-7, 2e-7] {
        let (_, body) = lean(Frame::WORLD, &[cut(20.0, 12.0, 1.7, 1)], [0.0, 1.7 + more], [-FRAC_PI_4; 2]);
        let body = body.unwrap();
        body.mesh.check().unwrap();
        near(volume(&body), volume_of(&area, 1.7 + more, -FRAC_PI_4), 1e-4);
        assert_eq!(body.mesh.points.iter().filter(|p| p.z > 1.6).count(), 4);
    }
}

/// The lines in the corner of a hole vanish where the area grows.
#[test]
fn in_a_hole() {
    let plate = rectangle(v(-10.0, -10.0), v(30.0, 20.0));
    let area = |by: f64| (40.0 + 2.0 * by) * (30.0 + 2.0 * by) - cut_area(20.0, 12.0, 1.0, 2)(-by);
    check(&[plate, reversed(&cut(20.0, 12.0, 1.0, 2))], &area, [0.0, 4.0], [0.0, 0.5]);
}

/// Lines that vanish at different heights, on the way to both ends.
#[test]
fn one_after_the_other() {
    let near = |x: f64, y: f64, dx: f64, dy: f64, c: f64| [v(x + dx * c, y), v(x, y + dy * c)];
    let [a, b] = near(0.0, 0.0, 1.0, 1.0, 1.0);
    let [c, d] = near(20.0, 12.0, -1.0, -1.0, 2.0);
    let shape = polygon(&[a, v(20.0, 0.0), d, c, v(0.0, 12.0), b]);
    // The distance from the corner to the line that cuts it off
    let left = |cut: f64, by: f64| (cut / SQRT_2 + (SQRT_2 - 1.0) * by).max(0.0).powi(2);
    let area = |by: f64| (20.0 + 2.0 * by) * (12.0 + 2.0 * by) - left(1.0, by) - left(2.0, by);
    for taper in [[0.0, -FRAC_PI_4], [-FRAC_PI_4, -0.9], [0.3, -FRAC_PI_4], [-0.6, 0.0]] {
        check(&[shape.clone()], &area, [-3.5, 3.8], taper);
    }
}

/// The tip of a triangle, cut off by a line that is not square to anything.
#[test]
fn the_tip_of_a_triangle() {
    // A right triangle with sides 9, 12 and 15 around a circle with radius 3, without its sharpest tip
    let half = 0.5f64 * (9.0f64 / 12.0).atan();
    let shape = polygon(&[v(0.0, 0.0), v(11.0, 0.0), v(12.0 - 0.8, 0.6), v(0.0, 9.0)]);
    let area = |by: f64| {
        let far = (half.cos() + by * (1.0 / half.sin() - 1.0)).max(0.0);
        54.0 * (1.0 + by / 3.0).powi(2) - far * far * half.tan()
    };
    for angle in [-0.4, -FRAC_PI_4, 0.4] {
        check(&[shape.clone()], &area, [0.0, 1.5], [0.0, angle]);
    }
}

/// A line that goes on from an arc vanishes, and the arc meets the next line.
#[test]
fn beside_an_arc() {
    let (left, radius, high) = (6.0, 5.0, 4.0);
    let far = radius / SQRT_2;
    let shape = border(vec![
        arc(v(0.0, 0.0), radius, -FRAC_PI_2, FRAC_PI_4),
        line(v(far, far), v(2.0 * far - high, high)),
        line(v(2.0 * far - high, high), v(-left, high)),
        line(v(-left, high), v(-left, -radius)),
        line(v(-left, -radius), v(0.0, -radius)),
    ]);
    let area = |by: f64| {
        let (r, top) = (radius + by, high + by);
        let half = r / SQRT_2;
        let above = if top < half {
            (top * (r * r - top * top).sqrt() + r * r * (top / r).asin()) / 2.0
        } else {
            r * r * (0.25 + PI / 8.0) + 2.0 * half * (top - half) - (top * top - half * half) / 2.0
        };
        (left + by) * (r + top) + PI * r * r / 4.0 + above
    };
    for (angle, faces) in [(-0.3, 7), (-FRAC_PI_4, 7), (0.3, 7)] {
        let shapes = check(&[shape.clone()], &area, [0.0, 2.5], [0.0, angle]);
        assert_eq!(shapes.surfaces.len(), faces);
        assert_eq!(shapes.surfaces.iter().filter(|s| matches!(s, Surface::Cone { .. })).count(), 1);
    }
}

/// The wall of a line that vanishes is a triangle, and its neighbours have a straight edge from there on.
#[test]
fn the_wall_ends_in_a_point() {
    let (_, body) = lean(Frame::WORLD, &[cut(20.0, 12.0, 1.7, 3)], [0.0, 3.0], [-FRAC_PI_4; 2]);
    let points = body.unwrap().mesh.points;
    assert!(points.iter().any(|p| (*p - Vec3::new(1.7, 1.7, 1.7)).length() < 1e-9));
    assert_eq!(points.iter().filter(|p| p.z > 3.0 - 1e-9).count(), 4);
}

#[test]
fn nothing_is_left() {
    let cases = [
        // To a point, to a ridge, and to a point after a side has vanished
        polygon(&[v(0.0, 0.0), v(4.0, 0.0), v(0.0, 3.0)]),
        rectangle(v(0.0, 0.0), v(9.0, 4.0)),
        cut(4.0, 4.0, 1.0, 1),
    ];
    for border in cases {
        let (_, body) = lean(Frame::WORLD, &[border], [0.0, 3.0], [-FRAC_PI_4; 2]);
        assert_eq!(body.unwrap_err().fault, Fault::Refused);
    }
}
