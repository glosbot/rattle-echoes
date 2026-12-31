// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wrong input to what `echoes_kernel` hands on from this crate: an error that says what is wrong, or a harmless value,
//! never a panic and never a call without end.

mod curves;
mod kit;
mod random;
mod shapes;
mod table;

/// Named calls with a word that the error of each has to contain.
#[test]
fn wrong_input_is_named() {
    let mut wrong = Vec::new();
    for (name, got, word) in table::rows() {
        match got {
            Some(text) if word.is_empty() || !text.contains(word) => wrong.push(format!("{name}: \"{text}\"")),
            None if !word.is_empty() => wrong.push(format!("{name}: accepted, expected \"{word}\"")),
            _ => {}
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every function with every wrong number and with curves and surfaces that are none: it comes back, and what it gives
/// back passes its own check (`kit::Sound`). The rows are called in turn; a panic names its row by the line.
#[test]
fn bad_numbers_and_bad_shapes_end() {
    for (name, call) in curves::rows().into_iter().chain(shapes::rows()) {
        println!("{name}");
        call();
    }
}

/// A frame that is given back passes its check, whatever numbers it was made of.
#[test]
fn frames_of_any_numbers() {
    let ordinary = [0.0, 1.0, -3.0];
    for x in kit::NUMBERS.into_iter().chain(ordinary) {
        for y in kit::NUMBERS.into_iter().chain(ordinary) {
            let (a, b) = (kit::v(x, y, 0.0), kit::v(y, 1.0, x));
            for frame in
                [geom::Frame::new(a, b, a), geom::Frame::new(b, a, b), geom::Frame::around(a, b)].into_iter().flatten()
            {
                // The origin is taken as it is
                let at_zero = geom::Frame { origin: num::Vec3::ZERO, ..frame };
                assert_eq!(at_zero.check(), Ok(()), "{x:e} {y:e}: {frame:?}");
            }
        }
    }
}
