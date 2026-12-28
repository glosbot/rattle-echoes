// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use num::{Matrix, Vec3, add, sum_of_products};

/// A position with three unit axes at right angles to each other, right-handed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The point with the coordinates 0, in millimetres.
    pub origin: Vec3,
    /// The first axis, with length 1.
    pub x: Vec3,
    /// The second axis, with length 1.
    pub y: Vec3,
    /// The third axis, with length 1: the normal of a plane, the axis of a round surface.
    pub z: Vec3,
}

impl Frame {
    /// The axes of space itself.
    pub const WORLD: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Y, z: Vec3::Z };

    /// The frame with this z axis whose x axis points towards `x` as far as the right angle allows.
    /// `None` when `z` has no length or `x` runs along it.
    pub fn new(origin: Vec3, z: Vec3, x: Vec3) -> Option<Frame> {
        let z = z.unit()?;
        let x = x.unit()?;
        let y = z.cross(x);
        if y.length() < 1e-12 {
            return None;
        }
        // The second round removes what the first one left when x was nearly along z.
        let y = y.unit()?;
        let x = y.cross(z).unit()?;
        let y = z.cross(x).unit()?;
        Some(Frame { origin, x, y, z })
    }

    /// A frame with this z axis whose x axis depends on `z` alone, and is the same one for `z` and `-z`: it points
    /// towards the x axis of space, or towards its y axis when z is less than about 29° from x.
    pub fn around(origin: Vec3, z: Vec3) -> Option<Frame> {
        // The limit is an angle that nobody designs with, so that a last digit in z does not turn the frame.
        let near_x = z.x.abs() > 0.8765 * z.length();
        Frame::new(origin, z, if near_x { Vec3::Y } else { Vec3::X })
    }

    /// The frame where a matrix puts it, and the factor by which lengths grow. A mirror would make it left-handed, so
    /// then y points to the other side. `None` as for `Matrix::even_scale`.
    pub(crate) fn moved(&self, matrix: &Matrix) -> Option<(Frame, f64)> {
        let origin = matrix.point(self.origin);
        if (matrix.x, matrix.y, matrix.z) == (Vec3::X, Vec3::Y, Vec3::Z) {
            return Some((Frame { origin, ..*self }, 1.0));
        }
        let scale = matrix.even_scale()?;
        Some((Frame::new(origin, matrix.vector(self.z), matrix.vector(self.x))?, scale))
    }

    /// The point with these coordinates in the frame.
    pub fn point(&self, local: Vec3) -> Vec3 {
        self.origin + self.vector(local)
    }

    /// The direction with these coordinates in the frame.
    pub fn vector(&self, local: Vec3) -> Vec3 {
        self.x * local.x + self.y * local.y + self.z * local.z
    }

    /// The coordinates of a point in the frame. Each of the three has at least 14 right digits, also when it is
    /// tiny beside the others, so the direction from an axis to a point close to it is right.
    pub fn local(&self, p: Vec3) -> Vec3 {
        Vec3::new(self.along(p, self.x), self.along(p, self.y), self.along(p, self.z))
    }

    fn along(&self, p: Vec3, axis: Vec3) -> f64 {
        let d = p - self.origin;
        let (x, y, z) = (d.x * axis.x, d.y * axis.y, d.z * axis.z);
        let sum = x + y + z;
        if sum.abs() >= 0.1 * (x.abs() + y.abs() + z.abs()) { sum } else { self.along_exactly(p, axis).0 }
    }

    /// The coordinate along one of the axes with twice the usual digits: the rounded number and the rest.
    pub(crate) fn along_exactly(&self, p: Vec3, axis: Vec3) -> (f64, f64) {
        let (x, x_rest) = add(p.x, -self.origin.x);
        let (y, y_rest) = add(p.y, -self.origin.y);
        let (z, z_rest) = add(p.z, -self.origin.z);
        sum_of_products(&[(x, axis.x), (y, axis.y), (z, axis.z), (x_rest, axis.x), (y_rest, axis.y), (z_rest, axis.z)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_are_unit_and_right_handed() {
        for z in
            [Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.0, 0.0, -5.0), Vec3::new(1e-9, 1.0, 0.0), Vec3::new(-7.0, 0.0, 1e-3)]
        {
            for frame in
                [Frame::around(Vec3::X, z).unwrap(), Frame::new(Vec3::X, z, z + Vec3::new(1e-9, 1e-8, 1e-8)).unwrap()]
            {
                for (a, b, c) in [(frame.x, frame.y, frame.z), (frame.y, frame.z, frame.x), (frame.z, frame.x, frame.y)]
                {
                    assert!((a.cross(b) - c).length() < 5e-16, "{frame:?}");
                    assert!((a.length() - 1.0).abs() < 5e-16, "{frame:?}");
                }
            }
        }
        assert_eq!(Frame::new(Vec3::ZERO, Vec3::Z, Vec3::Z * 2.0), None);
        assert_eq!(Frame::around(Vec3::ZERO, Vec3::ZERO), None);
    }

    #[test]
    fn local_is_right_next_to_an_axis() {
        // The axis (1, 1, 0) / √2 is rounded the same way in x and y, so the point 3 m along it has the coordinate 0.
        let frame = Frame::new(Vec3::ZERO, Vec3::new(1.0, 1.0, 0.0), Vec3::Z).unwrap();
        let p = Vec3::new(3000.0, 3000.0, 1e-9);
        assert_eq!(frame.local(p).y, 0.0);
        assert_eq!(frame.local(p).x, 1e-9);
        assert!((frame.point(frame.local(p)) - p).length() < 2e-12);
    }
}
