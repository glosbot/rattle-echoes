// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Drawing from a file.

mod dxf_help;
mod flange;
mod flange_drawing;
mod guitar;
mod mill;
mod svg_help;
mod trivet;
mod violin;
mod violin_drawing;
mod weather_vane;

use crate::Example;

pub(super) const ABOUT: &str = "Takes the outlines of an SVG or a DXF drawing for a sketch in millimetres. Circles, arcs, \
                                splines and Bézier curves stay exact; layers, blocks, copies, units and small gaps are \
                                taken care of on the way. Closed outlines, or what the file paints, become areas with \
                                their holes.";

pub(super) const EXAMPLES: &[Example] =
    &[weather_vane::EXAMPLE, guitar::EXAMPLE, trivet::EXAMPLE, violin::EXAMPLE, flange::EXAMPLE, mill::EXAMPLE];
