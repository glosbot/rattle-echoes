// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The one line around the car. `form::line` is its height; here is what lies on it: the light at both ends of the car,
//! which runs a little way onto the sides and tapers there into the edge of the shoulder, and the seam between the bonnet
//! and the wings, which goes on from the tip of the light to the door. Every panel at the line takes its edge from here.

use crate::drawing::Drawing;
use crate::form::line;
use crate::plan::{GAP, LIGHT, TAPER};

/// The gap between the light and the panels beside it.
const SLOT: f64 = 2.5;
/// Half of the space of the light, and half of the seam behind its tip.
const WIDE: f64 = LIGHT / 2.0 + SLOT;
const NARROW: f64 = GAP / 2.0;
/// Where the edges of the light begin to come together they bend with this radius.
const SOFT: f64 = 500.0;

/// Where the front lamps end on the side, at a height: half a gap before the front edge of the wing.
pub fn lamp_end(z: f64) -> f64 {
    -615.0 + 0.72 * (z - 960.0)
}

/// Where the rear lamps end on the side: a part of the edge of the quarter panel.
pub fn tail_end(z: f64) -> f64 {
    3_868.0 + 0.2 * (z - 1_050.0)
}

/// Where the light leaves the band on the side of the car, and where its space ends: at the front (`ahead` is -1) or at
/// the rear.
pub fn taper(ahead: f64) -> (f64, f64) {
    let start = if ahead < 0.0 { lamp_end(line(-550.0) - WIDE) + GAP } else { tail_end(line(3_870.0) - WIDE) };
    (start, start - ahead * TAPER)
}

/// The space of the light in the side view, smaller by `less` at its edges: from far ahead of the car to the tip.
fn space(ahead: f64, less: f64) -> Drawing {
    let (start, end) = taper(ahead);
    let far = start + ahead * 700.0;
    let part = ((WIDE - less - 0.4) / (WIDE - NARROW)).min(1.0);
    let half = WIDE - less - (WIDE - NARROW) * part;
    let tip = start + (end - start) * part;
    let edge = |up: f64| {
        let high = |x: f64, by: f64| line(x) + up * by;
        [
            (far, high(far, WIDE - less), 0.0),
            (start, high(start, WIDE - less), SOFT),
            (tip, high(tip, half), 0.95 * half),
        ]
    };
    let mut corners = edge(1.0).to_vec();
    corners.extend(edge(-1.0).iter().rev());
    Drawing::Corners(corners)
}

/// The space of the light, for the panels around it.
pub fn light_space(ahead: f64) -> Drawing {
    space(ahead, 0.0)
}

/// The light itself.
pub fn light(ahead: f64) -> Drawing {
    space(ahead, SLOT)
}

/// The edge of a panel at the front of the line, from the front to the place `to`: above the line for the bonnet (`up`
/// is 1), below it for the wing (-1). Its last corner has the radius `last`.
pub fn front_edge(up: f64, to: f64, last: f64) -> Vec<(f64, f64, f64)> {
    let (start, end) = taper(-1.0);
    let far = start - 700.0;
    vec![
        (far, line(far) + up * WIDE, 0.0),
        (start, line(start) + up * WIDE, if up > 0.0 { SOFT } else { 0.0 }),
        (end, line(end) + up * NARROW, SOFT),
        (to, line(to) + up * NARROW, last),
    ]
}
