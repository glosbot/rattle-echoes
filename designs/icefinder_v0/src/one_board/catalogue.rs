// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The bought parts of the one board, in millimetres. `[SUP]` comes from the supplier's drawing, `[D]` was decided for this
//! design, `[EST]` is an estimate.

use crate::flat::{Span, Xy};

/// The controller, an ESP32-S3-MINI-1 with its antenna printed on it [SUP].
pub mod controller {
    /// Across the ray of the USB socket.
    pub const WIDTH: f64 = 15.4;
    /// Along that ray.
    pub const LENGTH: f64 = 20.5;
    /// Its height.
    pub const HEIGHT: f64 = 2.4;
    /// So much of its length is antenna. No board and no copper may be near that end.
    pub const ANTENNA: f64 = 5.05;
    /// The pads cover a square of this size.
    pub const PADS: f64 = 14.0;
    /// How far the pads at the edge of that square reach inward.
    pub const EDGE_PAD: f64 = 0.8;
    /// In the middle are three by three more pads: from one to the next, and the size of each.
    pub const MIDDLE_PADS: [f64; 2] = [1.7, 1.2];
}

/// The USB-C socket GCT USB4110-GF-A [SUP].
pub mod usb {
    use super::Xy;
    /// Across its ray.
    pub const WIDTH: f64 = 8.94;
    /// Along its ray.
    pub const LENGTH: f64 = 7.35;
    /// Its height.
    pub const HEIGHT: f64 = 3.26;
    /// The middle of the opening lies so high above the board.
    pub const AXIS: f64 = 1.68;
    /// What it needs on the board: across and along [EST].
    pub const COURTYARD: Xy = [11.4, 8.6];
    /// Its two pegs: so far to both sides, so far behind its front.
    #[allow(clippy::approx_constant)] // A measure from the data sheet, not a turn.
    pub const PEGS: Xy = [2.89, 6.28];
    /// The hole for a peg, as a radius.
    pub const PEG_HOLE: f64 = 0.65 / 2.0;
}

/// The switch of the MODE button: HCTL TC-6615-9.5-260G or, with the same footprint, ALPS SKHHLSA010 [SUP]. It lies
/// under the board, and one presses it from the side.
pub mod mode {
    use super::Span;
    /// The middle of the plunger lies so far below the board.
    pub const AXIS: f64 = 4.0;
    /// From the row of its contacts to the tip of the plunger.
    pub const TIP: f64 = 8.35;
    /// From that row to the front of the housing.
    pub const FRONT: f64 = 2.7;
    /// From that row to the back of the housing.
    pub const REAR: f64 = 4.0;
    /// Half of its bracket, with its tolerance.
    pub const HALF: f64 = 7.5 / 2.0 + 0.2;
    /// The tabs of the bracket reach so far down from the board.
    pub const HEIGHT: f64 = 7.4;
    /// The radius of the plunger. The one of ALPS is thinner.
    pub const PLUNGER: f64 = 3.5 / 2.0;
    /// So far one presses it.
    pub const TRAVEL: f64 = 0.25;
    /// The contacts and the legs of the bracket: how far to both sides, how far behind the row of contacts, and the
    /// diameters of hole and pad. The pads of the legs are smaller than the drawing says, to keep off the edge [D].
    pub const PINS: [(f64, f64, Span); 2] = [(4.5 / 2.0, 0.0, [1.0, 1.75]), (7.0 / 2.0, 2.5, [1.3, 1.9])];
}

/// The antenna for satellites, a chip Pulse W3011 [SUP].
pub mod satellite_antenna {
    use super::Xy;
    /// Along the edge of the board, and inward.
    pub const SIZE: Xy = [3.2, 1.6];
    /// Its height.
    pub const HEIGHT: f64 = 1.1;
    /// Along the edge and inward nothing else may be here.
    pub const KEEP_OUT: Xy = [4.0, 4.25];
}

/// The screw M2 × 4 with a pan head, ISO 7045 [SUP].
pub mod screw {
    /// The radius of its head.
    pub const HEAD: f64 = 4.0 / 2.0;
    /// The height of its head.
    pub const HEAD_HEIGHT: f64 = 1.6;
    /// Its length below the head.
    pub const LENGTH: f64 = 4.0;
    /// The radius of its thread.
    pub const THREAD: f64 = 1.0;
}

/// A brass insert M2 × 3, pressed in with heat [SUP].
pub mod insert {
    /// Its radius.
    pub const RADIUS: f64 = 3.6 / 2.0;
    /// Its length.
    pub const LENGTH: f64 = 3.0;
    /// The radius of the hole for it.
    pub const HOLE: f64 = 3.2 / 2.0;
    /// The depth of that hole.
    pub const HOLE_DEPTH: f64 = 4.0;
}

/// The coil for NFC under the battery, Abracon ANFCA-2515-A02 with its ferrite [SUP].
pub mod coil {
    use super::Xy;
    /// Along the battery and across.
    pub const SIZE: Xy = [25.0, 15.0];
    /// Its thickness.
    pub const THICKNESS: f64 = 0.22;
}

/// The wires on the bridge over the drawer, as diameters. The thick ones lie below, the thin ones on them.
pub mod wires {
    /// Two leads of the battery.
    pub const BATTERY: f64 = 1.0;
    /// Two wires of the power switch.
    pub const SWITCH: f64 = 0.7;
    /// Two leads of the coil.
    pub const COIL: f64 = 0.3;
    /// Air between two that lie side by side.
    pub const BETWEEN: f64 = 0.2;
}
