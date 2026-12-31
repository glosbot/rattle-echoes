// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies whose shape changes as a whole: stretched, sheared, bent, twisted, tapered, pulled by a net of points, or laid
//! around a face.
//!
//! | wanted | function | faces |
//! | --- | --- | --- |
//! | a different size along each axis, a shear, any affine matrix | `transformed` | exact |
//! | the middle of a part longer or shorter | `stretch` | exact |
//! | bent around an axis | `bend` | planes, cylinders, cones and rings where they are, else within a limit |
//! | twisted around an axis, wider or narrower along it | `twist`, `taper` | the same |
//! | pulled by a net of control points | `ControlNet`, `reshape` | within a limit |
//! | something flat laid around a face | `wrap` | the same |
//! | an outline or a relief raised from a face or sunk into it | `emboss` | the same |
//!
//! The limit is a largest distance to the exact shape that the caller names; what was measured comes back. Nothing is fitted
//! more coarsely than 0.00001 mm, because neighbouring faces have to meet.

mod affine;
mod course;
mod emboss;
mod graft;
mod image;
mod net;
mod root;
mod wrap;

use crate::checks::known;
use crate::moved::moved;
use crate::sweep::crossing::meets_itself;
use body::{Body, Shapes, topology};
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};

pub use course::{Between, bend, stretch, taper, twist};
pub use emboss::{Emboss, Stamp, emboss};
pub use image::Deformed;
pub(crate) use image::transformed as image;
pub use net::{ControlNet, reshape};
pub use wrap::wrap;

/// A matrix whose three directions span less than this share of the box that their lengths span makes a body flat.
const FLAT: f64 = 1e-6;
/// And no direction may become shorter than this.
const SHORTEST: f64 = 1e-4;

/// The body after any affine change: scaled unevenly, sheared, mirrored, moved, or all of it at once. Its volume grows by
/// the determinant of the matrix. `moved` does the same for changes that keep shapes, and is what happens here for them.
///
/// Planes stay planes. A cylinder or a cone stays one when both directions across its axis grow alike; every other round
/// face becomes an exact spline surface with weights, and a circle becomes an ellipse.
///
/// Refused: a matrix that makes bodies flat (its determinant is less than 1e-6 of the product of the lengths of its
/// directions, or a direction becomes shorter than 0.0001), or one with a number that is not finite.
pub fn transformed(shapes: &mut Shapes, body: &Body, matrix: &Matrix) -> Result<Body> {
    known(shapes, Some(body), None)?;
    if matrix.even_scale().is_some() {
        return moved(shapes, body, matrix);
    }
    let lengths = [matrix.x.length(), matrix.y.length(), matrix.z.length()];
    let volume = matrix.determinant().abs();
    let is_flat =
        !lengths.iter().all(|length| *length >= SHORTEST) || !(volume > FLAT * lengths.iter().product::<f64>());
    if is_flat || !(volume.is_finite() && matrix.origin.length().is_finite()) {
        return Err(Error::refused("a change that makes the body flat, or has a number that is not finite"));
    }
    if body.mesh.triangles.is_empty() {
        return Ok(body.clone());
    }
    let parts = topology(shapes, body)?;
    image(shapes, body, &parts, matrix)
}

/// The matrix that makes everything larger or smaller by its own factor along x, y and z of a frame, whose origin stays.
/// The factors are above 0; `mirror` turns things around.
pub fn scale_along(frame: &Frame, factors: [f64; 3]) -> Result<Matrix> {
    if !factors.iter().all(|factor| *factor > 0.0 && factor.is_finite()) {
        return Err(Error::refused(format!("a body cannot be scaled by {factors:?}")));
    }
    let put = |v: Vec3| {
        frame.x * (v.dot(frame.x) * factors[0])
            + frame.y * (v.dot(frame.y) * factors[1])
            + frame.z * (v.dot(frame.z) * factors[2])
    };
    Ok(Matrix { x: put(Vec3::X), y: put(Vec3::Y), z: put(Vec3::Z), origin: frame.origin - put(frame.origin) })
}

/// Refuses a body that runs into itself. `what` begins the text, as "the bend".
fn apart(shapes: &Shapes, body: &Body, what: &str) -> Result<()> {
    match meets_itself(shapes, body) {
        None => Ok(()),
        Some((at, crosses)) => {
            let how = if crosses { "leads the body through itself" } else { "makes the body touch itself" };
            Err(Error::refused(format!("{what} {how} near {}", image::place(at))))
        }
    }
}
