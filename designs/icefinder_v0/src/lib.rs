// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A round pendant with a relief of an iceberg on its Face, a ring of lights behind it, and a drawer. The controller
//! finds satellites and other pendants by radio. What it has to be, and what each setting does, stands in README.md.
//!
//! It starts from an older pendant with wired lights and buttons, called the base here. The printed parts of the base are
//! read as solids; the Lid and the shell are changed, a clear diffuser and a black mask are new, and mocks show what is
//! bought. There are three ways to build it:
//!
//! - `contract03`, the usual one: two boards, one with the controller on the Lid and one with the lights behind the Face
//!   (`two_boards`). Its sizes come from a contract between enclosure and boards.
//! - `s01_deltas`: the arrangement before it, one board beside the drawer (`one_board`).
//! - neither: the base without the bed of its controller.
//!
//! Lengths are in millimetres. Z runs along the axis: the Lid is at the bottom, the Face at the top.
//!
//! The design was first written in Python. Where a comment speaks of the original, it means that version: this one builds the
//! same bodies, and keeps its oddities.
//!
//! - `contract`, `base`: the files with numbers, and what is taken over from the base
//! - `parameters`, `model`: the settings, and the whole pendant
//! - `flat`, `shapes`, `clearance`: rays, outlines and pieces, and the air between them, worked out from numbers alone
//! - `solids`, `parts`, `step_import`, `looks`: bodies, components, imported parts and colours
//! - `changes`, `mocks`: steps that change a part, and bodies that stand for what is bought

mod base;
mod changes;
mod clearance;
mod contract;
mod flat;
mod looks;
mod mocks;
mod model;
mod one_board;
mod parameters;
mod parts;
mod shapes;
mod solids;
mod step_import;
mod two_boards;

pub use model::ICEFINDER_V0;

const BASE_REFERENCE: &str = include_str!("../data/contract/base_reference.json");
const BASE_IMPORT: &str = include_str!("../data/contract/base_import.json");
const CAD_PLAN: &str = include_str!("../data/contract/cad_plan_v03.json");
const INTERFACE: &str = include_str!("../data/contract/mechanical_interface.sha256");
const BOLT_A: &str = include_str!("../data/base_parts/bolt_a.step");
const BOLT_B: &str = include_str!("../data/base_parts/bolt_b.step");
const CENTRE_LED_BRIDGE: &str = include_str!("../data/base_parts/centre_led_bridge.step");
const DRAWER_BODY: &str = include_str!("../data/base_parts/drawer_body.step");
const FACE: &str = include_str!("../data/base_parts/face.step");
const LED_SLEEVE: &str = include_str!("../data/base_parts/led_sleeve.step");
const LID: &str = include_str!("../data/base_parts/lid.step");
const SEAT_3: &str = include_str!("../data/base_parts/seat_3.step");
const SEAT_DIFFUSER_3: &str = include_str!("../data/base_parts/seat_diffuser_3.step");
const SHELL: &str = include_str!("../data/base_parts/shell.step");

/// What lies beside this design: the numbers that it shares with its boards, and the printed parts of the base. Each with
/// its path, as the design asks for it, and its content.
pub const FILES: &[(&str, &str)] = &[
    ("data/contract/base_reference.json", BASE_REFERENCE),
    ("data/contract/base_import.json", BASE_IMPORT),
    ("data/contract/cad_plan_v03.json", CAD_PLAN),
    ("data/contract/mechanical_interface.sha256", INTERFACE),
    ("data/base_parts/bolt_a.step", BOLT_A),
    ("data/base_parts/bolt_b.step", BOLT_B),
    ("data/base_parts/centre_led_bridge.step", CENTRE_LED_BRIDGE),
    ("data/base_parts/drawer_body.step", DRAWER_BODY),
    ("data/base_parts/face.step", FACE),
    ("data/base_parts/led_sleeve.step", LED_SLEEVE),
    ("data/base_parts/lid.step", LID),
    ("data/base_parts/seat_3.step", SEAT_3),
    ("data/base_parts/seat_diffuser_3.step", SEAT_DIFFUSER_3),
    ("data/base_parts/shell.step", SHELL),
];
