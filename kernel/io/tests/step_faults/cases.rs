// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! All bodies with their names.

use crate::{across, grooves, notes_a, notes_b, notes_c, notes_d, one_curve};
use body::{Body, Shapes};

type Make = fn(&mut Shapes) -> Body;

pub fn all() -> Vec<(&'static str, Make)> {
    let mut all = across::all();
    let own: Vec<(&'static str, Make)> =
        vec![("groove end", |shapes| grooves::short_end(shapes, -0.07, 0.014).unwrap())];
    all.extend(own);
    all.extend([notes_a::all(), notes_b::all(), notes_c::all(), notes_d::all(), one_curve::all()].concat());
    all
}
