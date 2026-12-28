// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Push and pull faces.

mod lever;
mod plug;
mod saddle;

use crate::Example;
use crate::draw::{arc, at, border, line};
use echoes_kernel::{Result, sketch::Border};
use std::f64::consts::TAU;

pub(super) const ABOUT: &str = "Pushes or pulls faces of a finished body: a flat face moves, a hole or a rounding gets \
                                another size, a curved face becomes thicker or thinner. The neighbours follow by \
                                themselves.";

pub(super) const EXAMPLES: &[Example] = &[lever::EXAMPLE, plug::EXAMPLE, saddle::EXAMPLE];

/// The outline around two circles whose centres lie on the x axis: their two arcs and the two tangent lines.
fn hull(from: f64, first: f64, to: f64, second: f64) -> Result<Border> {
    let lean = ((first - second) / (to - from)).acos();
    let (cos, sin) = (lean.cos(), lean.sin());
    let tangent = |centre: f64, radius: f64, up: f64| at(centre + radius * cos, up * radius * sin);
    Ok(border([
        arc(at(from, 0.0), first, lean, TAU - lean),
        line(tangent(from, first, -1.0), tangent(to, second, -1.0))?,
        arc(at(to, 0.0), second, -lean, lean),
        line(tangent(to, second, 1.0), tangent(from, first, 1.0))?,
    ]))
}
