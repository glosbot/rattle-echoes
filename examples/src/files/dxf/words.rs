// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Words of a drawing as letters, in a plain font of the computer.

use super::sheet::INK;
use crate::Stage;
use crate::draw::{level, raise, together};
use echoes_kernel::{
    Body, Error, Result, Vec2,
    file::{
        dxf::Text,
        font::{Face, Library},
    },
    sketch::letters::{self, Level, Place, Setting, Shaping, Side, Style, TextPoint, bidi::Base},
};
use std::path::PathBuf;

/// The first plain font that this computer has, found as the designs with letters find theirs.
pub(super) fn font() -> Result<Face> {
    let mut folders = vec![PathBuf::from("/usr/share/fonts"), PathBuf::from("/Library/Fonts")];
    folders.extend(std::env::var("WINDIR").map(|windows| PathBuf::from(windows).join("Fonts")));
    // A library looks into one folder, not into those inside of it.
    let mut next = 0;
    while next < folders.len() {
        if let Ok(inside) = std::fs::read_dir(&folders[next]) {
            folders.extend(inside.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()));
        }
        next += 1;
    }
    folders.sort();
    let library = Library::read(&folders).map_err(|error| Error::refused(error.to_string()))?;
    let families = ["DejaVu Sans", "Liberation Sans", "Arial"];
    let found = families.iter().find_map(|name| library.face(name, false, false).ok());
    found.ok_or_else(|| Error::refused(format!("this computer has none of the fonts {}", families.join(", "))))
}

/// Words as thin flat letters, where the file says.
pub(super) fn words(stage: &mut Stage, text: &Text, face: &Face) -> Result<Body> {
    let spot = text.place.origin;
    let place = Place::Point(TextPoint {
        at: Vec2::new(spot.x, spot.y),
        across: Side::DrawnMiddle,
        down: Level::DrawnMiddle,
        mirrored: false,
        upside_down: false,
        angle: text.place.x.y.atan2(text.place.x.x),
    });
    // The sign for a diameter that the fonts of every computer have.
    let said = letters::Text { text: text.words.replace('⌀', "Ø"), height: text.height, spacing: 0.0, place };
    let by_font = Style {
        setting: Setting::Font { shaping: Shaping::default(), flow: letters::Flow::Mixed(Base::Auto) },
        ..Style::default()
    };
    let areas = letters::draw_in(&said, &by_font, face)?.joined()?;
    let all = areas.iter().map(|area| raise(&mut stage.shapes, &level(-0.05), &area.borders, INK));
    together(&all.collect::<Result<Vec<_>>>()?)
}
