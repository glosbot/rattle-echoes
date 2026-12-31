// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Texts and the areas of letters, with a font of blocks.

use crate::{BAD, refused, v};
use geom::{Curve, Segment};
use num::{Error, Result, Vec2, Vec3};
use sketch::letters::{
    Align, Contour, Font, Level, Measures, Outline, Piece, Place, Side, Size, Spot, Style, Text, TextBox, TextPath,
    TextPoint, areas, draw, draw_in, parts, spots,
};

struct Blocks;

fn p(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn block(x: f64) -> Outline {
    let pieces = [(x, 1000.0), (500.0, 1000.0), (500.0, 0.0), (x, 0.0)].map(|(x, y)| Piece::Line(p(x, y)));
    Outline { contours: vec![Contour { start: p(x, 0.0), pieces: pieces.to_vec() }] }
}

impl Font for Blocks {
    fn glyph(&self, character: char) -> Option<u16> {
        "Al ".chars().zip(1..).find(|&(c, _)| c == character).map(|(_, glyph)| glyph)
    }

    fn advance(&self, glyph: u16) -> Result<f64> {
        if glyph > 3 { Err(Error::refused("no such letter")) } else { Ok(600.0) }
    }

    fn kerning(&self, _: u16, _: u16) -> f64 {
        0.0
    }

    fn outline(&self, glyph: u16) -> Result<Outline> {
        Ok(if glyph == 3 { Outline::default() } else { block(100.0) })
    }

    fn measures(&self) -> Measures {
        Measures { ascent: 1300.0, descent: 300.0, line_gap: 100.0, average_width: 600.0 }
    }
}

const BOX: TextBox = TextBox {
    low: Vec2 { x: 0.0, y: 0.0 },
    high: Vec2 { x: 100.0, y: 40.0 },
    across: Align::Start,
    down: Align::Start,
    mirrored: false,
    upside_down: false,
    angle: 0.0,
};

const AT: TextPoint = TextPoint {
    at: Vec2 { x: 0.0, y: 0.0 },
    across: Side::Left,
    down: Level::Baseline,
    mirrored: false,
    upside_down: false,
    angle: 0.0,
};

fn text(words: &str, height: f64, spacing: f64, place: Place) -> Text {
    Text { text: words.to_string(), height, spacing, place }
}

fn path(length: f64) -> Place {
    let straight = Curve::Line { origin: Vec3::ZERO, direction: Vec3::X };
    let path = vec![Segment { curve: straight, start: 0.0, end: length }];
    Place::Path(TextPath { path, above: true, across: Align::Middle })
}

/// Whatever comes back is finite.
fn sound(name: &str, text: &Text, style: &Style) {
    let Ok(found) = draw_in(text, style, &Blocks) else { return };
    for area in found.areas {
        assert!(area.size.is_finite() && area.size > 0.0, "{name}: an area of {}", area.size);
        assert!(area.centre.x.is_finite() && area.centre.y.is_finite(), "{name}: a centre that is none");
    }
}

#[test]
fn table() {
    for bad in BAD {
        for place in [Place::Box(BOX), Place::Point(AT), path(100.0)] {
            refused("height", draw(&text("Al", bad, 0.0, place.clone()), &Blocks), "");
            let plain = text("Al", 10.0, 0.0, place);
            let styles = [
                Style { bold: bad, ..Style::default() },
                Style { slant: bad, ..Style::default() },
                Style { width: bad, ..Style::default() },
                Style { pitch: bad, underlined: true, size: Size::Em, ..Style::default() },
                Style { spread: bad, ..Style::default() },
            ];
            for style in styles {
                sound("style", &plain, &style);
            }
            sound("spacing", &text("Al", 10.0, bad, plain.place.clone()), &Style::default());
        }
        sound("box corner", &text("Al", 10.0, 0.0, Place::Box(TextBox { low: p(bad, 0.0), ..BOX })), &Style::default());
        sound("box angle", &text("Al", 10.0, 0.0, Place::Box(TextBox { angle: bad, ..BOX })), &Style::default());
        sound("point", &text("Al", 10.0, 0.0, Place::Point(TextPoint { at: p(bad, 0.0), ..AT })), &Style::default());
        sound("path", &text("Al", 10.0, 0.0, path(bad)), &Style::default());
        let here = Spot { origin: p(0.0, 0.0), right: p(1.0, 0.0), up: p(0.0, 1.0) };
        refused("spot", areas(&block(100.0), Spot { origin: p(bad, 0.0), ..here }, &mut 0), "letter");
        refused("contour", areas(&block(bad), here, &mut 0), "letter");
        assert!(!bad.is_nan() || parts(&block(bad)).is_none());
    }
    let flat = Spot { origin: p(0.0, 0.0), right: p(0.0, 0.0), up: p(0.0, 1.0) };
    refused("a spot without size", areas(&block(100.0), flat, &mut 0), "size");
    refused("no height", draw(&text("Al", 0.0, 0.0, Place::Box(BOX)), &Blocks), "height");
    refused("unknown letter", draw(&text("Q", 10.0, 0.0, Place::Box(BOX)), &Blocks), "Q");
    refused(
        "no path",
        draw(
            &text("Al", 10.0, 0.0, Place::Path(TextPath { path: vec![], above: true, across: Align::Start })),
            &Blocks,
        ),
        "path",
    );
    refused("spots of none", spots(&text("Al", -1.0, 0.0, Place::Box(BOX)), &Blocks), "height");
    assert!(draw(&text("", 10.0, 0.0, Place::Box(BOX)), &Blocks).unwrap().areas.is_empty());
    let _ = v;
}
