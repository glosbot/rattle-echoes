// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The routing templates of an electric guitar body: a free outline as an exact spline, pockets with their depths, drill
//! holes and dimensions, written as a DXF file and read back.

use super::guitar_drawing::{dimensions, drawing, extremes, outline};
use super::sheet::{Sheet, show_at, standing};
use super::words::font;
use crate::draw::{at, border, level, polygon, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Matrix, Result, Shapes, Vec2, Vec3,
    curve::Curve,
    cut,
    file::dxf::{self, Choice, Document, How, Shape},
    measure, moved,
    sketch::Border,
    solid::{End, cone},
};

pub(super) const EXAMPLE: Example = Example {
    key: "guitar_templates",
    name: "Routing templates of an electric guitar",
    about: "The drawing from which a solid guitar body is made: the outline as one exact spline, the pockets for neck, \
            pickups and controls with their depths, the holes, a dashed centre line and the dimensions, each kind in its \
            own layer. The guitar is built from the file as it was read back.",
    look_at: "The white sheet at the top is the file: each layer has its colour, the dimensions are orange. The red body \
              below it is routed from those curves. Lift the parts to see the pockets, and change the waist: the spline \
              and the sizes in the drawing follow.",
    variants: &["write splines, layers, dimensions", "read"],
    settings: &[
        Setting::length("length", "Length of the body", 440.0, 420.0, 460.0),
        Setting::length("waist", "Half width at the waist", 106.0, 92.0, 122.0),
        Setting::count("pickups", "Pickups", 3, 1, 3),
        Setting::count("knobs", "Knobs", 3, 1, 3),
        Setting::length("lift", "Parts lifted off the body", 55.0, 0.0, 80.0),
    ],
    build,
};

/// The thickness of the body, and the depths of the pockets.
pub(super) const THICK: f64 = 45.0;
pub(super) const NECK_DEEP: f64 = 16.0;
pub(super) const PICKUP_DEEP: f64 = 19.0;
pub(super) const CONTROL_DEEP: f64 = 30.0;
/// Where the pickups sit for each count, the height of the knobs' row, and where the bridge is screwed on.
pub(super) const PICKUPS: [&[f64]; 3] = [&[230.0], &[160.0, 250.0], &[150.0, 205.0, 260.0]];
pub(super) const KNOB_ROW: f64 = -92.0;
pub(super) const BRIDGE: f64 = 95.0;

/// The borders of the entities of one layer as the file has them, each with the depth that the file gives.
fn pockets(document: &Document, layer: &str) -> Vec<(Border, f64)> {
    let of_shape = |shape: &Shape| match shape {
        Shape::Curve(piece) => Some(border([piece.clone()])),
        Shape::Polyline(one) => Some(border(dxf::pieces(&one.corners, one.closed))),
        _ => None,
    };
    let mine = document.entities.iter().filter(|entity| entity.layer == layer);
    mine.filter_map(|entity| Some((of_shape(&entity.shape)?, -entity.thickness))).collect()
}

fn prisms(
    shapes: &mut Shapes,
    list: &[(Border, f64)],
    from: impl Fn(f64) -> (f64, f64),
) -> Result<Vec<echoes_kernel::Body>> {
    list.iter()
        .map(|(one, deep)| {
            let (low, high) = from(*deep);
            raise(shapes, &level(low), std::slice::from_ref(one), high - low)
        })
        .collect()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, waist) = (values.number("length")?, values.number("waist")?);
    let (pickups, knobs) = (values.count("pickups")?, values.count("knobs")?);
    let lift = values.number("lift")?;

    stage.step("Draw", format!("A body of {length} mm as one spline through 18 points, pockets, {knobs} knobs."));
    let mut document = drawing(length, waist, pickups, knobs)?;
    dimensions(&mut document, pickups)?;

    stage.step("Write", "A DXF file of release 2000: splines, arcs, layers, line types and dimensions as they are.");
    let bytes = document.write(&How { words: 24.0, digits: 0, ..How::default() })?;
    stage.note("Size of the file", bytes.len() as f64, "bytes");

    stage.step("Read back", "The bytes are read again. Everything after this step comes out of that reading.");
    let read = dxf::read(&bytes)?;
    let splines =
        read.entities.iter().filter(|e| matches!(&e.shape, Shape::Curve(s) if matches!(s.curve, Curve::Spline(_))));
    stage.proof("Splines in the file", splines.count() as f64, "", 2.0);
    let sizes: Vec<f64> = read
        .entities
        .iter()
        .filter_map(|e| match &e.shape {
            Shape::Dimension(one) => Some(one.size()),
            _ => None,
        })
        .collect::<std::result::Result<_, _>>()?;
    stage.proof("Dimensions in the file", sizes.len() as f64, "", 4.0);

    stage.step("The sheet", "What stands in the file, on a sheet that stands behind the guitar.");
    // Above the guitar, so that both face the front.
    let above = standing(Vec3::new(60.0, 0.0, 400.0));
    let sheet = Sheet { low: Vec2::new(-95.0, -240.0), size: Vec2::new(615.0, 430.0), wire: 5.5 };
    sheet.paper(stage, &above)?;
    sheet.layers(stage, &read, &above)?;
    sheet.dimensions(stage, &read, &above, &font()?)?;

    stage.step("The blank", "The outline of the file, filled and raised to the thickness of the body.");
    let layers = ["BODY"];
    let choice = Choice { layers: Some(&layers), ..Choice::default() };
    let areas = read.sketch(&choice).and_then(|sketch| sketch.filled())?;
    let [area] = &areas[..] else { return Err(Error::broken("the outline holds one area")) };
    let blank = raise(&mut stage.shapes, &level(0.0), &area.borders, THICK)?;
    let drawn = raise(&mut stage.shapes, &level(0.0), &[border([outline(length, waist)?])], THICK)?;
    let volume = measure(&stage.shapes, &blank)?.volume;
    stage.proof("Volume of the blank, from the file", volume, "mm³", measure(&stage.shapes, &drawn)?.volume);
    let upright = standing(Vec3::ZERO);
    let flat = moved(&mut stage.shapes, &blank, &upright)?;
    stage.before("Blank", flat)?;

    stage.step("Route", "Each pocket to the depth that the file holds for it, the controls from the back.");
    let mut tools = Vec::new();
    for layer in ["NECK", "PICKUPS", "DRILL"] {
        tools.extend(prisms(&mut stage.shapes, &pockets(&read, layer), |deep| (THICK - deep, THICK + 2.0))?);
    }
    tools.extend(prisms(&mut stage.shapes, &pockets(&read, "CONTROL"), |deep| (-2.0, deep))?);
    let body = cut(&stage.shapes, &blank, &tools.iter().collect::<Vec<_>>())?;
    show_at(stage, "Body", Look::Red, body, &upright)?;

    let [left, right, front, back] = extremes(&outline(length, waist)?)?;
    stage.proof("Length, from the dimension in the file", sizes[0], "mm", right.x - left.x);
    stage.proof("Width, from the dimension in the file", sizes[1], "mm", back.y - front.y);
    stage.proof("Neck pocket, from the dimension in the file", sizes[2], "mm", 56.0);

    stage.step("Hardware", "Pickups, knobs and the neck go where the file has their pockets and holes.");
    hardware(stage, &read, knobs, lift, &upright)
}

fn hardware(stage: &mut Stage, read: &Document, knobs: u32, lift: f64, place: &Matrix) -> Result<()> {
    let mut black = Vec::new();
    for (one, deep) in pockets(read, "PICKUPS") {
        let x = one.iter().map(|(_, piece)| piece.bounds().1.x).fold(f64::MIN, f64::max) - 18.0;
        let cover = rounded_rectangle(at(x - 17.0, -45.0), at(x + 17.0, 45.0), 7.0)?;
        black.push(raise(&mut stage.shapes, &level(THICK - deep + lift), &[cover], deep + 4.0)?);
    }
    show_at(stage, "Pickups", Look::Black, together(&black)?, place)?;
    let mut caps = Vec::new();
    for i in 0..knobs {
        let foot = at(78.0 + 26.0 * f64::from(i), KNOB_ROW) + Vec3::Z * (THICK + lift);
        let end = |z: f64, radius: f64| End { centre: foot + Vec3::Z * z, radius };
        caps.push(cone(&mut stage.shapes, end(0.0, 11.0), end(15.0, 9.0))?);
    }
    show_at(stage, "Knobs", Look::Brass, together(&caps)?, place)?;
    // The neck with its head, seen from the front.
    let neck = [
        at(291.0, -27.5),
        at(366.0, -27.5),
        at(655.0, -22.0),
        at(700.0, -34.0),
        at(790.0, -40.0),
        at(796.0, 6.0),
        at(750.0, 30.0),
        at(655.0, 22.0),
        at(366.0, 27.5),
        at(291.0, 27.5),
    ];
    let neck = raise(&mut stage.shapes, &level(THICK - NECK_DEEP + lift), &[polygon(&neck)?], NECK_DEEP + 5.0)?;
    show_at(stage, "Neck", Look::Wood, neck, place)
}
