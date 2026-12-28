// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions of areas from lines, arcs, ellipses and splines, straight and with a taper.

mod cases;
mod corners;
mod curves;
mod ends;
mod events;
mod gaps;
mod outlines;
mod plate;
mod random;
#[allow(dead_code)]
#[path = "../steps/sound.rs"]
mod sound;
mod tapers;
mod touch;
mod vanish;
mod walls;
