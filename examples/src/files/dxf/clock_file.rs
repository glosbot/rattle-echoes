// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A clock dial as another program writes it: a DXF file in inches, built here pair by pair, so that the design has a
//! file to read that this kernel did not write.

use echoes_kernel::Vec2;
use std::fmt::Write;

/// The roman numbers from 1 to 12, as clocks write them.
const ROMAN: [&str; 12] = ["I", "II", "III", "IIII", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];
/// The radius of the dial and of the numbers, in inches.
pub(super) const DIAL: f64 = 4.25;
const NUMBERS: f64 = 3.0;
/// A letter, its width and the corners of its outline.
type Stroke = (&'static str, f64, &'static [(f64, f64)]);
/// The outlines of the three strokes of the numbers, in inches around their middle, each with its width.
pub(super) const STROKES: [Stroke; 3] = [
    (
        "I",
        0.18,
        &[
            (-0.09, -0.31),
            (0.09, -0.31),
            (0.09, -0.25),
            (0.05, -0.25),
            (0.05, 0.25),
            (0.09, 0.25),
            (0.09, 0.31),
            (-0.09, 0.31),
            (-0.09, 0.25),
            (-0.05, 0.25),
            (-0.05, -0.25),
            (-0.09, -0.25),
        ],
    ),
    (
        "V",
        0.42,
        &[(-0.045, -0.31), (0.045, -0.31), (0.21, 0.31), (0.11, 0.31), (0.0, -0.1), (-0.11, 0.31), (-0.21, 0.31)],
    ),
    (
        "X",
        0.42,
        &[
            (-0.21, -0.31),
            (-0.1, -0.31),
            (0.0, -0.09),
            (0.1, -0.31),
            (0.21, -0.31),
            (0.06, 0.0),
            (0.21, 0.31),
            (0.1, 0.31),
            (0.0, 0.09),
            (-0.1, 0.31),
            (-0.21, 0.31),
            (-0.06, 0.0),
        ],
    ),
];

/// A file as written by hand: pairs of a code and its value.
#[derive(Default)]
struct File {
    text: String,
}

impl File {
    fn tags(&mut self, pairs: &[(u32, &str)]) {
        for (code, value) in pairs {
            let _ = writeln!(self.text, "{code}\n{value}");
        }
    }

    fn numbers(&mut self, pairs: &[(u32, f64)]) {
        for (code, value) in pairs {
            let _ = writeln!(self.text, "{code}\n{value:.6}");
        }
    }

    /// A closed polyline in the layer, with the depth `deep`; each corner with its bulge.
    fn polyline(&mut self, layer: &str, deep: f64, corners: &[(f64, f64, f64)]) {
        self.tags(&[(0, "LWPOLYLINE"), (8, layer), (90, &corners.len().to_string()), (70, "1")]);
        self.numbers(&[(39, deep)]);
        for &(x, y, bulge) in corners {
            self.numbers(&[(10, x), (20, y), (42, bulge)]);
        }
    }

    fn insert(&mut self, layer: &str, block: &str, at: Vec2, scale: Vec2, turn: f64) {
        self.tags(&[(0, "INSERT"), (8, layer), (2, block)]);
        self.numbers(&[(10, at.x), (20, at.y), (41, scale.x), (42, scale.y), (50, turn)]);
    }

    fn circle(&mut self, layer: &str, deep: f64, radius: f64) {
        self.tags(&[(0, "CIRCLE"), (8, layer)]);
        self.numbers(&[(39, deep), (10, 0.0), (20, 0.0), (40, radius)]);
    }

    fn block(&mut self, name: &str, entities: impl FnOnce(&mut File)) {
        self.tags(&[(0, "BLOCK"), (8, "0"), (2, name), (70, "0"), (10, "0"), (20, "0"), (3, name)]);
        entities(self);
        self.tags(&[(0, "ENDBLK"), (8, "0")]);
    }
}

fn polar(radius: f64, degrees: f64) -> Vec2 {
    let angle = degrees.to_radians();
    Vec2::new(angle.cos(), angle.sin()) * radius
}

/// The blocks: the strokes, the twelve numbers made of them, a minute mark, five of them, and a hand.
fn blocks(file: &mut File) {
    let one = Vec2::new(1.0, 1.0);
    // In a block the layer 0 means: the layer of the insert.
    for (name, _, corners) in STROKES {
        let corners: Vec<_> = corners.iter().map(|&(x, y)| (x, y, 0.0)).collect();
        file.block(name, |file| file.polyline("0", 0.1, &corners));
    }
    let width = |letter: char| STROKES.iter().find(|s| s.0.starts_with(letter)).map_or(0.0, |s| s.1);
    for (number, roman) in ROMAN.iter().enumerate() {
        let long: f64 = roman.chars().map(|c| width(c) + 0.05).sum::<f64>() - 0.05;
        file.block(&format!("N{}", number + 1), |file| {
            let mut x = -long / 2.0;
            for letter in roman.chars() {
                let spot = Vec2::new(x + width(letter) / 2.0, 0.0);
                file.insert("0", &letter.to_string(), spot, one, 0.0);
                x += width(letter) + 0.05;
            }
        });
    }
    let mark = [(-0.025, -0.09, 0.0), (0.025, -0.09, 0.0), (0.025, 0.09, 0.0), (-0.025, 0.09, 0.0)];
    file.block("TICK", |file| file.polyline("0", 0.05, &mark));
    file.block("FIVE", |file| {
        for k in 0..5 {
            let turn = -6.0 * f64::from(k);
            let scale = if k == 0 { Vec2::new(2.2, 1.6) } else { one };
            file.insert("0", "TICK", polar(3.83, 90.0 + turn), scale, turn);
        }
    });
    let hand = [
        (-0.1, -0.5, 1.0),
        (0.1, -0.5, 0.0),
        (0.13, 0.0, 0.0),
        (0.05, 2.2, 0.0),
        (0.0, 2.75, 0.0),
        (-0.05, 2.2, 0.0),
        (-0.13, 0.0, 0.0),
    ];
    file.block("HAND", |file| file.polyline("0", 0.06, &hand));
}

/// A filled star with a round hole in its middle.
fn star(file: &mut File) {
    file.tags(&[(0, "HATCH"), (8, "STAR"), (39, "0.08"), (10, "0"), (20, "0"), (30, "0"), (2, "SOLID"), (70, "1")]);
    file.tags(&[(71, "0"), (91, "2"), (92, "2"), (72, "0"), (73, "1"), (93, "24")]);
    for k in 0..24 {
        let p = polar(if k % 2 == 0 { 1.25 } else { 0.7 }, 15.0 * f64::from(k));
        file.numbers(&[(10, p.x), (20, p.y)]);
    }
    file.tags(&[(97, "0"), (92, "2"), (72, "1"), (73, "1"), (93, "2")]);
    file.numbers(&[(10, -0.45), (20, 0.0), (42, 1.0), (10, 0.45), (20, 0.0), (42, 1.0)]);
    file.tags(&[(97, "0"), (75, "0"), (76, "1"), (98, "0")]);
}

/// The file as the sign maker sent it, showing this time: everything in inches.
pub(super) fn drawing(hour: u32, minute: u32) -> String {
    let mut file = File::default();
    file.tags(&[(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1015"), (9, "$INSUNITS"), (70, "1")]);
    file.tags(&[(0, "ENDSEC"), (0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LAYER")]);
    let layers = [
        ("DIAL", "7"),
        ("MINUTES", "5"),
        ("NUMBERS", "1"),
        ("STAR", "2"),
        ("HOURHAND", "8"),
        ("MINUTEHAND", "8"),
        ("WORDS", "3"),
    ];
    for (name, colour) in layers {
        file.tags(&[(0, "LAYER"), (2, name), (70, "0"), (62, colour), (6, "CONTINUOUS")]);
    }
    file.tags(&[(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "BLOCKS")]);
    blocks(&mut file);
    file.tags(&[(0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")]);
    file.circle("DIAL", 0.25, DIAL);
    file.circle("DIAL", 0.25, 0.14);
    for k in 0..12 {
        let turn = -30.0 * f64::from(k + 1);
        let spot = polar(NUMBERS, 90.0 + turn);
        file.insert("NUMBERS", &format!("N{}", k + 1), spot, Vec2::new(1.0, 1.0), turn);
        file.insert("MINUTES", "FIVE", Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0), turn);
    }
    let turn = -6.0 * f64::from(minute);
    file.insert("MINUTEHAND", "HAND", Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.2), turn);
    let turn = -30.0 * f64::from(hour) - f64::from(minute) / 2.0;
    file.insert("HOURHAND", "HAND", Vec2::new(0.0, 0.0), Vec2::new(1.5, 0.72), turn);
    star(&mut file);
    file.tags(&[(0, "TEXT"), (8, "WORDS"), (39, "0.03"), (10, "0"), (20, "-1.75"), (40, "0.24"), (1, "TEMPUS FUGIT")]);
    file.tags(&[(72, "1"), (11, "0"), (21, "-1.75"), (0, "ENDSEC"), (0, "EOF")]);
    file.text
}
