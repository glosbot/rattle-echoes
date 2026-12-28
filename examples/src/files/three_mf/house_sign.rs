// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A house number in two colours: the number is an object of its own, and the top of the rim is one painted face.

use super::{looks, number, read::read, seen, seen_object};
use crate::draw::{at, block, level, polygon, raise, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Matrix, Result, Shapes, Vec3, file, join, measure, moved, topology, turn};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "house_sign",
    name: "House number sign",
    about: "A sign for a two-colour print. The plate with its rim is one object, the number another one with its own \
            colour, and the single top face of the rim is painted in that colour too. The sign on the screen takes its \
            colours, and the painted face, from what is read back out of the written file.",
    look_at: "Change the number and the colour of the digits: the file is written anew and the sign follows. The \
              notes give the size of the file and what it holds.",
    variants: &["write with names and colours"],
    settings: &[
        Setting::count("number", "House number", 42, 1, 199),
        Setting::choice("colour", "Colour of the number", &["White", "Yellow", "Red"]),
        Setting::length("relief", "Height of the number and the rim", 2.0, 1.0, 4.0),
    ],
    build,
};

/// Height of the sign, thickness of the plate, width of its rim and the cut corners, outside and inside.
const HIGH: f64 = 100.0;
const PLATE: f64 = 4.0;
const RIM: f64 = 5.0;
const CORNER: [f64; 2] = [14.0, 10.0];
/// A digit: width, height, width of a stroke, and from digit to digit.
const DIGIT: [f64; 3] = [32.0, 60.0, 8.0];
const STEP: f64 = 42.0;
/// Radius of the two screw holes.
const HOLE: f64 = 3.0;
/// The bars of the digits, from the top bar clockwise, the middle one last.
const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let house = values.count("number")?;
    let relief = values.number("relief")?;
    let colour = match values.choice("colour")? {
        "Yellow" => Look::Yellow,
        "Red" => Look::Red,
        _ => Look::White,
    };
    let text: Vec<usize> = house.to_string().bytes().map(|byte| usize::from(byte - b'0')).collect();
    let wide = STEP * text.len() as f64 + 46.0;

    stage.step("Plate", "A flat plate with cut corners, a raised rim and two holes for screws.");
    let plate = plate(&mut stage.shapes, wide, relief)?;

    stage.step("Number", format!("The digits of {house} are made of bars, {relief} mm high on the plate."));
    let mut digits = Vec::new();
    for (place, digit) in text.iter().enumerate() {
        let middle = (place as f64 - (text.len() - 1) as f64 / 2.0) * STEP;
        digits.push(digit_body(&mut stage.shapes, DIGITS[*digit], middle, relief)?);
    }
    let digits = together(&digits)?;

    stage.step("Write the 3MF file", "Two named objects with their colours, and the top face of the rim painted.");
    let faces = topology(&stage.shapes, &plate)?;
    let top = |face: &echoes_kernel::Face| {
        face.triangles.iter().all(|t| {
            plate.mesh.triangles[*t as usize]
                .iter()
                .all(|c| (plate.mesh.points[*c as usize].z - PLATE - relief).abs() < 1e-9)
        })
    };
    let rim = (0..).zip(&faces.faces).filter(|(_, face)| top(face)).map(|(k, _)| (k, number(colour))).collect();
    let parts = vec![
        file::Part { name: "Sign plate", body: &plate, look: Some(number(Look::Blue)), faces: rim },
        file::Part { name: "House number", body: &digits, look: Some(number(colour)), faces: Vec::new() },
    ];
    let items = vec![
        file::Item { name: "Sign plate", part: 0, place: None },
        file::Item { name: "House number", part: 1, place: None },
    ];
    let scene =
        file::Scene { name: "House number", program: "rattle", shapes: &stage.shapes, looks: looks(), parts, items };
    let file = file::threemf::write(&scene, &[("Description", "Two-colour house number")])?;

    stage.step("Read the file back", "The archive is opened and the model is read: names, colours, triangles.");
    let model = read(&file)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.note("Triangles in the file", model.triangles() as f64, "");
    stage.proof("Objects in the file", model.objects.len() as f64, "", 2.0);
    stage.proof("Colours in the file", model.colours.len() as f64, "", 7.0);
    let (read_plate, read_number) = (model.named("Sign plate")?, model.named("House number")?);
    // The plate by the formula, the number as the kernel measures its exact faces.
    let octagon = |w: f64, h: f64, c: f64| w * h - 2.0 * c * c;
    let ring = octagon(wide, HIGH, CORNER[0]) - octagon(wide - 2.0 * RIM, HIGH - 2.0 * RIM, CORNER[1]);
    let holes = 2.0 * 2.0 * 2f64.sqrt() * HOLE * HOLE;
    let formula = (octagon(wide, HIGH, CORNER[0]) - holes) * PLATE + ring * relief;
    stage.proof("Volume of the plate in the file", read_plate.volume(), "mm³", formula);
    let measured = measure(&stage.shapes, &digits)?.volume;
    stage.proof("Volume of the number in the file", read_number.volume(), "mm³", measured);
    stage.proof("Painted area in the file", read_plate.painted_area(), "mm²", ring);

    stage.step("The sign", "Stood upright as on a wall, with the colours that the file gives.");
    let upright = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, FRAC_PI_2)?;
    stage.before("As it lies on the print bed", together(&[plate.clone(), digits.clone()])?)?;
    let paint_look = read_plate.triangles.iter().find_map(|triangle| triangle.1);
    let paint = read_plate.paint(&mut stage.shapes, &Matrix::IDENTITY, 0.2)?;
    for (name, look, body) in [
        (read_plate.name.clone(), seen_object(&model, read_plate), &plate),
        (read_number.name.clone(), seen_object(&model, read_number), &digits),
        ("Painted face of the rim".to_string(), seen(&model, paint_look), &paint),
    ] {
        let body = moved(&mut stage.shapes, body, &upright)?;
        stage.show(name, look, body)?;
    }
    screws(stage, wide, &upright)
}

/// An octagon around the origin: a rectangle with its corners cut.
fn octagon(w: f64, h: f64, c: f64) -> Vec<Vec3> {
    let (x, y) = (w / 2.0, h / 2.0);
    vec![
        at(-x + c, -y),
        at(x - c, -y),
        at(x, -y + c),
        at(x, y - c),
        at(x - c, y),
        at(-x + c, y),
        at(-x, y - c),
        at(-x, -y + c),
    ]
}

/// A hole or head with eight flat sides.
fn eight(middle: Vec3, radius: f64) -> Vec<Vec3> {
    (0..8).map(|k| f64::from(k) * TAU / 8.0).map(|a| middle + at(a.cos(), a.sin()) * radius).collect()
}

fn plate(shapes: &mut Shapes, wide: f64, relief: f64) -> Result<Body> {
    let outer = polygon(&octagon(wide, HIGH, CORNER[0]))?;
    let slab = raise(shapes, &level(0.0), std::slice::from_ref(&outer), PLATE)?;
    let mut inner = octagon(wide - 2.0 * RIM, HIGH - 2.0 * RIM, CORNER[1]);
    inner.reverse();
    let inner = polygon(&inner)?.into_iter().map(|(k, piece)| (k + 8, piece)).collect();
    let rim = raise(shapes, &level(PLATE), &[outer, inner], relief)?;
    let whole = join(shapes, &[&slab, &rim])?;
    let mut drills = Vec::new();
    for side in [-1.0, 1.0] {
        let outline = polygon(&eight(at(side * (wide / 2.0 - 12.0), 0.0), HOLE))?;
        drills.push(raise(shapes, &level(-1.0), &[outline], PLATE + 2.0)?);
    }
    echoes_kernel::cut(shapes, &whole, &[&drills[0], &drills[1]])
}

/// The bars of one digit, joined into one body that stands on the plate.
fn digit_body(shapes: &mut Shapes, bars: u8, middle: f64, relief: f64) -> Result<Body> {
    let [w, h, s] = DIGIT;
    let (x, y) = (w / 2.0, h / 2.0);
    // Left, right, bottom and top of the seven bars.
    let places = [
        [-x, x, y - s, y],
        [x - s, x, 0.0, y],
        [x - s, x, -y, 0.0],
        [-x, x, -y, -y + s],
        [-x, -x + s, -y, 0.0],
        [-x, -x + s, 0.0, y],
        [-x, x, -s / 2.0, s / 2.0],
    ];
    let mut all = Vec::new();
    for (bit, [left, right, bottom, top]) in places.iter().enumerate() {
        if bars & (1 << bit) != 0 {
            let low = Vec3::new(middle + left, *bottom, PLATE);
            all.push(block(shapes, low, Vec3::new(middle + right, *top, PLATE + relief))?);
        }
    }
    join(shapes, &all.iter().collect::<Vec<_>>())
}

/// Two screws in the holes.
fn screws(stage: &mut Stage, wide: f64, upright: &Matrix) -> Result<()> {
    let mut heads = Vec::new();
    for side in [-1.0, 1.0] {
        let outline = polygon(&eight(at(side * (wide / 2.0 - 12.0), 0.0), 4.6))?;
        let head = raise(&mut stage.shapes, &level(PLATE + 0.05), &[outline], 2.0)?;
        let slot = block(
            &mut stage.shapes,
            Vec3::new(side * (wide / 2.0 - 12.0) - 3.5, -0.8, PLATE + 1.0),
            Vec3::new(side * (wide / 2.0 - 12.0) + 3.5, 0.8, PLATE + 3.0),
        )?;
        heads.push(echoes_kernel::cut(&stage.shapes, &head, &[&slot])?);
    }
    let heads = together(&heads)?;
    let heads = moved(&mut stage.shapes, &heads, upright)?;
    stage.show("Screws", Look::Brass, heads)
}
