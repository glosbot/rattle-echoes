// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The ways of the two antenna cables, 1.13 mm thick, from the lower board to the antennas on the wall of the bore.
//!
//! The Wi-Fi cable goes the long way round: under the lower board against the clock to 290°, there up along the wall,
//! and on above the antennas to its feed. The Lid and the shell get a groove where it would touch them. The numbers were
//! chosen for this design [D]; whether the cable disturbs the radio is not measured.

use crate::changes::Change;
use crate::contract::Entry;
use crate::flat::{Span, Xy, Xyz, angle_of, arc, polar};
use crate::shapes::Shape;
use cad::Result;

/// The height of the way under the board: 0.335 over the ring of the Lid and 0.415 under the controller.
const UNDER: f64 = -2.0;
/// Its distance from the axis there.
const UNDER_AWAY: f64 = 33.10;
/// Between these angles it lies in a groove of the shell, further outside.
const IN_BORE: Span = [219.0, 235.0];
const IN_BORE_AWAY: f64 = 34.0;
/// So many degrees it takes to get there and back.
const RAMP: f64 = 2.0;
/// Here it climbs.
const CLIMB: f64 = 290.0;
/// The way above: over both antennas and under the mask. The bore becomes narrower there.
const ABOVE: f64 = 10.9;
const ABOVE_AWAY: f64 = 32.60;
/// Here it comes down to the feed of the antenna, whose height is an estimate.
const DROP: f64 = 361.5;
const FEED: f64 = 0.7;

/// The way of the Wi-Fi cable.
pub fn wifi(radio: Entry) -> Result<Vec<Xyz>> {
    let [x, y] = radio.span("wifi_coax.route_xy.0")?;
    let start = angle_of([x, y]);
    let [from, to] = IN_BORE;
    let mut way = vec![[x, y, UNDER]];
    way.extend(round(UNDER_AWAY, [start, from - RAMP], UNDER, 1.0));
    way.extend(round(IN_BORE_AWAY, IN_BORE, UNDER, 1.0));
    way.extend(round(UNDER_AWAY, [to + RAMP, CLIMB], UNDER, 1.0));
    way.push(lifted(polar(ABOVE_AWAY, CLIMB), UNDER));
    way.extend(round(ABOVE_AWAY, [CLIMB, DROP], ABOVE, 3.0));
    way.push(lifted(polar(ABOVE_AWAY, DROP), FEED));
    Ok(way)
}

/// The way of the GNSS cable, in the gap between the upper board and the bore.
pub fn gnss(radio: Entry) -> Result<Vec<Xyz>> {
    const HEIGHT: f64 = 6.85;
    const AWAY: f64 = 32.7;
    const TURN: f64 = 287.0;
    const FEED: Span = [292.5, 3.05];
    let route = radio.outline("gnss_coax.route_xy")?;
    let mut way: Vec<Xyz> = route.into_iter().take(3).map(|point| lifted(point, HEIGHT)).collect();
    way.push(lifted(polar(AWAY, TURN), HEIGHT));
    way.extend(round(AWAY, [TURN, FEED[0]], FEED[1], 1.0));
    Ok(way)
}

fn round(away: f64, degrees: Span, z: f64, step: f64) -> impl Iterator<Item = Xyz> {
    arc([0.0, 0.0], away, degrees, step).into_iter().map(move |point| lifted(point, z))
}

fn lifted([x, y]: Xy, z: f64) -> Xyz {
    [x, y, z]
}

/// The part of the way under the board between two angles, both included.
fn under(way: &[Xyz], [from, to]: Span) -> Vec<Xyz> {
    let there = |[x, y, z]: &Xyz| {
        let angle = angle_of([*x, *y]);
        (z - UNDER).abs() < 1e-9 && from <= angle && angle <= to
    };
    way.iter().copied().filter(there).collect()
}

/// The groove in the bore of the shell. Of its wall 3.8 mm are left.
pub fn groove_in_bore(wifi: &[Xyz]) -> Change {
    let way = under(wifi, [IN_BORE[0] - RAMP - 1.0, IN_BORE[1] + RAMP + 1.0]);
    Change::remove("Wi-Fi coax groove in the bore wall", Shape::Wire(way, 0.70))
}

/// The grooves in the pieces of the Lid that stand in the way.
pub fn reliefs(wifi: &[Xyz]) -> Result<[Change; 4]> {
    let relief = |name: &str, degrees: Span, radius: f64| {
        let mut way = under(wifi, degrees);
        // The cable climbs where the way under the board ends, so the last groove goes up a little.
        if name == "fence corner"
            && let Some([x, y, z]) = way.last().copied()
        {
            way.push([x, y, z + 0.8]);
        }
        Change::remove(format!("Wi-Fi coax relief: {name}"), Shape::Wire(way, radius))
    };
    Ok([
        relief("USB shelf edge", [155.0, 166.0], 0.765),
        relief("tail block notch", [215.0, 231.0], 0.70),
        relief("slide post channel", [258.0, 273.0], 0.70),
        relief("fence corner", [284.0, 290.5], 0.75),
    ])
}
