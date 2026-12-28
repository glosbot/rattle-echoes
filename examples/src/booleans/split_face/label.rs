// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bottle with places for paint: a label with a window, thrown onto the round wall from the front.

use crate::draw::{at, polygon, rectangle, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Topology, Vec3,
    face::{FaceKnife, split_face},
    join, moved,
    solid::{End, cone},
    split::partition::faces_alone,
    surface::thicken,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "label",
    name: "Bottle with a label field",
    about: "Where a bottle gets its label and its ring of paint, the face is divided, so that each field can be \
            coloured on its own. A drawing of the field is thrown straight onto the round wall; two level planes mark \
            the ring on the neck.",
    look_at: "The white label and the red diamond in its window are two parts of the old round wall. Beside the bottle \
              they are shown again, taken off: the straight drawing has bent around the bottle. Change its width.",
    variants: &["by a plane, a surface or a sketch thrown onto it"],
    settings: &[
        Setting::length("width", "Width of the label", 34.0, 24.0, 42.0),
        Setting::length("height", "Height of the label", 34.0, 24.0, 40.0),
        Setting::length("window", "Half the width of the diamond", 8.0, 5.0, 10.0),
        Setting::length("ring", "Width of the ring on the neck", 5.0, 3.0, 9.0),
    ],
    build,
};

/// Radius of the bottle and of its neck, the height of the wall, of the shoulder's end and of the mouth.
const RADIUS: f64 = 24.0;
const NECK: f64 = 9.0;
const WALL: f64 = 62.0;
const SHOULDER: f64 = 76.0;
const MOUTH: f64 = 94.0;
/// The middle of the label, and the thickness of the paint.
const MIDDLE: f64 = 31.0;
const PAINT: f64 = 0.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (half, tall) = (values.number("width")? / 2.0, values.number("height")? / 2.0);
    let (a, ring) = (values.number("window")?, values.number("ring")?);
    // The diamond is as much taller than wide as this.
    let b = a * 1.35;

    stage.step("Bottle", "A round wall, a sloped shoulder and a neck.");
    let shapes = &mut stage.shapes;
    let wall = rod(shapes, Vec3::ZERO, Vec3::Z * WALL, RADIUS)?;
    let low = End { centre: Vec3::Z * WALL, radius: RADIUS };
    let shoulder = cone(shapes, low, End { centre: Vec3::Z * SHOULDER, radius: NECK })?;
    let neck = rod(shapes, Vec3::Z * SHOULDER, Vec3::Z * MOUTH, NECK)?;
    let bottle = join(shapes, &[&wall, &shoulder, &neck])?;
    stage.before("Bottle with whole faces", bottle.clone())?;

    stage.step("Label field", "A rectangle with a diamond inside, drawn from the front and thrown onto the wall.");
    // Seen from the front: x to the right, y up.
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let field = rectangle(at(-half, MIDDLE - tall), at(half, MIDDLE + tall))?;
    let window = polygon(&[at(-a, MIDDLE), at(0.0, MIDDLE - b), at(a, MIDDLE), at(0.0, MIDDLE + b)])?;
    let parts = topology(&stage.shapes, &bottle)?;
    let round = only(&parts, |c| (c.z - WALL / 2.0).abs() < 1.0)?;
    let drawing = [field, window];
    let knife = FaceKnife::Sketch(&front, &drawing);
    let bottle = split_face(&mut stage.shapes, &bottle, &parts, &round, knife)?;

    stage.step(
        "Ring on the neck",
        format!("Two level planes, {ring} mm apart, cut a ring out of the face of the neck."),
    );
    let mut bottle = bottle;
    let middle = (SHOULDER + MOUTH) / 2.0;
    for height in [middle - ring / 2.0, middle + ring / 2.0] {
        let parts = topology(&stage.shapes, &bottle)?;
        let neck = only(&parts, |c| c.z > SHOULDER + 0.1 && c.z < MOUTH - 0.1 && c.z > height - ring)?;
        let plane = Frame { origin: Vec3::Z * height, ..Frame::WORLD };
        bottle = split_face(&mut stage.shapes, &bottle, &parts, &neck, FaceKnife::Plane(&plane))?;
    }

    stage.step("Paint", "Each field gets a thin coat of its colour, on the bottle and once more beside it.");
    let parts = topology(&stage.shapes, &bottle)?;
    // The drawing went through the whole bottle: take the fields on the front.
    let ahead = |c: Vec3| c.y < -RADIUS / 2.0;
    let fields: Vec<u32> = (0..).zip(&parts.faces).filter(|(_, f)| ahead(f.centre)).map(|(n, _)| n).collect();
    let [one, two] = fields[..] else { return Err(Error::broken("the label has not two fields on the front")) };
    let holed = |number: u32| parts.faces[number as usize].loops.len() == 2;
    let (label, diamond) = if holed(one) { (one, two) } else { (two, one) };
    // On a round wall a width w becomes an arc; a slanted side of the diamond is added up with an integral.
    let flat = 2.0 * RADIUS * (half / RADIUS).asin() * 2.0 * tall;
    let inside = 4.0 * RADIUS * b / a * (a * (a / RADIUS).asin() + (RADIUS * RADIUS - a * a).sqrt() - RADIUS);
    stage.proof("Area of the label", parts.faces[label as usize].area, "mm²", flat - inside);
    stage.proof("Area of the diamond", parts.faces[diamond as usize].area, "mm²", inside);
    let band = only(&parts, |c| (c.z - middle).abs() < ring / 4.0 && c.x.abs() < 0.1 && c.y.abs() < 0.1)?;
    let area = 2.0 * std::f64::consts::PI * NECK * ring;
    stage.proof("Area of the ring", parts.faces[band[0] as usize].area, "mm²", area);

    stage.show("Bottle", Look::Green, bottle.clone())?;
    let beside = Vec3::new(2.0 * RADIUS + 12.0, 0.0, 0.0);
    for (name, look, number) in [("Label", Look::White, label), ("Diamond", Look::Red, diamond)] {
        let coat = painted(stage, &bottle, &parts, number)?;
        stage.show(format!("{name} on the bottle"), look, coat.clone())?;
        let apart = if number == diamond { beside - Vec3::Y * 9.0 } else { beside };
        let copy = moved(&mut stage.shapes, &coat, &Matrix { origin: apart, ..Matrix::IDENTITY })?;
        stage.show(format!("{name} taken off"), look, copy)?;
    }
    let coat = painted(stage, &bottle, &parts, band[0])?;
    stage.show("Ring on the neck", Look::Yellow, coat)?;
    let cap = rod(&mut stage.shapes, Vec3::Z * MOUTH, Vec3::Z * (MOUTH + 7.0), NECK + 1.0)?;
    stage.show("Cap", Look::Black, cap)
}

/// The one face whose centre this function chooses.
fn only(parts: &Topology, choose: impl Fn(Vec3) -> bool) -> Result<[u32; 1]> {
    let mut found = (0..).zip(&parts.faces).filter(|(_, face)| choose(face.centre)).map(|(number, _)| number);
    match (found.next(), found.next()) {
        (Some(number), None) => Ok([number]),
        _ => Err(Error::broken("not one face was chosen")),
    }
}

/// A thin solid that lies on one face.
fn painted(stage: &mut Stage, body: &Body, parts: &Topology, face: u32) -> Result<Body> {
    let sheet = faces_alone(&mut stage.shapes, body, parts, &[face])?;
    let coat = thicken(&mut stage.shapes, &sheet, PAINT, false)?;
    Ok(coat)
}
