// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far a border goes on.

use super::super::SAME;
use geom::Surface;
use num::Vec3;
use std::fmt;

/// How far a border goes on.
#[derive(Clone, Copy)]
pub(crate) enum Reach<'a> {
    /// So many millimetres.
    Far(f64),
    /// Until it comes to this surface.
    To(&'a Surface),
}

impl fmt::Display for Reach<'_> {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Reach::Far(distance) => write!(out, "by {distance} mm"),
            Reach::To(_) => write!(out, "until it reaches another face"),
        }
    }
}

/// What comes of a way to a surface.
pub(super) enum Until {
    /// It arrives after so many millimetres.
    There(f64),
    Never,
    /// It begins on the surface.
    Already,
    /// The surface on which the way runs has an end before.
    Ends,
}

/// The longest way that is walked, in millimetres.
const LONGEST: f64 = 1e6;
/// The most looks on a way, and at the end of it.
const LOOKS: usize = 400;

/// When a way first comes to a surface. No surface is nearer than the nearest place of it: as far as that one can always
/// go on (Hart, "Sphere tracing", 1996). From where both are straight enough one step more leads through it.
pub(super) fn until(place: &dyn Fn(f64) -> Option<Vec3>, to: &Surface) -> Until {
    let above = |far: f64| Some(to.nearest(place(far)?).distance);
    let Some(first) = above(0.0) else { return Until::Ends };
    if first.abs() <= SAME {
        return Until::Already;
    }
    let (mut far, mut last) = (0.0, first);
    for _ in 0..LOOKS {
        // Straight on from here
        let hair = 1e-4 * last.abs();
        let slope = above(far + hair).map(|next| (next - last) / hair);
        if let Some(ahead) = slope.map(|slope| -last / slope).filter(|ahead| *ahead > 0.0 && *ahead < LONGEST) {
            let beyond = far + ahead * 1.01;
            if above(beyond).is_some_and(|other| other * last <= 0.0)
                && let Some(there) = between(&above, far, beyond)
            {
                return Until::There(there);
            }
        }
        far += last.abs();
        if far > LONGEST {
            return Until::Never;
        }
        match above(far) {
            None => return Until::Ends,
            Some(next) if next * first <= 0.0 || next.abs() < 1e-3 * SAME => {
                // The digits of the nearest place have led a hair beyond it
                let low = far - last.abs();
                return between(&above, low, far + SAME).map_or(Until::Never, Until::There);
            }
            Some(next) => last = next,
        }
    }
    Until::Never
}

/// The place between two others at which the way passes through the surface, when it does so there.
fn between(above: &dyn Fn(f64) -> Option<f64>, mut low: f64, mut high: f64) -> Option<f64> {
    let (mut first, mut last) = (above(low)?, above(high)?);
    if first * last > 0.0 {
        return None;
    }
    let mut middle = high;
    for step in 0..LOOKS {
        middle = if step % 3 == 2 { (low + high) / 2.0 } else { low + (high - low) * (first / (first - last)) };
        let there = above(middle)?;
        if there == 0.0 || high - low < 1e-15 * (1.0 + high) || there.abs() < 1e-13 {
            break;
        }
        if there * first > 0.0 { (low, first) = (middle, there) } else { (high, last) = (middle, there) }
    }
    // Beside the border of a spline the side changes without a way through
    (above(middle)?.abs() < 1e-3 * SAME).then_some(middle)
}
