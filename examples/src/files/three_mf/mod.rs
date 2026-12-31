// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! 3MF.

mod car_kit;
mod car_parts;
mod climbing_dome;
mod dome_file;
mod house_sign;
mod jigsaw;
mod read;

use crate::{Example, Look};
use echoes_kernel::file::{self, exact::Color};
use read::{Model, Object};

pub(super) const ABOUT: &str = "Writes a 3MF file for a 3D printer: every body once with its name and colour, single \
                                faces in a colour of their own, and the places where the bodies stand. Reads \
                                such files too, with colours, assemblies, beams and slices.";

pub(super) const EXAMPLES: &[Example] =
    &[house_sign::EXAMPLE, car_kit::EXAMPLE, jigsaw::EXAMPLE, climbing_dome::EXAMPLE];

/// The colours that the designs write, each with the look of the view that goes with it.
const COLOURS: [(Look, &str, [u8; 3]); 7] = [
    (Look::Blue, "Blue", [32, 90, 168]),
    (Look::White, "White", [240, 240, 236]),
    (Look::Red, "Red", [190, 40, 40]),
    (Look::Yellow, "Yellow", [236, 190, 30]),
    (Look::Green, "Green", [50, 140, 70]),
    (Look::Black, "Black", [30, 30, 32]),
    (Look::Wood, "Wood", [176, 128, 80]),
];

/// The looks of a file, in the order of the table above.
fn looks() -> Vec<file::Look> {
    let one = |(_, name, rgb): &(Look, &str, [u8; 3])| file::Look {
        color: Color { name: (*name).to_string(), rgb: rgb.map(|part| f64::from(part) / 255.0), opacity: 1.0 },
        metalness: 0.0,
        roughness: 0.5,
    };
    COLOURS.iter().map(one).collect()
}

/// The number of a look in the file.
fn number(look: Look) -> usize {
    COLOURS.iter().position(|colour| colour.0 == look).unwrap_or(0)
}

/// The look of the view for the colour that the file gives to a material.
fn seen(model: &Model, look: Option<usize>) -> Look {
    let text = look.and_then(|look| model.colours.get(look)).map(|colour| colour.1.as_str());
    let hex = |rgb: [u8; 3]| format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
    COLOURS.iter().find(|colour| text == Some(&hex(colour.2))).map_or(Look::Grey, |colour| colour.0)
}

/// The look of the view for an object of the file.
fn seen_object(model: &Model, object: &Object) -> Look {
    seen(model, object.look)
}
