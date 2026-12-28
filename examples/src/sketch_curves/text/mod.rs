// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Letters.

mod amplifier_panel;
mod cafe_sign;
mod kitchen_jars;
mod office_stamp;

use crate::Example;
use crate::draw::{raise, together};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec2, Vec3,
    file::font::{Face, Library},
    sketch::{
        Area,
        letters::{Flow, Level, Place, Setting, Shaping, Side, Style, Text, TextPoint, bidi::Base, draw_in},
    },
};
use std::path::PathBuf;

pub(super) const ABOUT: &str = "Sets words in any font of the computer and gives the exact outline of every letter: in a \
                                frame, beside a point or along any curve, ready to be raised from a body or cut into it.";

pub(super) const EXAMPLES: &[Example] =
    &[office_stamp::EXAMPLE, amplifier_panel::EXAMPLE, kitchen_jars::EXAMPLE, cafe_sign::EXAMPLE];

/// The fonts of this computer.
fn fonts() -> Result<Library> {
    let mut folders = vec![PathBuf::from("/usr/share/fonts"), PathBuf::from("/Library/Fonts")];
    folders.extend(std::env::var("WINDIR").map(|windows| PathBuf::from(windows).join("Fonts")));
    // A library looks into one folder, not into those inside of it.
    let mut at = 0;
    while at < folders.len() {
        if let Ok(inside) = std::fs::read_dir(&folders[at]) {
            folders.extend(inside.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()));
        }
        at += 1;
    }
    folders.sort();
    Library::read(&folders).map_err(|error| Error::refused(error.to_string()))
}

/// The first of these families that the computer has.
fn face(library: &Library, families: &[&str], bold: bool, italic: bool) -> Result<Face> {
    let found = families.iter().find_map(|name| library.face(name, bold, italic).ok());
    found.ok_or_else(|| Error::refused(format!("this computer has none of the fonts {}", families.join(", "))))
}

/// Letters by all rules of the font: pairs, ligatures, accents, joined scripts, and each script in its own direction.
fn by_font() -> Style {
    let flow = Flow::Mixed(Base::Auto);
    Style { setting: Setting::Font { shaping: Shaping::default(), flow }, ..Style::default() }
}

/// The areas of a text; what overlaps is one area.
fn letters(text: &str, height: f64, place: Place, style: &Style, font: &Face) -> Result<Vec<Area>> {
    draw_in(&Text { text: text.to_string(), height, spacing: 0.0, place }, style, font)?.joined()
}

/// A place beside a point.
fn beside(x: f64, y: f64, across: Side, down: Level) -> Place {
    Place::Point(TextPoint { at: Vec2::new(x, y), across, down, mirrored: false, upside_down: false, angle: 0.0 })
}

/// A place whose middle is this point.
fn about(x: f64, y: f64) -> Place {
    beside(x, y, Side::DrawnMiddle, Level::DrawnMiddle)
}

/// Areas as thin plates on a plane, all as one body.
fn plates(shapes: &mut Shapes, place: &Frame, areas: &[Area], from: f64, to: f64) -> Result<Body> {
    let at = Frame { origin: place.origin + place.z * from, ..*place };
    let all = areas.iter().map(|area| raise(shapes, &at, &area.borders, to - from));
    together(&all.collect::<Result<Vec<_>>>()?)
}

/// How much area these letters cover.
fn covered(areas: &[Area]) -> f64 {
    areas.iter().map(|area| area.size).sum()
}

/// A plane that stands upright and looks to the front, leaning back by an angle.
fn upright(origin: Vec3, lean: f64) -> Frame {
    let up = Vec3::new(0.0, lean.sin(), lean.cos());
    Frame { origin, x: Vec3::X, y: up, z: Vec3::X.cross(up) }
}
