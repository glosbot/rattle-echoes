// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The letters. Expected places come from the sizes that the font states (a capital is 10 units high, the digits are
//! 6 units wide, two units of room), worked out by hand.

use drawing::font::{self, DESCENT, SPACING};
use drawing::{Anchor, Words};
use geom::Segment;
use num::Vec2;

/// Every character that a drawing needs.
const ALL: &str = concat!(
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~",
    "¡¢£¤¥¦§¨©ª«¬®¯°±²³´µ¶·¸¹º»¼½¾¿×÷ÆÐØÞßæðøþ",
    "ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖÙÚÛÜÝàáâãäåçèéêëìíîïñòóôõöùúûüýÿ",
    "‐–—‘’‚“”„•…€ΔΣΩμπ−≈≠≤≥∠↔→⌀∅⌴⌵↧□⌒⌓⏤⏥○⌭⫽⟂⌖◎⌯↗⌰ⓂⓁⓅⒺⒻ",
);

fn words(text: &str, height: f64) -> Words {
    Words { at: Vec2::new(0.0, 0.0), height, angle: 0.0, anchor: Anchor::Left, text: text.into() }
}

fn drawn(text: &str, height: f64) -> Vec<Segment> {
    font::strokes(&words(text, height)).unwrap()
}

/// The box around the strokes, by many places on each.
fn box_of(strokes: &[Segment]) -> [f64; 4] {
    let mut found = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for s in strokes {
        for i in 0..=64 {
            let p = s.curve.point(s.start + (s.end - s.start) * f64::from(i) / 64.0);
            assert_eq!(p.z, 0.0);
            found = [found[0].min(p.x), found[1].min(p.y), found[2].max(p.x), found[3].max(p.y)];
        }
    }
    found
}

#[test]
fn every_character_is_there_and_stays_in_its_room() {
    for c in ALL.chars() {
        let text = c.to_string();
        let strokes = drawn(&text, 10.0);
        let wide = font::width(&text, 10.0).unwrap();
        assert_eq!(strokes.is_empty(), c == ' ', "{c}");
        if strokes.is_empty() {
            continue;
        }
        let [left, low, right, high] = box_of(&strokes);
        // Accents over narrow letters stick out to the sides by less than the room between letters
        assert!(left > -0.9 && right < wide + 0.9, "{c}: {left} {right} of {wide}");
        assert!(low >= -10.0 * DESCENT - 1e-9 && high <= 13.6, "{c}: {low} {high}");
    }
}

#[test]
fn digits_are_equally_wide() {
    for c in "0123456789".chars() {
        assert_eq!(font::width(&c.to_string(), 10.0).unwrap(), 6.0, "{c}");
    }
    // 4 digits and 3 times the room
    assert_eq!(font::width("1111", 10.0).unwrap(), 30.0);
    assert_eq!(font::width("8888", 5.0).unwrap(), 15.0);
    assert_eq!(SPACING, 0.2);
}

#[test]
fn a_capital_h_is_as_high_as_asked() {
    // Two stems of 7 mm, 6 units of 0.7 mm apart, and the bar between them
    let strokes = drawn("H", 7.0);
    assert_eq!(strokes.len(), 3);
    let lengths: Vec<f64> = strokes.iter().map(|s| (s.end_point() - s.start_point()).length()).collect();
    for (found, expected) in lengths.iter().zip([7.0, 7.0, 4.2]) {
        assert!((found - expected).abs() < 1e-12, "{lengths:?}");
    }
    for (found, expected) in box_of(&strokes).iter().zip([0.0, 0.0, 4.2, 7.0]) {
        assert!((found - expected).abs() < 1e-12);
    }
}

#[test]
fn the_place_is_the_left_the_middle_or_the_right_end() {
    // "HH" is 6 + 2 + 6 = 14 units wide
    assert_eq!(font::width("HH", 10.0).unwrap(), 14.0);
    for (anchor, left) in [(Anchor::Left, 3.0), (Anchor::Middle, -4.0), (Anchor::Right, -11.0)] {
        let w = Words { at: Vec2::new(3.0, 5.0), anchor, ..words("HH", 10.0) };
        let [from, low, to, high] = box_of(&font::strokes(&w).unwrap());
        assert_eq!([from, low, to, high], [left, 5.0, left + 14.0, 15.0]);
    }
}

#[test]
fn words_turn_about_their_place() {
    // Read upwards: the letters stand to the left of the line
    let angle = std::f64::consts::FRAC_PI_2;
    for text in ["H", "O8", "⌀"] {
        let flat = box_of(&drawn(text, 10.0));
        let w = Words { at: Vec2::new(1.0, 2.0), angle, ..words(text, 10.0) };
        let [left, low, right, high] = box_of(&font::strokes(&w).unwrap());
        for (found, expected) in
            [left, low, right, high].iter().zip([1.0 - flat[3], 2.0 + flat[0], 1.0 - flat[1], 2.0 + flat[2]])
        {
            assert!((found - expected).abs() < 1e-9, "{text}");
        }
    }
}

#[test]
fn round_letters_are_closed() {
    for text in ["O", "0", "D", "B", "o", "8", "○"] {
        let strokes = drawn(text, 10.0);
        let ends: Vec<_> = strokes.iter().flat_map(|s| [s.start_point(), s.end_point()]).collect();
        for (i, p) in ends.iter().enumerate() {
            let met = ends.iter().enumerate().any(|(j, q)| i != j && (*p - *q).length() < 1e-9);
            // Where a stem goes on, a bowl ends on it
            let on = strokes.iter().any(|s| {
                (s.curve.point(s.nearest(*p)) - *p).length() < 1e-9 && s.start_point() != *p && s.end_point() != *p
            });
            assert!(met || on, "{text}: {p:?}");
        }
    }
}

#[test]
fn a_character_that_is_missing_is_named() {
    for (text, name) in [("A中B", "U+4E2D"), ("a\nb", "U+000A"), ("\u{1}", "U+0001"), ("\t", "U+0009")] {
        for error in [font::strokes(&words(text, 5.0)).unwrap_err(), font::width(text, 5.0).unwrap_err()] {
            assert!(error.to_string().contains(name), "{error}");
        }
    }
}

#[test]
fn wrong_input_is_refused() {
    for height in [0.0, -3.5, f64::NAN, f64::INFINITY] {
        assert!(font::width("A", height).is_err());
        assert!(font::strokes(&words("A", height)).is_err());
    }
    assert!(font::strokes(&Words { at: Vec2::new(f64::NAN, 0.0), ..words("A", 5.0) }).is_err());
    assert!(font::strokes(&Words { angle: f64::INFINITY, ..words("A", 5.0) }).is_err());
    assert_eq!(font::width("", 5.0).unwrap(), 0.0);
    assert!(drawn("", 5.0).is_empty());
}

/// Writes a sheet with all letters as SVG when `DRAWING_OUT` names a folder, to be looked at.
#[test]
fn a_sheet_of_all_letters() {
    let Ok(folder) = std::env::var("DRAWING_OUT") else { return };
    let mut lines: Vec<(f64, String)> =
        ALL.chars().collect::<Vec<_>>().chunks(26).map(|c| (7.0, c.iter().collect())).collect();
    lines.extend(
        [
            "The quick brown fox jumps over the lazy dog 0123456789",
            "⌀12,5 H7 ↧8  ⌴⌀18×4  ⌵⌀10×90°  M8×1.25-6H  R2,5 ±0.05",
            "⌖⌀0,1ⓂAⓁBⓅC  ⟂0,02  ⏥0,05  Straße Ärger Öl Übung café",
        ]
        .map(|s| (3.5, s.to_string())),
    );
    let mut svg = String::new();
    let mut y = 5.0;
    for (height, text) in &lines {
        y += height * 2.0;
        for s in font::strokes(&Words { at: Vec2::new(5.0, -y), ..words(text, *height) }).unwrap() {
            let n = 24;
            let points: Vec<String> = (0..=n)
                .map(|i| {
                    let p = s.curve.point(s.start + (s.end - s.start) * f64::from(i) / f64::from(n));
                    format!("{:.3},{:.3}", p.x, -p.y)
                })
                .collect();
            svg += &format!(
                "<polyline fill='none' stroke='black' stroke-linecap='round' stroke-linejoin='round' stroke-width='{}' points='{}'/>\n",
                height / 10.0,
                points.join(" ")
            );
        }
    }
    let head = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='300mm' height='{}mm' viewBox='0 0 300 {}'>\n<rect width='100%' height='100%' fill='white'/>\n",
        y + 5.0,
        y + 5.0
    );
    std::fs::write(format!("{folder}/letters.svg"), head + &svg + "</svg>\n").unwrap();
}
