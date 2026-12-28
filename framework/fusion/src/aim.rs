// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The camera of a picture, also where the design leaves open what only a window decides: after a fit, or when nobody has
//! set a camera at all. What is chosen here instead goes into the report as assumed.

use ::picture::{Camera, Lens};
use design::Lens as Asked;
use num::Vec3;
use num::functions::tan;

/// The corners of a box with the smallest and with the largest x, y and z.
pub(crate) type Bounds = [Vec3; 2];

/// How much of a picture is filled after a fit, in the direction in which there is less room. Measured on pictures of 1052
/// rows that Fusion drew of a piece of furniture: the box of all bodies takes 970 of them from the front and 964 from a
/// corner.
const FILLED: f64 = 0.92;
/// The angle of a lens with perspective of which nobody has said it, in radians.
const ANGLE: f64 = 0.4;
/// Towards the eye when nobody has set a camera: from the right, from the front and from above.
const HOME: Vec3 = Vec3::new(1.0, -1.0, 1.0);
/// Two directions are the same when the sine of the angle between them is smaller.
const SAME: f64 = 1e-6;
/// A box counts as at least this large, in millimetres. A design without bodies has none.
const LEAST: f64 = 1.0;

/// The camera for a picture whose width is `shape` times its height, and what of it is assumed. `all` is the box that is
/// seen whole when nobody has said how much the camera shows.
pub(crate) fn aim(seen: &design::Camera, all: Bounds, shape: f64) -> (Camera, Vec<&'static str>) {
    let mut assumed = Vec::new();
    let known = seen.eye.zip(seen.target).map(|(eye, target)| eye - target).or(seen.side).and_then(Vec3::unit);
    let side = known.unwrap_or_else(|| {
        assumed.push("a picture shows the design from the front, the right and above when nobody has set a camera");
        HOME / HOME.length()
    });
    let slanted = |up: &Vec3| up.cross(side).length() > SAME * up.length();
    let up = seen.up.filter(slanted).or(Some(Vec3::Z).filter(slanted)).unwrap_or_else(|| {
        assumed.push("y points upwards in a picture from straight above or below");
        Vec3::Y
    });
    let asked = seen.lens.unwrap_or_else(|| {
        assumed.push("a picture has no perspective when nobody has asked for one");
        Asked::Flat
    });
    let whole = Whole::new(all, side, up, shape);
    let mut fit = || assumed.push("the box of all bodies fills 92 % of a picture that shows the whole design");
    let (distance, lens) = if asked == Asked::Flat {
        let framed = seen.frame.map(|[across, up]| up.max(across / shape));
        let height = seen.height.or(framed).unwrap_or_else(|| {
            fit();
            whole.height()
        });
        // How far away the eye is makes no difference
        (height, Lens::Flat { height })
    } else {
        let between = seen.eye.zip(seen.target).map(|(eye, target)| (eye - target).length());
        let half = tan(seen.angle.unwrap_or(ANGLE) / 2.0);
        let distance = between.unwrap_or_else(|| {
            fit();
            whole.distance(half)
        });
        let along = [Vec3::X, Vec3::Y, Vec3::Z].iter().any(|axis| axis.cross(side).length() <= SAME);
        let lens = if asked == Asked::PerspectiveWithFlatSides && along {
            Lens::Flat { height: 2.0 * distance * half }
        } else {
            Lens::Perspective { angle: seen.angle.unwrap_or(ANGLE) }
        };
        (distance, lens)
    };
    if asked != Asked::Flat && seen.angle.is_none() {
        assumed.push("a lens with perspective sees 0.4 radians when nobody has said its angle");
    }
    let target = seen.target.or(seen.eye.map(|eye| eye - side * distance)).unwrap_or(whole.middle);
    (Camera { eye: seen.eye.unwrap_or(target + side * distance), target, up, lens }, assumed)
}

/// A box that is to be seen whole.
struct Whole {
    middle: Vec3,
    /// How far each corner lies from the middle: beside it or above it, whichever fills more of the picture, in heights of
    /// the picture; and towards the eye. In millimetres.
    corners: [[f64; 2]; 8],
}

impl Whole {
    fn new([low, high]: Bounds, side: Vec3, up: Vec3, shape: f64) -> Whole {
        let half = (high - low) / 2.0;
        let right = up.cross(side) / up.cross(side).length();
        let upright = side.cross(right);
        let corners = std::array::from_fn(|i| {
            let [x, y, z] = [1, 2, 4].map(|bit| if i & bit == 0 { -1.0 } else { 1.0 });
            let corner = Vec3::new(half.x * x, half.y * y, half.z * z);
            [(corner.dot(right).abs() / shape).max(corner.dot(upright).abs()), corner.dot(side)]
        });
        Whole { middle: (low + high) / 2.0, corners }
    }

    /// The height of a picture without perspective.
    fn height(&self) -> f64 {
        let beside = self.corners.iter().map(|[beside, _]| *beside);
        2.0 * beside.fold(LEAST / 2.0, f64::max) / FILLED
    }

    /// The distance from the eye to the middle for a lens that sees `half` a millimetre upwards at a distance of 1 mm.
    fn distance(&self, half: f64) -> f64 {
        let distances = self.corners.iter().map(|[beside, nearer]| nearer + beside / half / FILLED);
        distances.fold(LEAST, f64::max)
    }
}
