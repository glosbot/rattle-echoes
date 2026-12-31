// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wrong input of every module that `echoes_kernel` hands on: an error that says what is wrong, never a panic, a call
//! without end or a wrong answer.

mod drawing;
mod edits;
mod letters;
mod offsets;
mod random;
mod shapes_;
mod solver;

use num::{Result, Vec3};
use sketch::{Curve, CurveKind, Drawing};

/// Numbers that a user can get wrong where a size or a place is wanted.
pub const BAD: [f64; 6] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 1e12];

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// Checks one row of a table: the call is refused, and the text of the error says why.
#[track_caller]
pub fn refused<T>(name: &str, result: Result<T>, word: &str) {
    match result {
        Ok(_) => panic!("{name}: an answer for wrong input"),
        Err(error) => assert!(error.text.contains(word), "{name}: `{}` does not say `{word}`", error.text),
    }
}

/// A square of 10 by 8 mm.
pub fn square() -> Drawing {
    let mut drawing = Drawing::default();
    let places = [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(10.0, 8.0, 0.0), v(0.0, 8.0, 0.0)];
    sketch::shapes::outline(&mut drawing, &places, true).expect("a square");
    drawing
}

/// Calls something on a fresh square; the refused call must leave it as it was.
#[track_caller]
pub fn untouched<T>(name: &str, word: &str, call: impl FnOnce(&mut Drawing) -> Result<T>) {
    let mut drawing = square();
    refused(name, call(&mut drawing), word);
    assert!(drawing == square(), "{name}: the drawing changed");
}
