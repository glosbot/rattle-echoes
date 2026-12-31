// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A violin front: splines and arcs from a DXF file, with layers that say how deep each curve goes.

use super::dxf_help::{VARIANT, areas, bytes, kinds, layer_curves, raised, shifted, show_curves, size};
use super::violin_drawing::{DRAWN, drawing};
use crate::draw::{level, raise, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3,
    curve::Segment,
    cut,
    file::dxf::{self, Choice},
    measure,
};

pub(super) const EXAMPLE: Example = Example {
    key: "violin",
    name: "Violin front from a drawing",
    about: "The front of a violin, as a maker would draw it: the outline in splines and arcs, two f shaped sound holes, \
            the groove of the edge inlay, and the footprints of neck, fingerboard, tailpiece and bridge. The design \
            writes these curves into a DXF file, reads it back and makes the instrument from the layers.",
    look_at: "The coloured wires on the left are the drawing: red is cut through, blue is a shallow groove, green is \
              raised on top. Change the length of the body and the whole drawing is read larger or smaller.",
    variants: &[VARIANT],
    settings: &[
        Setting::length("length", "Length of the body", 260.0, 200.0, 356.0),
        Setting::length("plate", "Thickness of the front", 5.0, 4.0, 7.0),
        Setting::length("groove", "Depth of the inlay groove", 1.4, 0.6, 2.0),
        Setting::switch("fittings", "Neck, fingerboard, tailpiece and bridge", true),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, plate, depth) = (values.number("length")?, values.number("plate")?, values.number("groove")?);
    let scale = length / DRAWN;

    stage.step("Draw", "Outline, sound holes, inlay and fittings are drawn full size, each in a layer of its own.");
    let file = bytes(&drawing()?)?;
    stage.note("Size of the file", file.len() as f64, "bytes");

    stage
        .step("Read the file", format!("All curves come back as sketch curves, read at {:.0} percent.", scale * 100.0));
    let read = dxf::read(&file)?;
    let choice = |layers: &'static [&'static str]| Choice { layers: Some(layers), scale, ..Choice::default() };
    let all = read.curves(&Choice { scale, ..Choice::default() })?;
    let pieces: Vec<Segment> = all.into_iter().map(|(_, piece)| piece).collect();
    let [lines, arcs, splines] = kinds(&pieces);
    stage.note("Straight lines", lines as f64, "");
    stage.note("Circles and arcs", arcs as f64, "");
    stage.note("Splines", splines as f64, "");
    let aside = shifted(Vec3::new(-270.0 * scale - 20.0, 0.0, 0.0));
    show_curves(stage, "Drawing: cut through", Look::Red, &layer_curves(&read, "CUT", scale)?, &aside, 1.6)?;
    show_curves(stage, "Drawing: groove", Look::Blue, &layer_curves(&read, "GROOVE", scale)?, &aside, 1.2)?;
    let mut top = Vec::new();
    for layer in ["NECK", "PEGS", "BOARD", "TAIL", "BRIDGE"] {
        top.extend(layer_curves(&read, layer, scale)?);
    }
    show_curves(stage, "Drawing: on top", Look::Green, &top, &aside, 1.6)?;

    stage.step("The front", format!("The outline of the layer CUT, {plate} mm thick, with both sound holes cut out."));
    let front = areas(&read, choice(&["CUT"]))?;
    let body = raised(stage, &front, 0.0, plate)?;
    stage.proof(
        "Volume of the front before the groove",
        measure(&stage.shapes, &body)?.volume,
        "mm³",
        size(&front) * plate,
    );
    stage.before("Front without the groove", body.clone())?;

    stage.step("The inlay groove", format!("The bands of the layer GROOVE are cut {depth} mm deep into the top."));
    let bands = areas(&read, choice(&["GROOVE"]))?;
    let tools = raised(stage, &bands, plate - depth, depth + 1.0)?;
    stage.tool("Groove cutter", tools.clone())?;
    let grooved = cut(&stage.shapes, &body, &[&tools])?;
    let left = size(&front) * plate - size(&bands) * depth;
    stage.proof("Volume of the front with the groove", measure(&stage.shapes, &grooved)?.volume, "mm³", left);
    stage.show("Front", Look::Wood, grooved)?;

    if values.is_on("fittings")? {
        stage.step(
            "Fittings",
            "Each of the other layers is pushed up from the front to its own height, the neck below the board.",
        );
        let neck = areas(&read, choice(&["NECK"]))?;
        let body = raised(stage, &neck, plate, 6.0)?;
        stage.show("Neck", Look::Wood, body)?;
        let pegs = areas(&read, choice(&["PEGS"]))?;
        let mut all = Vec::new();
        for area in &pegs {
            all.push(raise(&mut stage.shapes, &area.place_in(&level(plate + 1.0)), &area.borders, 4.0)?);
        }
        stage.show("Pegs", Look::Black, together(&all)?)?;
        let board = areas(&read, choice(&["BOARD"]))?;
        let body = raised(stage, &board, plate + 6.0, 3.0)?;
        stage.show("Fingerboard", Look::Black, body)?;
        let tail = areas(&read, choice(&["TAIL"]))?;
        let body = raised(stage, &tail, plate, 4.0)?;
        stage.show("Tailpiece", Look::Black, body)?;
        let bridge = areas(&read, choice(&["BRIDGE"]))?;
        let body = raised(stage, &bridge, plate, 14.0 * scale + 3.0)?;
        stage.show("Bridge", Look::White, body)?;
    }
    Ok(())
}
