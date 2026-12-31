// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The title block, the scales and the signs.

use super::helpers::{has_line, said, straight, words_box};
use drawing::sheet::{
    Angle, Paper, Rect, STANDARD, Sheet, TITLE_HEIGHT, TITLE_WIDTH, TitleBlock, north_arrow, projection_sign,
    scale_text, title_block,
};
use num::{Fault, Vec2};

pub fn filled() -> TitleBlock {
    TitleBlock {
        owner: "Example Works\nDesign office".to_string(),
        title: "Bearing bracket".to_string(),
        supplementary: "Welded construction".to_string(),
        number: "EW-10234".to_string(),
        revision: "B".to_string(),
        date: "2026-03-14".to_string(),
        creator: "MK".to_string(),
        approver: "LS".to_string(),
        kind: "Part drawing".to_string(),
        status: "Released".to_string(),
        tolerances: "ISO 2768-mK".to_string(),
        material: "S235JR".to_string(),
        mass: "1.24 kg".to_string(),
        scale: "1:2".to_string(),
        paper: concat!("A", "3").to_string(),
        ..TitleBlock::default()
    }
}

/// The cells of the block: the boxes that its thin lines enclose.
fn inside_of_the_block(ink: &drawing::Ink, at: Vec2) {
    let block = Rect { low: at, high: at + Vec2::new(TITLE_WIDTH, TITLE_HEIGHT) };
    for words in &ink.words {
        assert!(block.contains(&words_box(words)), "{} leaves the block", words.text);
    }
    // No word runs over a vertical border of a field
    for words in &ink.words {
        let area = words_box(words);
        for [a, b] in straight(ink) {
            if (a.x - b.x).abs() < 1e-9 && a.y.min(b.y) < area.centre().y && a.y.max(b.y) > area.centre().y {
                assert!(a.x <= area.low.x + 1e-9 || a.x >= area.high.x - 1e-9, "{} over x = {}", words.text, a.x);
            }
        }
    }
    // Words don't lie on each other
    for (i, one) in ink.words.iter().enumerate() {
        for two in &ink.words[..i] {
            assert!(!words_box(one).overlaps(&words_box(two)), "{} over {}", one.text, two.text);
        }
    }
}

#[test]
fn it_is_180_wide_and_says_everything() {
    let at = Vec2::new(230.0, 10.0);
    let ink = title_block(&filled(), at).unwrap();
    assert!(has_line(&ink, (230.0, 10.0), (410.0, 10.0)));
    assert!(has_line(&ink, (410.0, 10.0), (410.0, 67.0)));
    for text in ["Bearing bracket", "EW-10234", "1:2", "1/1", "Example Works", "Design office", "en", "1.24 kg"] {
        assert_eq!(said(&ink, text).len(), 1, "{text}");
    }
    inside_of_the_block(&ink, at);
}

#[test]
fn long_words_are_made_smaller() {
    let long = TitleBlock {
        title: "Housing of the gear stage with the cover of the second bearing seat and its long boss".into(),
        ..filled()
    };
    let at = Vec2::new(0.0, 0.0);
    let ink = title_block(&long, at).unwrap();
    let title = said(&ink, &long.title)[0];
    assert!(title.height < 5.0 && title.height >= 2.5);
    inside_of_the_block(&ink, at);
}

#[test]
fn words_that_never_fit_are_refused() {
    let long = "Very long words ".repeat(20);
    let block = TitleBlock { title: long, ..filled() };
    let error = title_block(&block, Vec2::ZERO).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    assert!(error.text.contains("Title"), "{}", error.text);
    let block = TitleBlock { number: "X".repeat(80), ..filled() };
    assert!(title_block(&block, Vec2::ZERO).unwrap_err().text.contains("Identification number"));
    let block = TitleBlock { owner: "a\nb\nc\nd\ne\nf\ng".into(), ..filled() };
    assert_eq!(title_block(&block, Vec2::ZERO).unwrap_err().fault, Fault::Refused);
}

#[test]
fn empty_fields_stay_empty_and_wrong_sheets_are_refused() {
    let ink = title_block(&TitleBlock::default(), Vec2::ZERO).unwrap();
    // 18 names of fields, the sheet number and the language
    assert_eq!(ink.words.len(), 20);
    inside_of_the_block(&ink, Vec2::ZERO);
    for (sheet, sheets) in [(0, 1), (3, 2)] {
        let block = TitleBlock { sheet, sheets, ..filled() };
        assert_eq!(title_block(&block, Vec2::ZERO).unwrap_err().fault, Fault::Argument);
    }
}

#[test]
fn the_sheet_fills_in_scale_and_paper() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.title_block(TitleBlock { scale: String::new(), paper: String::new(), ..filled() }).unwrap();
    let view = super::helpers::view((0.0, 0.0), (300.0, 100.0));
    sheet.place(&view, 0.5, Vec2::new(150.0, 200.0)).unwrap();
    let page = sheet.page().unwrap();
    assert_eq!(said(&page.ink, "1:2").len(), 1);
    assert_eq!(said(&page.ink, concat!("A", "3")).len(), 1);
    assert_eq!((page.size.x, page.size.y), (420.0, 297.0));
}

#[test]
fn the_title_block_needs_room() {
    let mut small = Sheet::new(Paper::Free(150.0, 100.0)).unwrap();
    assert_eq!(small.title_block(filled()).unwrap_err().fault, Fault::Refused);
    // On A4 upright it spans the frame from 20 to 200 mm
    let mut a4 = Sheet::new(Paper::A(4)).unwrap();
    a4.title_block(filled()).unwrap();
    assert_eq!((a4.title_box().low.x, a4.title_box().high.x), (20.0, 200.0));
    assert_eq!(a4.title_block(filled()).unwrap_err().fault, Fault::Refused);
}

#[test]
fn scales_of_iso_5455() {
    let text: Vec<String> = [50.0, 5.0, 1.0, 0.5, 0.2, 0.001].iter().map(|s| scale_text(*s).unwrap()).collect();
    assert_eq!(text, ["50:1", "5:1", "1:1", "1:2", "1:5", "1:1000"]);
    assert_eq!(scale_text(0.4).unwrap(), "1:2.5");
    assert!(STANDARD.windows(2).all(|w| w[0] > w[1]));
    for scale in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert_eq!(scale_text(scale).unwrap_err().fault, Fault::Argument);
    }
}

/// The circles of a sign: their centre and radii.
fn circles(ink: &drawing::Ink) -> Vec<(f64, f64)> {
    ink.strokes
        .iter()
        .filter_map(|s| match &s.curve.curve {
            geom::Curve::Circle { frame, radius } => Some((frame.origin.x, *radius)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_first_angle_sign_has_the_cone_on_the_left() {
    // ISO 5456-2: the end view of the cone, seen from its small end, stands right of the side view in first angle
    let ink = projection_sign(Vec2::ZERO, 10.0, Angle::First).unwrap();
    let round = circles(&ink);
    assert_eq!(round.len(), 2);
    assert_eq!((round[0].1, round[1].1), (5.0, 2.5));
    assert!(round[0].0 > 10.0, "end view right of the cone of 10 mm length");
    // The small end of the cone is the left one: 5 mm high at x = 0, 10 mm at x = 10
    assert!(has_line(&ink, (0.0, 7.5), (0.0, 2.5)));
    assert!(has_line(&ink, (10.0, 10.0), (10.0, 0.0)));
}

#[test]
fn the_third_angle_sign_has_the_circles_on_the_left() {
    let ink = projection_sign(Vec2::ZERO, 10.0, Angle::Third).unwrap();
    let round = circles(&ink);
    assert_eq!(round[0].0, 5.0);
    // The cone follows after a gap of 4 mm, still with its small end to the left
    assert!(has_line(&ink, (14.0, 7.5), (14.0, 2.5)));
    assert!(has_line(&ink, (24.0, 10.0), (24.0, 0.0)));
    assert_eq!(projection_sign(Vec2::ZERO, 0.0, Angle::First).unwrap_err().fault, Fault::Argument);
}

#[test]
fn a_north_arrow_points_the_given_way() {
    let ink = north_arrow(Vec2::new(10.0, 10.0), 20.0, 0.0).unwrap();
    assert!(has_line(&ink, (10.0, 10.0), (10.0, 30.0)));
    assert_eq!(said(&ink, "N").len(), 1);
    let west = north_arrow(Vec2::ZERO, 20.0, std::f64::consts::FRAC_PI_2).unwrap();
    assert!(has_line(&west, (0.0, 0.0), (-20.0, 0.0)));
    assert_eq!(north_arrow(Vec2::ZERO, -1.0, 0.0).unwrap_err().fault, Fault::Argument);
}
