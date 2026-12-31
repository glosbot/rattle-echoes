// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Recognise simple shapes.

mod ball_stud;
mod gasket_file;
mod milling;
mod pipeline;
mod tapers;

use crate::{Example, Look};
use echoes_kernel::surface::Surface;

pub(super) const ABOUT: &str = "Tells whether two descriptions mean one and the same surface: another starting point, \
                                the other direction or the other side of a cone's tip make no difference, a shift, a \
                                tilt or another size of more than 0.000001 mm does. And finds the line, circle, \
                                ellipse, plane, cylinder, cone, ball or ring that a spline is.";

pub(super) const EXAMPLES: &[Example] =
    &[pipeline::EXAMPLE, milling::EXAMPLE, tapers::EXAMPLE, gasket_file::EXAMPLE, ball_stud::EXAMPLE];

/// The colours of the groups, in the order in which they are found.
const COLOURS: [Look; 5] = [Look::Blue, Look::Green, Look::Yellow, Look::Red, Look::White];

/// For each surface the number of its group: surfaces that the kernel calls the same share one, numbered as they come.
fn groups(surfaces: &[Surface]) -> Vec<usize> {
    let mut first: Vec<&Surface> = Vec::new();
    let mut numbers = Vec::new();
    for surface in surfaces {
        let found = first.iter().position(|known| known.same(surface).is_some());
        numbers.push(found.unwrap_or(first.len()));
        if found.is_none() {
            first.push(surface);
        }
    }
    numbers
}
