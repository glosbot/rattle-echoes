// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The outlines of the kettle's body and lid.

use crate::draw::{arc, at, border, line};
use echoes_kernel::{Result, sketch::Border};
use std::f64::consts::FRAC_PI_2;

/// From the axis along the bottom, up the side and the shoulder, and back to the axis.
pub(super) fn kettle_outline() -> Result<Border> {
    let lean = 70f64.to_radians();
    let shoulder = at(16.0 + 60.0 * lean.cos(), 55.0 + 60.0 * lean.sin());
    Ok(border([
        line(at(0.0, 10.0), at(60.0, 10.0))?,
        arc(at(60.0, 26.0), 16.0, -FRAC_PI_2, 0.0),
        line(at(76.0, 26.0), at(76.0, 55.0))?,
        arc(at(16.0, 55.0), 60.0, 0.0, lean),
        line(shoulder, at(shoulder.x, 115.0))?,
        line(at(shoulder.x, 115.0), at(0.0, 115.0))?,
        line(at(0.0, 115.0), at(0.0, 10.0))?,
    ]))
}

/// A dome with a knob.
pub(super) fn lid_outline() -> Result<Border> {
    // A flat dome from the rim to the axis, with a neck and a ball as knob.
    let dome: f64 = 995.0 / 18.0;
    let radius = 124.0 - dome;
    let rim = ((115.0 - dome) / radius).asin();
    let edge = at(radius * rim.cos(), 115.0);
    let low = (-50f64).to_radians();
    let joint = at(9.0 * low.cos(), 137.0 + 9.0 * low.sin());
    let over = (5.0f64 / radius).acos();
    let top = at(5.0, dome + radius * over.sin());
    Ok(border([
        line(at(0.0, 115.0), edge)?,
        arc(at(0.0, dome), radius, rim, over),
        line(top, joint)?,
        arc(at(0.0, 137.0), 9.0, low, FRAC_PI_2),
        line(at(0.0, 146.0), at(0.0, 115.0))?,
    ]))
}
