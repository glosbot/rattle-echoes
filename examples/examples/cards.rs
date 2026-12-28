// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Draws designs without a ground, for the front page of the repository:
//! `cargo run --release -p examples --example cards FOLDER ID...`
//!
//! There is nothing behind them, so the page may have any colour.

#[path = "common/colours.rs"]
mod colours;

use echoes_kernel::{Error, Result, Vec3, file};
use examples::{Example, Look, examples};
use picture::{Style, cut_out, draw};
use show::{Painted, sight};
use std::path::Path;

/// The size of a picture, in dots.
const SIZE: (usize, usize) = (640, 480);

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut words = std::env::args().skip(1);
    let folder = words.next().ok_or("the folder for the pictures is missing")?;
    std::fs::create_dir_all(&folder)?;
    let ids: Vec<String> = words.collect();
    for id in &ids {
        let mut all = examples();
        let found = all.find(|(_, operation, example)| operation.id_of(example) == *id);
        let (_, _, example) = found.ok_or(format!("no design has the id {id}"))?;
        let file = Path::new(&folder).join(format!("{id}.png"));
        std::fs::write(&file, card(example)?)?;
        println!("{}", file.display());
    }
    if ids.is_empty() { Err("the ids of the designs are missing".into()) } else { Ok(()) }
}

fn card(example: &Example) -> Result<Vec<u8>> {
    let stage = example.make(&examples::Values::new(example.settings))?;
    let seen = stage.parts().iter().filter(|part| part.role.is_visible());
    let painted = seen.map(|part| Painted {
        body: &part.body,
        colour: colours::colour(part.look),
        opacity: if part.look == Look::Clear { 0.35 } else { 1.0 },
    });
    let painted: Vec<Painted> = painted.collect();
    let (scene, camera) = sight(&stage.shapes, &painted, Vec3::new(0.7, -1.6, 1.0), SIZE)?;
    let picture = cut_out(|background| {
        let style = Style { background, floor: None, edges: true, corners: true };
        draw(&scene, &camera, SIZE.0, SIZE.1, &style)
    })?;
    file::png::write(&picture).map_err(|error| Error::refused(format!("the picture: {error}")))
}
