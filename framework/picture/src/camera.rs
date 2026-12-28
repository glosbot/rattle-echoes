// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! From where a scene is seen, and where a point of space lies in the picture then.

use num::functions::tan;
use num::{Error, Result, Vec3};

/// How depth is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lens {
    /// What is far away is as large as what is near.
    Flat {
        /// What the picture shows from its bottom to its top, in millimetres.
        height: f64,
    },
    /// What is far away is smaller.
    Perspective {
        /// What the picture shows from its bottom to its top, as an angle in radians.
        angle: f64,
    },
}

/// An eye and what it looks at, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Where the eye is. Through a flat lens one also sees what lies behind it.
    pub eye: Vec3,
    /// What lies in the middle of the picture.
    pub target: Vec3,
    /// What points upwards in the picture. It may lean towards the eye or away from it, but not all the way.
    pub up: Vec3,
    /// How depth is shown.
    pub lens: Lens,
}

/// A camera and the size of its picture.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    eye: Vec3,
    /// The directions of the picture, each with length 1.
    right: Vec3,
    up: Vec3,
    ahead: Vec3,
    flat: bool,
    /// Dots for a millimetre through a flat lens, otherwise for a millimetre at a distance of 1 mm.
    scale: f64,
    /// The middle of the picture, in dots.
    middle: [f64; 2],
}

/// Nothing nearer to the eye than this is seen through a lens with perspective, in millimetres.
pub(crate) const NEAREST: f64 = 0.1;

impl View {
    /// Refused is a camera that says nothing: an eye at its target, an up along the line of sight, no height, a number
    /// that is none.
    pub fn new(camera: &Camera, width: usize, height: usize) -> Result<View> {
        let refused = |text: &str| Error::refused(format!("a camera {text}"));
        if ![camera.eye, camera.target, camera.up].iter().all(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite())
        {
            return Err(refused("that stands nowhere"));
        }
        let ahead = (camera.target - camera.eye).unit().ok_or_else(|| refused("whose eye lies in its target"))?;
        let right = ahead.cross(camera.up).unit().ok_or_else(|| refused("that looks along its up"))?;
        let (flat, seen) = match camera.lens {
            Lens::Flat { height } => (true, height),
            Lens::Perspective { angle } if angle < std::f64::consts::PI => (false, 2.0 * tan(angle / 2.0)),
            Lens::Perspective { .. } => return Err(refused("that sees half a turn or more")),
        };
        if !(seen > 0.0 && seen.is_finite()) {
            return Err(refused("that sees nothing from top to bottom"));
        }
        let scale = height as f64 / seen;
        let middle = [width as f64 / 2.0, height as f64 / 2.0];
        Ok(View { eye: camera.eye, right, up: right.cross(ahead), ahead, flat, scale, middle })
    }

    /// The same view in a picture whose dots are `times` as large, moved by a part of such a dot to the right and down.
    pub fn coarser(&self, times: f64, moved: [f64; 2]) -> View {
        let middle = [0, 1].map(|axis| self.middle[axis] / times + moved[axis]);
        View { scale: self.scale / times, middle, ..*self }
    }

    /// How far a point lies in front of the eye, in millimetres.
    pub fn depth(&self, point: Vec3) -> f64 {
        (point - self.eye).dot(self.ahead)
    }

    /// Whether only what lies in front of the eye can be seen.
    pub fn has_front(&self) -> bool {
        !self.flat
    }

    /// Dots from the left, dots from the top, and how near the point is: the larger, the nearer. Between two points of a
    /// plane this third number changes evenly from dot to dot. Only for points in front of the eye when `has_front`.
    pub fn place(&self, point: Vec3) -> [f64; 3] {
        let away = point - self.eye;
        let depth = away.dot(self.ahead);
        let (scale, near) = if self.flat { (self.scale, -depth) } else { (self.scale / depth, 1.0 / depth) };
        [self.middle[0] + away.dot(self.right) * scale, self.middle[1] - away.dot(self.up) * scale, near]
    }

    /// The depth of a point by how near `place` says it is, and the size of a dot there. Both in millimetres.
    pub fn beyond(&self, near: f64) -> (f64, f64) {
        if self.flat { (-near, 1.0 / self.scale) } else { (1.0 / near, 1.0 / near / self.scale) }
    }

    /// The line of sight through a place in the picture: a point on it, and its direction away from the eye.
    pub fn ray(&self, x: f64, y: f64) -> (Vec3, Vec3) {
        let beside = self.right * ((x - self.middle[0]) / self.scale) + self.up * ((self.middle[1] - y) / self.scale);
        if self.flat {
            (self.eye + beside, self.ahead)
        } else {
            let direction = self.ahead + beside;
            (self.eye, direction / direction.length())
        }
    }

    /// A direction given by how far it points to the right, upwards and towards the eye.
    pub fn direction(&self, right: f64, up: f64, back: f64) -> Vec3 {
        self.right * right + self.up * up - self.ahead * back
    }
}
