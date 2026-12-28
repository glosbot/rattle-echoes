// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Words bent around round walls: jars, a ball and a flower pot, labelled in two scripts.

use super::{about, by_font, covered, face, fonts, letters};
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3, cut, join, measure,
    relief::{Ends, Relief, Seat, letters_straight, letters_wrapped},
    sketch::Area,
    solid::{End, cone, sphere},
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "kitchen_jars",
    name: "Kitchen jars with labels",
    about: "Two jars, a round jam pot and a pot for basil, labelled in two scripts. On the jars and on the pot the words \
            are bent around the wall like a paper label. On the ball they are pushed straight onto it. Arabic letters \
            join each other and run from right to left without any extra work.",
    look_at: "Turn the jars and look along the wall: every letter has the same height everywhere. Choose Hebrew, or cut the \
              words into the clay instead of raising them.",
    variants: &[
        "bent around a cylinder or cone",
        "right to left and joined scripts",
        "raised from flat and round faces or cut into them",
    ],
    settings: &[
        Setting::choice("second", "Second script", &["Arabic", "Hebrew", "None"]),
        Setting::choice("relief", "Letters", &["Raised", "Cut into the clay"]),
        Setting::length("size", "Height of the letters", 9.0, 5.0, 10.0),
        Setting::length("thick", "How far they stand out or go in", 1.5, 0.5, 2.5),
    ],
    build,
};

/// The radius of the jars, their height, and the radius of the jam pot.
const JAR: f64 = 21.0;
const HIGH: f64 = 52.0;
const BALL: f64 = 22.0;
/// Coloured letters are a part of their own, so far away from the wall.
const GAP: f64 = 0.02;
/// Where the words face and where they lead: turned a little towards the first view, so that one reads them whole.
const FACING: Vec3 = Vec3 { x: 0.5, y: -0.8660254037844386, z: 0.0 };
const ALONG: Vec3 = Vec3 { x: 0.8660254037844386, y: 0.5, z: 0.0 };

/// What stands in the row: its place, colour, and words in English, Arabic and Hebrew.
const ROW: [(f64, &str, Look, [&str; 3]); 4] = [
    (-78.0, "Tea jar", Look::Blue, ["TEA", "شاي", "תה"]),
    (-28.0, "Salt jar", Look::Red, ["SALT", "ملح", "מלח"]),
    (26.0, "Jam pot", Look::White, ["JAM", "", ""]),
    (82.0, "Basil pot", Look::Copper, ["BASIL", "ريحان", "ריחן"]),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let font = face(&fonts()?, &["DejaVu Sans", "Arial"], true, false)?;
    let (size, thick) = (values.number("size")?, values.number("thick")?);
    let relief = if values.choice("relief")? == "Raised" { Relief::Raised } else { Relief::Cut };
    let second = values.choice("second")?;

    for (x, name, look, words) in ROW {
        stage.step(
            name,
            format!("The words {}, {size} mm high, stand {thick} mm out of the wall or go as deep into it.", words[0]),
        );
        // On the ball there is one word only: it is by far the slowest place for letters.
        let text = match second {
            _ if name == "Jam pot" => words[0].to_string(),
            "Arabic" => format!("{}\n{}", words[0], words[1]),
            "Hebrew" => format!("{}\n{}", words[0], words[2]),
            _ => words[0].to_string(),
        };
        // Long words get smaller letters, so that they stay on the front.
        let size = size * (4.0 / words[0].len() as f64).min(1.0);
        let flat = letters(&text, size, about(0.0, 0.0), &by_font(), &font)?;
        let shapes = &mut stage.shapes;
        let (plain, larger) = (vessel(shapes, name, x, 0.0)?, vessel(shapes, name, x, GAP)?);
        let done = labelled(shapes, name, x, &plain, &flat, thick, relief)?;
        if name.ends_with("jar") {
            // The areas keep their size on the wall itself. Outside of it they get wider with the radius, inside narrower.
            let to = if relief == Relief::Raised { JAR + thick } else { JAR - thick };
            let expected = covered(&flat) * (to * to - JAR * JAR).abs() / (2.0 * JAR);
            let changed = measure(shapes, &done)?.volume - measure(shapes, &plain)?.volume;
            stage.proof(format!("{name}, clay of the letters"), changed.abs(), "mm³", expected);
        }
        if relief == Relief::Raised {
            let painted = cut(&stage.shapes, &done, &[&larger])?;
            stage.show(name, look, plain)?;
            stage.show(
                format!("{name}, letters"),
                if look == Look::White { Look::Blue } else { Look::White },
                painted,
            )?;
        } else {
            stage.before(format!("{name} without letters"), plain)?;
            stage.show(name, look, done)?;
        }
    }

    stage.step("Lids and basil", "Wooden lids with a knob, and a green bush in the pot.");
    for (number, x) in [ROW[0].0, ROW[1].0, ROW[2].0].into_iter().enumerate() {
        let low = if number < 2 { HIGH } else { 2.0 * BALL - 4.0 };
        let wide = if number < 2 { JAR + 1.0 } else { 14.0 };
        let point = |z: f64| Vec3::new(x, 0.0, low + z);
        let lid = rod(&mut stage.shapes, point(0.1), point(5.0), wide)?;
        let knob = sphere(&mut stage.shapes, point(10.0), 6.0)?;
        let lid = join(&stage.shapes, &[&lid, &knob])?;
        stage.show(format!("Lid {}", number + 1), Look::Wood, lid)?;
    }
    let leaf = |x: f64, y: f64, z: f64| Vec3::new(ROW[3].0 + x, y, HIGH + z);
    let places = [
        (leaf(0.0, 0.0, 16.0), 14.0),
        (leaf(-12.0, -3.0, 11.0), 10.0),
        (leaf(11.0, 4.0, 11.0), 11.0),
        (leaf(3.0, -10.0, 9.0), 8.5),
    ];
    let leaves = places.iter().map(|(place, radius)| sphere(&mut stage.shapes, *place, *radius));
    let leaves = leaves.collect::<Result<Vec<_>>>()?;
    let bush = join(&stage.shapes, &leaves.iter().collect::<Vec<_>>())?;
    stage.show("Basil", Look::Green, bush)
}

/// A jar, the jam pot or the flower pot, larger by a little when asked for.
fn vessel(shapes: &mut Shapes, name: &str, x: f64, more: f64) -> Result<Body> {
    let end = |z: f64, radius: f64| End { centre: Vec3::new(x, 0.0, z), radius: radius + more };
    match name {
        "Jam pot" => {
            let ball = sphere(shapes, Vec3::new(x, 0.0, BALL - 2.0), BALL + more)?;
            // Flat below, so that it stands, and flat above for the lid.
            let room = cone(shapes, end(0.0, 40.0), end(2.0 * BALL - 4.0, 40.0))?;
            echoes_kernel::intersect(shapes, &ball, &room)
        }
        "Basil pot" => cone(shapes, end(0.0, 17.0), end(HIGH, 26.0)),
        _ => cone(shapes, end(0.0, JAR), end(HIGH, JAR)),
    }
}

/// The vessel with the words on its front.
fn labelled(
    shapes: &mut Shapes,
    name: &str,
    x: f64,
    plain: &Body,
    flat: &[Area],
    thick: f64,
    relief: Relief,
) -> Result<Body> {
    if name == "Jam pot" {
        let origin = Vec3::new(x, 0.0, BALL - 2.0) + FACING * 40.0;
        let place = Frame { origin, x: ALONG, y: Vec3::Z, z: FACING };
        return letters_straight(shapes, plain, flat, &place, thick, relief, Ends::Along);
    }
    let faces = topology(shapes, plain)?;
    let round = |face: &echoes_kernel::Face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. });
    let wall = faces.faces.iter().position(round).ok_or_else(|| Error::broken("a jar without a wall"))?;
    let front = if name == "Basil pot" { 21.5 } else { JAR };
    let seat = Seat { point: Vec3::new(x, 0.0, HIGH / 2.0) + FACING * front, direction: ALONG };
    letters_wrapped(shapes, plain, wall as u32, flat, &seat, thick, relief)
}
