// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The rear dropout of a bicycle frame: the flat face of the machined plate becomes a DXF drawing with every kind of
//! dimension, and the drawing that is read back is raised to a plate again.

use super::dropout_drawing::{Places, annotate, outline, places, way};
use super::sheet::{Sheet, show_at, standing};
use super::words::font;
use crate::draw::{at, level, polygon, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Shapes, Vec2, Vec3,
    file::dxf::{self, Choice, Document, How, Shape, Version},
    measure, moved,
    sketch::area_of_face,
    solid::{End, cone},
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "bicycle_dropout",
    name: "Rear dropout of a bicycle frame",
    about: "The small plate that holds the rear wheel and the gear changer. The flat face of the plate is written as a \
            drawing with its holes and slot, centre lines and six kinds of dimension, and the plate on the right is made \
            again from the file as it was read.",
    look_at: "The sheet on the left is the file: outline black, centre lines dashed, dimensions orange. The blue plate on \
              the right is made from the file, with tubes and axle where they belong; show the plate that was drawn to \
              compare. Change the slot or the hanger and the numbers follow.",
    variants: &["write splines, layers, dimensions", "read"],
    settings: &[
        Setting::length("slot", "Width of the axle slot", 10.0, 9.0, 12.0),
        Setting::length("drop", "Hanger hole below the axle", 28.0, 25.0, 34.0),
        Setting::angle("stay", "Slope of the seat stay", 52.0, 40.0, 65.0),
        Setting::length("thick", "Thickness of the plate", 6.0, 5.0, 8.0),
        Setting::switch("old", "Oldest release of the format", false),
    ],
    build,
};

/// The radius of the hub disc and the length of the two tube tabs.
pub(super) const HUB: f64 = 17.0;
pub(super) const REACH: f64 = 58.0;
/// The slope of the chain stay.
pub(super) const CHAIN: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slot, drop) = (values.number("slot")?, values.number("drop")?);
    let (stay, thick) = (values.angle("stay")?, values.number("thick")?);
    let old = values.is_on("old")?;
    let p = places(drop, stay);

    stage.step("The plate", format!("A plate of {thick} mm with an axle slot of {slot} mm and a hole for the gears."));
    let borders = outline(slot, &p)?;
    let plate = raise(&mut stage.shapes, &level(0.0), &borders, thick)?;
    let faces = topology(&stage.shapes, &plate)?;
    let mut top = None;
    for (number, _) in faces.faces.iter().enumerate() {
        if let Ok((frame, face)) = area_of_face(&stage.shapes, &faces, number as u32)
            && frame.z.z > 0.5
        {
            top = Some(face);
        }
    }
    let top = top.ok_or_else(|| Error::broken("the plate has no flat top"))?;
    stage.note("Area of the face", top.size, "mm²");

    stage.step("The drawing", "The borders of that face, centre lines in a second layer and dimensions in a third.");
    let mut document = Document::of_borders(&top.borders, "OUTLINE")?;
    annotate(&mut document, &p, stay)?;

    let version = if old { Version::R12 } else { Version::R2000 };
    stage.step("Write and read", "The drawing goes into a DXF file and is read back from its bytes.");
    let bytes = document.write(&How { version, words: 8.0, digits: 1, ..How::default() })?;
    let read = dxf::read(&bytes)?;
    stage.note("Size of the file", bytes.len() as f64, "bytes");
    let layers = ["OUTLINE"];
    let choice = Choice { layers: Some(&layers), ..Choice::default() };
    let areas = read.sketch(&choice).and_then(|sketch| sketch.filled())?;
    let [back] = &areas[..] else { return Err(Error::broken("the outline holds one area")) };
    stage.proof("Area read back from the file", back.size, "mm²", top.size);

    let sizes = read.entities.iter().filter_map(|e| match &e.shape {
        Shape::Dimension(one) => Some(one.size()),
        _ => None,
    });
    let sizes = sizes.collect::<std::result::Result<Vec<_>, _>>()?;
    stage.proof("Dimensions in the file", sizes.len() as f64, "", 7.0);
    let [height, along, angle, radius, diameter, x, y] = sizes[..] else {
        return Err(Error::broken("seven dimensions"));
    };
    stage.proof("Hanger hole below the axle", height, "mm", drop);
    stage.proof("Axle to the seat stay hole", along, "mm", 44.0);
    stage.proof("Angle between the stays", angle.to_degrees(), "deg", stay.to_degrees() - CHAIN);
    stage.proof("Radius at the hub", radius, "mm", HUB);
    stage.proof("Hanger thread hole", diameter, "mm", 10.0);
    stage.proof("Chain stay hole from the axle, along x", x, "mm", 44.0 * CHAIN.to_radians().cos());
    stage.proof("Seat stay hole from the axle, along y", y, "mm", 44.0 * stay.sin());

    stage.step("The sheet", "What stands in the file, on a sheet that stands upright beside the plates.");
    let left = standing(Vec3::ZERO);
    let sheet = Sheet { low: Vec2::new(-66.0, -62.0), size: Vec2::new(170.0, 160.0), wire: 2.0 };
    sheet.paper(stage, &left)?;
    sheet.layers(stage, &read, &left)?;
    sheet.dimensions(stage, &read, &left, &font()?)?;

    stage.step(
        "The plate from the file",
        "The outline of the file, raised again at the same size, with tubes and axle.",
    );
    let again = raise(&mut stage.shapes, &level(0.0), &back.borders, thick)?;
    let volume = measure(&stage.shapes, &again)?.volume;
    stage.proof("Volume of the plate made from the file", volume, "mm³", top.size * thick);
    let right = standing(Vec3::new(140.0, 0.0, 0.0));
    let drawn = moved(&mut stage.shapes, &plate, &standing(Vec3::new(140.0, 60.0, 0.0)))?;
    stage.before("Plate that was drawn", drawn)?;
    show_at(stage, "Dropout from the file", Look::Blue, again, &right)?;
    let beside = Frame { origin: right.origin, x: right.x, y: right.y, z: right.z };
    frame(stage, &beside, &p, slot, thick)
}

/// The two tubes that are welded to the tabs, and the axle with its nuts in the slot.
fn frame(stage: &mut Stage, place: &Frame, p: &Places, slot: f64, thick: f64) -> Result<()> {
    let middle = |spot: Vec3| place.point(spot + Vec3::Z * (thick / 2.0));
    let tube = |shapes: &mut Shapes, along: Vec3, radius: f64| -> Result<_> {
        let end = |s: f64| End { centre: middle(along * s), radius };
        cone(shapes, end(48.0), end(108.0))
    };
    let chain = tube(&mut stage.shapes, p.chain * (1.0 / REACH), 8.0)?;
    let seat = tube(&mut stage.shapes, p.seat * (1.0 / REACH), 7.0)?;
    stage.show("Chain stay", Look::Red, chain)?;
    stage.show("Seat stay", Look::Red, seat)?;
    let at_z = |z: f64| place.point(Vec3::Z * z);
    let axle = rod(&mut stage.shapes, at_z(-26.0), at_z(thick + 22.0), slot / 2.0 - 0.05)?;
    stage.show("Axle", Look::Steel, axle)?;
    let corner = |k: u32| way(TAU * f64::from(k) / 6.0) * 9.0;
    let hexagon = polygon(&(0..6).map(corner).collect::<Vec<_>>())?;
    let bore = round_hole(at(0.0, 0.0), slot / 2.0);
    let mut nuts = Vec::new();
    for z in [-9.0, thick + 2.0] {
        let spot = Frame { origin: at_z(z), ..*place };
        nuts.push(raise(&mut stage.shapes, &spot, &[hexagon.clone(), bore.clone()], 7.0)?);
    }
    stage.show("Nuts", Look::Brass, together(&nuts)?)
}
