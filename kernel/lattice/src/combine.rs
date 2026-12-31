// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two functions in space made into one.
//!
//! In all of them a value below 0 means material.

use num::Vec3;

/// Both together.
pub fn join(a: impl Fn(Vec3) -> f64 + Sync, b: impl Fn(Vec3) -> f64 + Sync) -> impl Fn(Vec3) -> f64 + Sync {
    move |p| a(p).min(b(p))
}

/// What both have in common.
pub fn common(a: impl Fn(Vec3) -> f64 + Sync, b: impl Fn(Vec3) -> f64 + Sync) -> impl Fn(Vec3) -> f64 + Sync {
    move |p| a(p).max(b(p))
}

/// The first without the second.
pub fn cut(a: impl Fn(Vec3) -> f64 + Sync, b: impl Fn(Vec3) -> f64 + Sync) -> impl Fn(Vec3) -> f64 + Sync {
    move |p| a(p).max(-b(p))
}

/// Both together, with the corner between them filled by a rounding of this radius. It is a true one where both functions
/// are distances and cross at a right angle; at other angles it is larger or smaller, but still smooth.
pub fn join_round(
    a: impl Fn(Vec3) -> f64 + Sync,
    b: impl Fn(Vec3) -> f64 + Sync,
    radius: f64,
) -> impl Fn(Vec3) -> f64 + Sync {
    move |p| {
        let (a, b) = (a(p), b(p));
        if a >= radius || b >= radius { a.min(b) } else { radius - (radius - a).hypot(radius - b) }
    }
}
