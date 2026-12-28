// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A word that stands on a table, from a font file of yours: `cargo run --example word -- FONT.ttf WORD [FILE.3mf]`.

use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec2,
    file::{self, Item, Part, Scene, font::Face},
    sketch::letters::{Align, Place, Text, TextBox, draw},
    solid::{Extrude, extrude},
};
use std::error::Error;

/// How high an A becomes, and how thick the letters are, in millimetres.
pub const HEIGHT: f64 = 20.0;
pub const THICKNESS: f64 = 3.0;

/// The letters of a word, with a body for each part that stands alone: an i has two.
pub fn letters(shapes: &mut Shapes, font: &Face, word: &str) -> Result<Vec<Body>> {
    // Room for a long word. It begins at the left.
    let place = TextBox {
        low: Vec2::ZERO,
        high: Vec2::new(1000.0, HEIGHT),
        across: Align::Start,
        down: Align::End,
        mirrored: false,
        upside_down: false,
        angle: 0.0,
    };
    let text = Text { text: word.into(), height: HEIGHT, spacing: 0.0, place: Place::Box(place) };
    let mut bodies = Vec::new();
    for area in draw(&text, font)?.areas {
        let step = Extrude {
            place: Frame::WORLD,
            borders: &area.borders,
            start: 0.0,
            end: THICKNESS,
            taper: [0.0; 2],
            solid: true,
        };
        bodies.push(extrude(shapes, &step)?);
    }
    Ok(bodies)
}

/// All letters in one 3MF file.
pub fn file(shapes: &Shapes, bodies: &[Body], word: &str) -> std::result::Result<Vec<u8>, file::Error> {
    let part = |body| Part { name: word, body, look: None, faces: vec![] };
    let item = |part| Item { name: word, part, place: None };
    let scene = Scene {
        name: word,
        program: "example",
        shapes,
        looks: vec![],
        parts: bodies.iter().map(part).collect(),
        items: (0..bodies.len()).map(item).collect(),
    };
    file::threemf::write(&scene, &[])
}

fn main() -> std::result::Result<(), Box<dyn Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [font, word, rest @ ..] = &words[..] else {
        return Err("which font file, and which word?".into());
    };
    // A file with the ending .ttc holds several fonts; this takes the first.
    let font = Face::read(std::fs::read(font)?, 0)?;
    let mut shapes = Shapes::default();
    let bodies = letters(&mut shapes, &font, word)?;
    let path = rest.first().map_or("word.3mf", |name| name);
    std::fs::write(path, file(&shapes, &bodies, word)?)?;
    println!("{path}: {} bodies", bodies.len());
    Ok(())
}
