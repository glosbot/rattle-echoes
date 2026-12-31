// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Emboss and engrave on a face.

mod dial_knob;
mod dough_roller;
mod measuring_beaker;
mod remote;

use crate::Example;
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec2,
    file::font::{Face, Library},
    sketch::{
        Area,
        letters::{Flow, Level, Place, Setting, Shaping, Side, Style, Text, TextPoint, draw_in},
    },
    surface::Surface,
    topology,
};
use std::path::PathBuf;

pub(super) const ABOUT: &str = "Raises outlines or a relief from a face or sinks them into it: flat, around a cylinder or \
                                a cone without stretching, or onto a free face. The walls can lean, as a mould needs it.";

pub(super) const EXAMPLES: &[Example] =
    &[dough_roller::EXAMPLE, measuring_beaker::EXAMPLE, dial_knob::EXAMPLE, remote::EXAMPLE];

/// The number of the first face that lies on a surface of the wanted kind.
fn face_on(shapes: &Shapes, body: &Body, wanted: impl Fn(&Surface) -> bool) -> Result<u32> {
    let faces = topology(shapes, body)?;
    let found = faces.faces.iter().position(|face| wanted(&shapes.surfaces[face.surface as usize]));
    found.map(|number| number as u32).ok_or_else(|| Error::broken("the face to emboss is missing"))
}

/// A plain bold font of this computer.
fn bold_font() -> Result<Face> {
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
    let library = Library::read(&folders).map_err(|error| Error::refused(error.to_string()))?;
    let found = ["DejaVu Sans", "Arial"].iter().find_map(|name| library.face(name, true, false).ok());
    found.ok_or_else(|| Error::refused("this computer has neither DejaVu Sans nor Arial"))
}

/// The outlines of a short text whose middle is this point, turned by an angle in radians.
fn words(font: &Face, text: &str, height: f64, middle: Vec2, angle: f64) -> Result<Vec<Area>> {
    let place = Place::Point(TextPoint {
        at: middle,
        across: Side::DrawnMiddle,
        down: Level::DrawnMiddle,
        mirrored: false,
        upside_down: false,
        angle,
    });
    let style =
        Style { setting: Setting::Font { shaping: Shaping::default(), flow: Flow::LeftToRight }, ..Style::default() };
    draw_in(&Text { text: text.to_string(), height, spacing: 0.0, place }, &style, font)?.joined()
}
