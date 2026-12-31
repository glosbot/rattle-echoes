// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The flanged bearing housing that is cut in five ways, and how large its cut faces are.

use crate::draw::rod;
use echoes_kernel::{Body, Result, Shapes, Vec3, cut, join};
use std::f64::consts::{PI, TAU};

/// Radii of the flange, the hub, the rim below and the seats of the bearings.
pub(super) const FLANGE: f64 = 66.0;
pub(super) const HUB: f64 = 26.0;
pub(super) const RIM: f64 = 24.0;
pub(super) const SEAT: f64 = 19.0;
/// Heights: the rim reaches down to `LOW`, the flange lies between 0 and `THICK`, the hub ends at `TOP`.
pub(super) const LOW: f64 = -5.0;
pub(super) const THICK: f64 = 14.0;
pub(super) const TOP: f64 = 70.0;
pub(super) const DEEP: f64 = 16.0;
/// The circle of the screw holes, and the angle from the x axis to the hole at the right that lies in front.
pub(super) const PITCH: f64 = 50.0;
pub(super) const LEAN: f64 = TAU / 10.0;
/// Where the stepped cut jogs, and where the broken-out place ends.
pub(super) const JOG: f64 = 28.0;
pub(super) const BREAK: f64 = 33.0;
/// The cut faces of one screw hole with its counterbore, and of the oil hole.
pub(super) const SCREW: f64 = 11.0 * 9.0 + 16.0 * 5.0;
pub(super) const OIL: f64 = 6.0;
/// The housing with its axis along z. One of the five screw holes lies on the x axis at the left.
pub(super) fn housing(shapes: &mut Shapes, bore: f64) -> Result<Body> {
    let mut bar =
        |x: f64, y: f64, low: f64, high: f64, r: f64| rod(shapes, Vec3::new(x, y, low), Vec3::new(x, y, high), r);
    let solid = [bar(0.0, 0.0, LOW, TOP, RIM)?, bar(0.0, 0.0, 0.0, THICK, FLANGE)?, bar(0.0, 0.0, 5.0, TOP, HUB)?];
    let mut tools = vec![
        bar(0.0, 0.0, LOW - 5.0, TOP + 5.0, bore)?,
        bar(0.0, 0.0, LOW - 5.0, THICK, SEAT)?,
        bar(0.0, 0.0, TOP - DEEP, TOP + 5.0, SEAT)?,
    ];
    for number in 0..5 {
        let (sin, cos) = (PI + TAU * f64::from(number) / 5.0).sin_cos();
        tools.push(bar(PITCH * cos, PITCH * sin, -5.0, THICK + 5.0, 5.5)?);
        tools.push(bar(PITCH * cos, PITCH * sin, THICK - 5.0, THICK + 5.0, 8.0)?);
    }
    let middle = Vec3::Z * ((TOP - DEEP + THICK) / 2.0);
    tools.push(rod(shapes, middle - Vec3::X * (HUB + 5.0), middle, OIL / 2.0)?);
    let body = join(shapes, &solid.iter().collect::<Vec<_>>())?;
    cut(shapes, &body, &tools.iter().collect::<Vec<_>>())
}

/// How large the cut faces are, from the sizes of the housing.
pub(super) fn expected(kind: &str, bore: f64) -> f64 {
    let hub = HUB * (TOP - THICK) - bore * (TOP - LOW) - (SEAT - bore) * (DEEP + THICK - LOW);
    let side = FLANGE * THICK + RIM * -LOW + hub;
    let left = side - SCREW - OIL * (HUB - bore);
    let near = PITCH * LEAN.sin();
    match kind {
        "Whole" => left + side,
        "Half" => side,
        "Stepped" => {
            left + side - (FLANGE - JOG) * THICK + ((FLANGE * FLANGE - near * near).sqrt() - JOG) * THICK - SCREW
        }
        "Turned" => left + side - SCREW,
        _ => (FLANGE - BREAK) * THICK - SCREW,
    }
}
