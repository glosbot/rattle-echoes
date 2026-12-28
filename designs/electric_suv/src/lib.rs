// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An electric adventure SUV, built part by part from solids. `plan` holds the sizes that several parts need.

pub mod battery;
pub mod boots;
pub mod cabin;
pub mod chassis;
pub mod check;
pub mod doors;
pub mod drawing;
pub mod drive;
pub mod ends;
pub mod fairness;
pub mod file;
pub mod form;
pub mod ground;
pub mod held;
pub mod kit;
pub mod knuckle;
pub mod lift;
pub mod looks;
pub mod make;
pub mod panels;
pub mod pillars;
pub mod plan;
pub mod plates;
pub mod seam;
pub mod seats;
pub mod shell;
pub mod skin;
pub mod solids;
pub mod surfaces;
pub mod systems;
pub mod top;
pub mod trades;
pub mod trim;
pub mod wheels;
pub mod windows;

/// The title of the design.
pub const TITLE: &str = "Electric adventure SUV";

/// Two sentences about it.
pub const ABOUT: &str = "An electric SUV with five seats, put together from about three thousand solid parts, from the \
    cells of its battery to the seals behind its seams. It is an own design and a study, not a vehicle that anybody may \
    drive.";
