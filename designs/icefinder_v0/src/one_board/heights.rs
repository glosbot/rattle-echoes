// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How high a part may be, on each side of the board.

use super::board::{AIR, Board, USB_DEGREES};
use super::obstacles::plate_outline;
use super::parts::Side;
use crate::base::Base;
use crate::clearance::gap;
use crate::flat::{Ray, Xy, both_sides, circle, radius_of, ring_piece};
use cad::Result;

/// Where parts have to be lower.
#[derive(Clone, Debug)]
pub enum Under {
    /// From this distance to the axis on.
    Beyond(f64),
    /// Inside an outline, and so far around it.
    Outline(Vec<Xy>, f64),
}

/// The greatest heights on one side of the board.
#[derive(Clone, Debug)]
pub struct Heights {
    /// Where nothing special is.
    pub usual: f64,
    /// The places where it is less.
    pub lower: Vec<(Under, f64)>,
}

impl Heights {
    /// How high a part with this outline may be.
    pub fn above(&self, outline: &[Xy]) -> f64 {
        let is_there = |under: &Under| match under {
            Under::Beyond(radius) => outline.iter().any(|corner| radius_of(*corner) >= *radius),
            Under::Outline(other, around) => gap(outline, other) < *around,
        };
        let lower = self.lower.iter().filter(|(under, _)| is_there(under));
        lower.map(|(_, height)| *height).fold(self.usual, f64::min)
    }

    /// The heights on one side.
    pub fn plan(side: Side, board: &Board, base: &Base) -> Result<Heights> {
        match side {
            Side::Top => above(board.z[1], base),
            Side::Bottom => below(board.z[0], base),
        }
    }
}

/// Between the board and what carries the lights.
fn above(top: f64, base: &Base) -> Result<Heights> {
    let ring = base.at("sleeve.ring")?.number("R.0")? - AIR;
    let under_ring = base.number("z_stack.z_sleeve_ring_rear")? - AIR - top;
    let under_bridge = base.number("z_stack.z_bridge_bed")? - AIR - top;
    let mut lower = vec![
        (Under::Beyond(ring), under_ring),
        (Under::Outline(plate_outline(base)?, AIR), under_bridge),
        (Under::Outline(base.at("bridge.leg4")?.outline("")?, AIR), under_bridge),
        (Under::Outline(base.at("bridge.wire_arm")?.outline("")?, AIR), under_bridge),
    ];
    let pins = base.at("bridge.seat3_pins")?;
    for middle in pins.outline("xy")? {
        let around = circle(middle, pins.number("pad_d")? / 2.0 + AIR, 36);
        lower.push((Under::Outline(around, 0.0), pins.number("z_tip")? - AIR - top));
    }
    let sockets = base.at("sleeve.sockets")?;
    let [inner, outer] = sockets.span("R")?;
    let half = sockets.number("w_EST")? / 2.0 + AIR;
    for degrees in sockets.numbers("deg")? {
        let around = Ray::at(degrees).rectangle([inner - AIR, outer + AIR], both_sides(half));
        lower.push((Under::Outline(around, 0.0), sockets.number("z.0")? - AIR - top));
    }
    Ok(Heights { usual: base.number("z_stack.z_old_top_inner_envelope")? - top, lower })
}

/// Between the board and the Lid.
fn below(bottom: f64, base: &Base) -> Result<Heights> {
    /// Around a piece of a ring, in degrees.
    const BESIDE: f64 = 0.6;
    let over_ring_piece = |name: &str| -> Result<(Under, f64)> {
        let piece = base.at(name)?;
        let [from, to] = piece.span("deg")?;
        let around = ring_piece([piece.number("R.0")? - AIR, base.bore], [from - BESIDE, to + BESIDE]);
        Ok((Under::Outline(around, 0.0), bottom - (piece.number("z.1")? + AIR)))
    };
    let tongue = base.at("lid.usb_tongue")?;
    let r = [tongue.number("r_in")? - AIR, base.bore];
    let wing = Ray::at(USB_DEGREES).rectangle(r, both_sides(tongue.number("wing_s")? + AIR));
    Ok(Heights {
        usual: bottom - (base.lid_face + AIR),
        lower: vec![
            (Under::Beyond(base.lip[0] - AIR), bottom - (base.lip_top + AIR)),
            over_ring_piece("lid.rib")?,
            over_ring_piece("latch.shell_guide")?,
            (Under::Outline(wing, 0.0), bottom - (tongue.number("wing_z_top")? + AIR)),
        ],
    })
}
