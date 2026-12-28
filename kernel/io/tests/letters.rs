// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The way from a font file to a drawn text, with an invented font. `font.py` made it.

mod letter_check;

use io::font::Library;
use letter_check::check;
use num::Vec2;
use sketch::letters::{Align, Place, Text, TextBox, draw, spots};
use std::path::PathBuf;

/// The A of this font is 1433 units high.
#[test]
fn a_text_in_an_invented_font() {
    let library = Library::read(&[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/font")]).unwrap();
    let face = library.face("Invented", false, false).unwrap();
    let place = TextBox {
        low: Vec2::ZERO,
        high: Vec2::new(100.0, 40.0),
        across: Align::Start,
        down: Align::End,
        mirrored: false,
        upside_down: false,
        angle: 0.0,
    };
    let text = |words: &str| Text { text: words.to_string(), height: 14.33, spacing: 0.0, place: Place::Box(place) };
    // 100 units are 1 mm. An H is two posts of 190 x 1433 and a bar of 720 x 169. The O starts 1400 + 4 behind it and has
    // a hole. The baseline is at the bottom.
    let drawn = draw(&text("HO"), &face).unwrap();
    check(&drawn.areas, "HO");
    let borders: Vec<usize> = drawn.areas.iter().map(|area| area.borders.len()).collect();
    assert_eq!(borders, [1, 2]);
    assert!((drawn.areas[0].size - (2.0 * 1.9 * 14.33 + 7.2 * 1.69)).abs() < 1e-9);
    let (low, high) = drawn.bounds.unwrap();
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a}, by hand {b}");
    near(low.x, 1.5);
    // The outer line of the O runs through the middle of its right side, 1410 from the origin.
    near(high.x, 14.04 + 14.1);
    // Pairs: A and V come 1.5 closer.
    let pair = spots(&text("AV"), &face).unwrap();
    near(pair[1].1.origin.x, 13.0 - 1.5);
    assert_eq!(draw(&text("é"), &face).unwrap_err(), num::Error::refused("the font has no letter for 'é'"));
}
