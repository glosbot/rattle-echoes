// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Points and outlines in the plane of the pendant, in millimetres.
//!
//! The origin is the pendant's axis, seen from the front: 0° points to 3 o'clock, 90° up to the bail, and angles run
//! against the clock. Z runs toward the Face. An outline runs against the clock too, and its last point is not its first
//! one again.

use cad::python::hypot;
use num::functions::{atan2, cos, sin, sin_cos};
use std::f64::consts::PI;

/// A point in the plane.
pub type Xy = [f64; 2];
/// A point in space.
pub type Xyz = [f64; 3];
/// From where to where.
pub type Span = [f64; 2];

/// A direction from the axis outward. Nearly everything in the pendant is placed by the distance along such a ray and
/// the distance to its left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    /// A step of 1 along the ray.
    pub along: Xy,
    /// A step of 1 to its left.
    pub left: Xy,
}

/// The direction in which the drawer opens, 60°. Along it runs `d`, and `t` to its left, toward the USB socket.
pub const DRAWER: Ray = Ray { along: [0.5, SIN_60], left: [-SIN_60, 0.5] };
const SIN_60: f64 = 0.866_025_403_784_438_6;

impl Ray {
    /// The ray at an angle in degrees.
    pub fn at(degrees: f64) -> Ray {
        let (sin, cos) = sin_cos(degrees.to_radians());
        Ray { along: [cos, sin], left: [-sin, cos] }
    }

    /// The point `r` along the ray and `s` to its left.
    pub fn place(self, r: f64, s: f64) -> Xy {
        [self.along[0] * r + self.left[0] * s, self.along[1] * r + self.left[1] * s]
    }

    /// The same at the height `z`.
    pub fn lift(self, r: f64, s: f64, z: f64) -> Xyz {
        let [x, y] = self.place(r, s);
        [x, y, z]
    }

    /// How far a point lies along the ray and to its left.
    pub fn read(self, [x, y]: Xy) -> Xy {
        [x * self.along[0] + y * self.along[1], x * self.left[0] + y * self.left[1]]
    }

    /// A rectangle along the ray.
    pub fn rectangle(self, [r0, r1]: Span, [s0, s1]: Span) -> Vec<Xy> {
        vec![self.place(r0, s0), self.place(r1, s0), self.place(r1, s1), self.place(r0, s1)]
    }
}

/// From the middle so far to both sides.
pub fn both_sides(half: f64) -> Span {
    [-half, half]
}

/// The point at an angle in degrees on a circle around the axis.
pub fn polar(radius: f64, degrees: f64) -> Xy {
    let (sin, cos) = sin_cos(degrees.to_radians());
    [radius * cos, radius * sin]
}

/// The angle of a point as seen from the axis, from -180° up to 180°.
pub fn turn_of([x, y]: Xy) -> f64 {
    atan2(y, x).to_degrees()
}

/// The same from 0° up to 360°.
pub fn angle_of(point: Xy) -> f64 {
    turn_of(point).rem_euclid(360.0)
}

/// The distance of two points.
pub fn distance(a: Xy, b: Xy) -> f64 {
    hypot(b[0] - a[0], b[1] - a[1])
}

/// The distance of a point from the axis.
pub fn radius_of(point: Xy) -> f64 {
    hypot(point[0], point[1])
}

/// A rectangle around `centre` with its `length` in the direction of `degrees`.
pub fn rectangle(centre: Xy, length: f64, width: f64, degrees: f64) -> Vec<Xy> {
    let Ray { along, left } = Ray::at(degrees);
    let corner = |(a, b): (f64, f64)| {
        let at = |i: usize| centre[i] + a * length / 2.0 * along[i] + b * width / 2.0 * left[i];
        [at(0), at(1)]
    };
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().map(corner).collect()
}

/// A circle as so many points.
pub fn circle(centre: Xy, radius: f64, points: usize) -> Vec<Xy> {
    (0..points)
        .map(|i| {
            let angle = 2.0 * PI * i as f64 / points as f64;
            [centre[0] + radius * cos(angle), centre[1] + radius * sin(angle)]
        })
        .collect()
}

/// Points on a circle from one angle to another, both in degrees and both included, at most `step` degrees apart. It
/// runs with the clock when the second angle is the smaller one.
pub fn arc(centre: Xy, radius: f64, [from, to]: Span, step: f64) -> Vec<Xy> {
    let count = (((to - from).abs() / step).ceil() as usize).max(1);
    (0..=count)
        .map(|i| {
            let angle = (from + (to - from) * i as f64 / count as f64).to_radians();
            [centre[0] + radius * cos(angle), centre[1] + radius * sin(angle)]
        })
        .collect()
}

/// A piece of a ring around the axis, with a point for each degree.
pub fn ring_piece([inner, outer]: Span, [from, to]: Span) -> Vec<Xy> {
    let mut outline = arc([0.0, 0.0], outer, [from, to], 1.0);
    outline.extend(arc([0.0, 0.0], inner, [to, from], 1.0));
    outline
}

/// The area inside, negative for an outline that runs with the clock.
pub fn area(outline: &[Xy]) -> f64 {
    sides(outline).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>() / 2.0
}

/// Each point with the next one, the last with the first.
pub fn sides(outline: &[Xy]) -> impl Iterator<Item = (Xy, Xy)> + '_ {
    let next = outline.iter().skip(1).chain(outline.first());
    outline.iter().zip(next).map(|(a, b)| (*a, *b))
}

/// Without the points that lie within `least` of the one before them.
pub fn without_repeats(outline: &[Xy], least: f64) -> Vec<Xy> {
    let mut kept: Vec<Xy> = Vec::new();
    for point in outline {
        if kept.last().is_none_or(|last| distance(*last, *point) > least) {
            kept.push(*point);
        }
    }
    if let (Some(first), Some(last)) = (kept.first(), kept.last())
        && kept.len() > 1
        && distance(*first, *last) <= least
    {
        kept.pop();
    }
    kept
}

/// A rectangle that is given by its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rectangle {
    /// Its middle.
    pub centre: Xy,
    /// The direction of the first side.
    pub along: Xy,
    /// The direction of the other one.
    pub across: Xy,
    /// The length of the first side.
    pub length: f64,
    /// The length of the other one.
    pub width: f64,
}

impl Rectangle {
    /// Reads four corners, or says why they are none. The limits let corners through that were rounded to a thousandth.
    pub fn from_corners(corners: &[Xy]) -> Result<Rectangle, String> {
        let [first, second, third, fourth] = corners else {
            return Err(format!("rect_obb: {} points, expected 4", corners.len()));
        };
        let u = [second[0] - first[0], second[1] - first[1]];
        let v = [fourth[0] - first[0], fourth[1] - first[1]];
        let (length, width) = (radius_of(u), radius_of(v));
        if length < 1e-9 || width < 1e-9 {
            return Err(format!("rect_obb: degenerate rectangle {corners:?}"));
        }
        if (u[0] * v[0] + u[1] * v[1]).abs() > 5e-4 * length * width {
            return Err(format!("rect_obb: not a rectangle (corner not square) {corners:?}"));
        }
        let off = distance([second[0] + v[0], second[1] + v[1]], *third);
        if off > 3e-3 {
            return Err(format!("rect_obb: 4th corner off by {off:.3}"));
        }
        Ok(Rectangle {
            centre: [(first[0] + third[0]) / 2.0, (first[1] + third[1]) / 2.0],
            along: [u[0] / length, u[1] / length],
            across: [v[0] / width, v[1] / width],
            length,
            width,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_reads_what_it_placed() {
        for ray in [DRAWER, Ray::at(194.5), Ray::at(-30.0)] {
            let [r, s] = ray.read(ray.place(33.0, -4.5));
            assert!((r - 33.0).abs() < 1e-12 && (s + 4.5).abs() < 1e-12, "{r} {s}");
        }
        // 60° as such has a cosine that is off by the last digit.
        let near = Ray::at(60.0);
        assert!((near.along[0] - DRAWER.along[0]).abs() < 2e-16 && (near.along[1] - DRAWER.along[1]).abs() < 2e-16);
    }

    #[test]
    fn outlines_run_against_the_clock() {
        assert!((area(&rectangle([3.0, 4.0], 5.0, 2.0, 30.0)) - 10.0).abs() < 1e-12);
        assert!((area(&Ray::at(150.0).rectangle([10.0, 12.0], both_sides(3.0))) - 12.0).abs() < 1e-12);
        assert!(area(&ring_piece([10.0, 12.0], [20.0, 50.0])) > 0.0);
        assert_eq!(circle([0.0, 0.0], 2.0, 36).len(), 36);
    }

    #[test]
    fn an_arc_has_both_of_its_ends() {
        let points = arc([1.0, 0.0], 2.0, [90.0, 0.0], 20.0);
        assert_eq!(points.len(), 6);
        assert!(distance(points[0], [1.0, 2.0]) < 1e-12 && distance(points[5], [3.0, 0.0]) < 1e-12);
    }

    #[test]
    fn repeated_points_go_also_at_the_seam() {
        let outline = [[0.0, 0.0], [1.0, 0.0], [1.0, 1e-7], [0.0, 1.0], [0.0, 1e-7]];
        assert_eq!(without_repeats(&outline, 1e-6), [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    }

    #[test]
    fn corners_become_a_rectangle_or_are_refused() {
        let read = Rectangle::from_corners(&rectangle([1.0, 2.0], 4.0, 3.0, 25.0)).unwrap();
        assert!((read.length - 4.0).abs() < 1e-12 && (read.width - 3.0).abs() < 1e-12);
        assert!(distance(read.centre, [1.0, 2.0]) < 1e-12);
        assert!(Rectangle::from_corners(&[[0.0, 0.0], [1.0, 0.0], [1.2, 1.0], [0.2, 1.0]]).is_err());
        assert!(Rectangle::from_corners(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]).is_err());
    }
}
