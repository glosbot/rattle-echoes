// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Simpler curve near a curve.

mod guitar;
mod shelter;
mod tent;
mod trail;

use crate::Example;
use echoes_kernel::curve::{Curve, Segment, Spline};
use std::sync::Arc;

pub(super) const ABOUT: &str = "Lays a smooth curve near many points, or makes a curve or surface with fewer control \
                                points, never farther from the given one than a tolerance.";

pub(super) const EXAMPLES: &[Example] = &[guitar::EXAMPLE, shelter::EXAMPLE, trail::EXAMPLE, tent::EXAMPLE];

/// A whole spline as a piece of a curve.
fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}
