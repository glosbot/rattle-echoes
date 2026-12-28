// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The large parts on the board, each at a place that was chosen by hand.

use super::board::{Board, USB_DEGREES};
use super::catalogue::{controller, mode, satellite_antenna, usb};
use super::switch::Switch;
use crate::clearance::Prism;
use crate::flat::{DRAWER, Ray, Span, Xy, both_sides, circle};

/// The two sides of the board.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    /// Toward the Face.
    Top,
    /// Toward the Lid.
    Bottom,
}

impl Side {
    /// The other one.
    pub fn other(self) -> Side {
        match self {
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
        }
    }
}

/// What a part is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// The controller.
    Controller,
    /// The USB-C socket.
    Usb,
    /// The housing of the switch.
    Switch,
    /// One of its pins, where it comes out of the board.
    SwitchPin,
    /// The antenna for satellites.
    SatelliteAntenna,
}

/// A part on the board.
#[derive(Clone, Debug)]
pub struct Part {
    /// What it is.
    pub kind: Kind,
    /// On which side it is.
    pub side: Side,
    /// Itself.
    pub body: Prism,
    /// The place on the board that it needs for itself.
    pub courtyard: Vec<Xy>,
}

impl Part {
    /// How high it is.
    pub fn height(&self) -> f64 {
        self.body.z[1] - self.body.z[0]
    }

    /// Whether both belong to the same thing that is bought.
    pub fn is_with(&self, other: &Part) -> bool {
        let owner = |part: &Part| if part.kind == Kind::SwitchPin { Kind::Switch } else { part.kind };
        owner(self) == owner(other)
    }
}

/// The controller. Its antenna lies over the notch of the board.
pub mod module {
    use super::{Board, DRAWER, Span, Xy, both_sides, controller};

    /// It begins at the straight edge of the board, and lies in the middle of the ray to the USB socket.
    pub fn along(board: &Board) -> Span {
        [board.chord, board.chord + controller::LENGTH]
    }

    /// Its antenna, along the same ray.
    pub fn antenna(board: &Board) -> Span {
        [board.chord, board.chord + controller::ANTENNA]
    }

    /// The square with its pads: where its middle is on that ray.
    pub fn pads_middle(board: &Board) -> f64 {
        antenna(board)[1] + (controller::LENGTH - controller::ANTENNA) / 2.0
    }

    /// That square.
    pub fn pads(board: &Board) -> Vec<Xy> {
        let (middle, half) = (pads_middle(board), controller::PADS / 2.0);
        DRAWER.rectangle(both_sides(half), [middle - half, middle + half])
    }

    /// Each of its pads. Those at the four edges are drawn as strips.
    pub fn each_pad(board: &Board) -> Vec<Vec<Xy>> {
        let (middle, half) = (pads_middle(board), controller::PADS / 2.0);
        let (deep, [pitch, size]) = (controller::EDGE_PAD, controller::MIDDLE_PADS);
        let [whole, low, high] = [both_sides(half), [-half, -half + deep], [half - deep, half]];
        let up = |[from, to]: Span| [middle + from, middle + to];
        let mut pads = vec![
            DRAWER.rectangle(whole, up(high)),
            DRAWER.rectangle(whole, up(low)),
            DRAWER.rectangle(low, up(whole)),
            DRAWER.rectangle(high, up(whole)),
        ];
        let around = |place: i32| [f64::from(place) * pitch - size / 2.0, f64::from(place) * pitch + size / 2.0];
        for d in -1..=1 {
            pads.extend((-1..=1).map(|t| DRAWER.rectangle(around(d), up(around(t)))));
        }
        pads
    }
}

/// The two pegs of the USB socket, seen from the front.
pub fn usb_pegs(board: &Board) -> [Xy; 2] {
    let [aside, behind] = usb::PEGS;
    both_sides(aside).map(|s| Ray::at(USB_DEGREES).place(board.usb_edge - behind, s))
}

/// The ray on which the antenna for satellites lies. It is at the bail, so on top when one wears the pendant.
pub fn satellite_ray() -> Ray {
    Ray::at(97.0)
}

/// So far above the board a pin of the switch may stand out after it is cut off [D].
pub const PIN_LEFT: f64 = 1.0;

/// All large parts in their order.
pub fn place(board: &Board, switch: &Switch) -> Vec<Part> {
    /// Around the body of the controller and around the pad of a pin.
    const AROUND: f64 = 0.25;
    let [bottom, top] = board.z;
    let mut parts = Vec::new();
    let mut add = |kind, side, outline: Vec<Xy>, height: f64, courtyard: Option<Vec<Xy>>| {
        let z = if side == Side::Top { [top, top + height] } else { [bottom - height, bottom] };
        let courtyard = courtyard.unwrap_or_else(|| outline.clone());
        parts.push(Part { kind, side, body: Prism::new(outline, z), courtyard });
    };

    let across = both_sides(controller::WIDTH / 2.0);
    let [start, end] = module::along(board);
    add(
        Kind::Controller,
        Side::Bottom,
        DRAWER.rectangle(across, [start, end]),
        controller::HEIGHT,
        Some(DRAWER.rectangle(
            both_sides(controller::WIDTH / 2.0 + AROUND),
            [module::antenna(board)[1] - AROUND, end + AROUND],
        )),
    );

    let socket = |width: f64, length: f64| {
        Ray::at(USB_DEGREES).rectangle([board.usb_edge - length, board.usb_edge], both_sides(width / 2.0))
    };
    let [width, length] = usb::COURTYARD;
    add(Kind::Usb, Side::Top, socket(usb::WIDTH, usb::LENGTH), usb::HEIGHT, Some(socket(width, length)));

    add(Kind::Switch, Side::Bottom, switch.housing.prism(switch.ray).outline, mode::HEIGHT, None);
    for pin in &switch.pins {
        add(Kind::SwitchPin, Side::Top, circle(pin.at, pin.pad + AROUND, 24), PIN_LEFT, None);
    }

    let [along, inward] = satellite_antenna::KEEP_OUT;
    let free = satellite_ray().rectangle([board.radius - inward, board.radius + 0.01], both_sides(along / 2.0));
    add(Kind::SatelliteAntenna, Side::Top, free, satellite_antenna::HEIGHT, None);
    parts
}
