// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a user can get wrong with drawings: an error that says what is wrong, or ink of numbers. Never a panic, an
//! endless call or a picture with lines that go nowhere.

mod random;
mod sheets;
mod views;

use drawing::{Ink, Page};
use num::Vec2;

/// Every line, word and black area is made of numbers; and a sheet of it becomes files.
#[track_caller]
pub fn sound(ink: &Ink) {
    let number = |p: Vec2| p.x.is_finite() && p.y.is_finite();
    let curve = |s: &geom::Segment| {
        let [a, b] = [s.start_point(), s.end_point()];
        assert!([a.x, a.y, a.z, b.x, b.y, b.z].iter().all(|x| x.is_finite()), "a line that goes nowhere: {s:?}");
    };
    ink.strokes.iter().for_each(|stroke| curve(&stroke.curve));
    ink.fills.iter().flat_map(|fill| fill.borders.iter().flatten()).for_each(curve);
    for words in &ink.words {
        assert!(
            number(words.at) && words.angle.is_finite() && words.height > 0.0 && words.height.is_finite(),
            "{words:?}"
        );
    }
}

/// The page with this ink as SVG, PDF and DXF: each is an error, or has no number that is none.
pub fn files(ink: Ink) -> usize {
    let page = Page { size: Vec2::new(420.0, 297.0), ink, group: 0.5, title: "t".into() };
    let mut made = 0;
    for file in [drawing::svg::write(&page), drawing::dxf::write(&page)].into_iter().flatten() {
        let text = String::from_utf8(file).unwrap();
        assert!(!text.contains("NaN") && !text.contains("inf\"") && !text.contains("inf "), "{text}");
        made += 1;
    }
    made + usize::from(drawing::pdf::write(&[page]).is_ok())
}

/// A call that has to fail, with its name and a word that its error must contain.
pub type Row<'a> = (&'a str, Box<dyn Fn() -> Result<(), num::Error> + 'a>, &'a str);

/// Every row gives an error with its word.
pub fn table(rows: Vec<Row>) {
    let mut wrong = Vec::new();
    for (name, call, word) in rows {
        match call() {
            Ok(()) => wrong.push(format!("{name}: no error")),
            Err(error) if !error.to_string().contains(word) => {
                wrong.push(format!("{name}: \"{error}\" without \"{word}\""));
            }
            Err(_) => {}
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
