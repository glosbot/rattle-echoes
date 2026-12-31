// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Blocks between two rectangles.

use super::check;
use crate::outline::SAME;
use crate::sew;
use body::{Body, Shapes};
use geom::Frame;
use num::{Error, Result, Vec3};

/// A block whose upper end has another size and place. Lengths are in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wedge {
    /// The lower end along x and y; each length is above 1e-6.
    pub bottom: [f64; 2],
    /// The upper end. It may be larger than the lower one, or 0 in one direction (a ridge) or in both (a tip).
    pub top: [f64; 2],
    /// How far the middle of the upper end lies beside that of the lower one, along x and y.
    pub shift: [f64; 2],
    /// From end to end, above 1e-6.
    pub height: f64,
}

impl Wedge {
    pub(super) fn check(&self, what: &str, place: &Frame) -> Result<()> {
        let Wedge { bottom: [a, b], top: [c, d], shift: [x, y], height } = *self;
        check(what, place, &[a, b, c, d, x, y, height])?;
        let sound = [a, b, height].iter().all(|size| *size > SAME) && [c, d].iter().all(|s| *s == 0.0 || *s > SAME);
        if !sound {
            return Err(Error::refused(format!("{what} {height} mm high from {a} x {b} mm to {c} x {d} mm")));
        }
        Ok(())
    }
}

/// A block between two rectangles whose sides are parallel. The middle of the lower end is the origin of the frame, its
/// sides lie along x and y, and the upper end lies along z. All faces are flat: six, or five with a ridge or a tip.
///
/// Refused: a side of 1e-6 mm or less that is not one of the upper end with exactly 0, and negative sizes.
pub fn wedge(shapes: &mut Shapes, place: &Frame, size: &Wedge) -> Result<Body> {
    size.check("a wedge", place)?;
    let end = |[a, b]: [f64; 2], [x, y]: [f64; 2], height: f64| {
        [(-a, -b), (a, -b), (a, b), (-a, b)].map(|(u, v)| place.point(Vec3::new(x + u / 2.0, y + v / 2.0, height)))
    };
    let (low, high) = (end(size.bottom, [0.0; 2], 0.0), end(size.top, size.shift, size.height));
    let mut faces = vec![vec![low.into_iter().rev().collect::<Vec<Vec3>>()]];
    if size.top.iter().all(|side| *side > 0.0) {
        faces.push(vec![high.to_vec()]);
    }
    // Corners that fall together at a ridge or a tip become one in `sew`.
    faces.extend((0..4).map(|i| {
        let next = (i + 1) % 4;
        vec![vec![low[i], low[next], high[next], high[i]]]
    }));
    sew(shapes, &faces)
}
