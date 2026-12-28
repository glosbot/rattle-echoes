// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The switch of the MODE button. It is soldered under the board and stands out through the wall of the shell, so it
//! needs no wires.

use super::board::{AIR, Board};
use super::catalogue::mode;
use crate::base::Base;
use crate::clearance::Prism;
use crate::flat::{Ray, Span, Xy, both_sides};
use crate::parameters::PlanNumbers;
use crate::shapes::Shape;
use cad::Result;

/// The row of its contacts, as a distance from the axis [D]. With it the tip of the plunger comes to 41.0.
pub const CONTACTS: f64 = 32.65;
/// The rib behind the switch: its thickness, and half its width [D].
const RIB: Xy = [3.0, 3.0];

/// A box along the ray of the button, as wide to its left as to its right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Along the ray.
    pub r: Span,
    /// Half its width.
    pub half: f64,
    /// In height.
    pub z: Span,
}

impl Room {
    /// Seen from the front, and in height.
    pub fn prism(self, ray: Ray) -> Prism {
        Prism::new(ray.rectangle(self.r, both_sides(self.half)), self.z)
    }

    /// The same as a piece.
    pub fn shape(self, ray: Ray) -> Result<Shape> {
        Shape::block(ray, self.r, both_sides(self.half), self.z)
    }
}

/// One of its four pins. They come through the board, and are cut off above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    /// Its middle.
    pub at: Xy,
    /// The radius of its hole.
    pub hole: f64,
    /// The radius of its pad.
    pub pad: f64,
}

/// The switch, and the room that it needs in the shell and in the Lid.
#[derive(Clone, Debug)]
pub struct Switch {
    /// The direction in which it stands out.
    pub ray: Ray,
    /// The height of its plunger.
    pub axis: f64,
    /// Its housing with the bracket.
    pub housing: Room,
    /// Its plunger, along the ray.
    pub plunger: Span,
    /// Its pins, first the two contacts.
    pub pins: Vec<Pin>,
    /// The outer face of the field around the button.
    pub field: f64,
    /// Half the width of the slot for the plunger.
    pub slot: f64,
    /// The room for the housing in the wall of the shell, open to the rear.
    pub pocket: Room,
    /// The room under the housing in the Lid. Its floor holds the switch in place.
    pub recess: Room,
    /// What is taken off the ring of the Lid that goes into the bore.
    pub lip_cut: Room,
    /// The rib on the Lid behind the housing. It takes the force of the finger.
    pub rib: Room,
}

impl Switch {
    /// Finds its place under the board.
    pub fn plan(numbers: &PlanNumbers, board: &Board, base: &Base) -> Result<Switch> {
        let [bottom, top] = board.z;
        let ray = base.mode;
        let [rear, front] = [CONTACTS - mode::REAR, CONTACTS + mode::FRONT];
        let tabs = bottom - mode::HEIGHT;
        let shell_open = base.number("shell.z_cut_bottom")?;
        let (pocket_end, pocket_half) = (front + AIR, mode::HALF + AIR);
        let rib = rear - numbers.mode_backstop_gap;
        let pins = mode::PINS.into_iter().flat_map(|(aside, behind, [hole, pad])| {
            both_sides(aside).map(|s| Pin { at: ray.place(CONTACTS - behind, s), hole: hole / 2.0, pad: pad / 2.0 })
        });
        Ok(Switch {
            ray,
            axis: bottom - mode::AXIS,
            housing: Room { r: [rear, front], half: mode::HALF, z: [tabs, bottom] },
            plunger: [front, CONTACTS + mode::TIP],
            pins: pins.collect(),
            field: numbers.mode_boss_face_R,
            slot: (2.0 * mode::PLUNGER + 2.0 * AIR) / 2.0,
            pocket: Room { r: [base.bore, pocket_end], half: pocket_half, z: [shell_open, top + AIR] },
            recess: Room {
                r: [rear - AIR, pocket_end],
                half: pocket_half,
                z: [tabs - numbers.mode_holddown_gap, base.lid_face],
            },
            lip_cut: Room {
                r: [base.lip[0] - 0.3, base.lip[1] + 0.05],
                half: pocket_half,
                z: [base.lid_face, base.lip_top],
            },
            rib: Room { r: [rib - RIB[0], rib], half: RIB[1], z: [base.lid_face, bottom - AIR] },
        })
    }

    /// How far the button stands out of its field.
    pub fn proud(&self) -> f64 {
        self.plunger[1] - self.field
    }
}
