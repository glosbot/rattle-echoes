// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Builds the designs and draws them into PNG files, for their pages: `cargo run --release --example pictures FOLDER`.
//!
//! Each one on paper white, on a dark ground for screens that are set to dark, and without a ground for any other page.

use cad::outside::Kept;
use cad::{Component, Setting, Settings};
use fusion::App;
use maker::{DESIGNS, Drawer};
use material::{Colour, Library};
use num::Vec3;
use picture::{Camera, Lens, Style, cut_out};
use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;

/// What is drawn: the design, the parts of it that are left away, from where it is seen (not to scale), what lies in the
/// middle of the picture, how many millimetres the picture shows from its bottom to its top, and which way is up.
type Sheet = (&'static str, &'static [&'static str], [f64; 3], [f64; 3], f64, Vec3);
const SHEETS: [Sheet; 3] = [
    ("hello_box", &[], [0.55, -1.0, 0.8], [22.6, 22.5, -3.0], 104.0, Vec3::Z),
    ("te_sign_v3", &SMALL_TEXTS, [-0.45, 0.2, 1.0], [986.0, 1255.0, 60.0], 2900.0, Vec3::Y),
    ("icefinder_v0", &[], [-0.5, 0.35, 1.0], [0.0, 0.0, 0.0], 110.0, Vec3::Y),
];
/// The labels beside the holes of the sign. They need the font Arial, and nobody could read them in the picture.
const SMALL_TEXTS: [&str; 5] =
    ["enable_gt_annotations", "enable_build_book", "enable_hole_labels", "pb_hole_labels", "td_hole_labels"];
/// The size of a picture in dots.
const SIZE: [usize; 2] = [1600, 1000];
const GROUNDS: [(&str, [u8; 3]); 2] = [("light", [250, 249, 246]), ("dark", [20, 22, 26])];

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or("needed is a folder to write to")?);
    for (name, without, from, middle, height, up) in SHEETS {
        let design = DESIGNS.iter().find(|design| design.model.id == name).ok_or("no such design")?;
        let app = App::new(Rc::new(design::Rattle)).with_library(Library::plain()?);
        app.open_files(Rc::new(Drawer::new(design, &folder)));
        let settings = Settings::new(without.iter().map(|key| (key.to_string(), false.json())).collect());
        design.model.run(&Component::root_of(&app)?, &settings, &Kept(design.files))?;
        let [target, way] = [middle, from].map(|[x, y, z]| Vec3::new(x, y, z));
        let camera = Camera { eye: target + way * 10_000.0, target, up, lens: Lens::Flat { height } };
        for (ground, colour) in GROUNDS {
            let style = Style { background: Colour(colour), floor: None, edges: true, corners: true };
            let file = folder.join(format!("{name}-{ground}.png"));
            std::fs::write(&file, io::png::write(&app.picture(&camera, SIZE, &style)?)?)?;
            println!("{}", file.display());
        }
        let free = cut_out(|background| {
            let style = Style { background, floor: None, edges: true, corners: true };
            app.picture(&camera, [1600, 1200], &style)
        })?;
        std::fs::write(folder.join(format!("{name}.png")), io::png::write(&free)?)?;
    }
    Ok(())
}
