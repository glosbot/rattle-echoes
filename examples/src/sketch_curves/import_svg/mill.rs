// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pepper mill, turned from half outlines in one DXF file whose corners the draughtsman did not quite close.

use super::dxf_help::{VARIANT, arc_through, areas, bytes, document, kinds, polyline, show_curves, spline};
use crate::draw::{at, dots, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    file::dxf::{self, Choice, Entity, Shape, Units},
    measure,
    solid::{Revolve, revolve},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "mill",
    name: "Pepper mill from half outlines",
    about: "A turned pepper mill: wooden body and cap, brass ring and knob, steel shaft and grinder. A turner needs \
            only one side of each part, so the drawing holds half outlines of splines, ellipse pieces, arcs and lines. \
            Some lines stop short of the next curve; the reader closes these gaps before the parts are turned.",
    look_at: "The drawing stands left of the mill, lines blue, arcs and ellipses red, splines green, the axis yellow. \
              The dots mark the ends that hung loose in the file. Make the gaps larger or slim the waist.",
    variants: &[VARIANT],
    settings: &[
        Setting::length("waist", "Radius of the waist in the drawing", 19.0, 16.0, 23.0),
        Setting::length("gaps", "Gaps that the drawing leaves", 0.3, 0.0, 0.6),
        Setting::length("height", "Height of the mill", 200.0, 160.0, 240.0),
        Setting::switch("open", "Cut a quarter open", true),
    ],
    build,
};

/// The height of the mill as drawn, and the gap up to which the reader joins ends.
const DRAWN: f64 = 208.0;
const CLOSES: f64 = 0.8;

/// A piece of an ellipse around a point on the axis, from one angle to another.
fn ellipse(height: f64, radius: f64, up: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: at(0.0, height), ..Frame::WORLD };
    Segment { curve: Curve::Ellipse { frame, major: radius, minor: up }, start: from, end: to }
}

/// The half outlines, x the radius and y the height, each closed, one layer for each part.
fn outlines(waist: f64) -> Result<Vec<(&'static str, Vec<Segment>)>> {
    let straight = |a: (f64, f64), b: (f64, f64)| line(at(a.0, a.1), at(b.0, b.1));
    // The dome of the cap is an ellipse; at this angle it meets the neck of the knob.
    let dome = ellipse(172.0, 24.0, 20.0, 0.0, (6.0f64 / 24.0).acos());
    let tip = dome.end_point().y;
    let body = vec![
        straight((18.0, 0.0), (26.0, 0.0))?,
        arc_through((26.0, 0.0), (29.0, 5.0), (27.0, 11.0)),
        spline(&[(27.0, 11.0), (22.0, 40.0), (waist, 82.0), (23.0, 115.0), (28.0, 134.0), (17.0, 155.0)], None, None)?,
        straight((17.0, 155.0), (10.0, 155.0))?,
        straight((10.0, 155.0), (10.0, 24.0))?,
        straight((10.0, 24.0), (18.0, 24.0))?,
        straight((18.0, 24.0), (18.0, 0.0))?,
    ];
    let cap = vec![
        straight((3.0, 158.0), (19.0, 158.0))?,
        arc_through((19.0, 158.0), (23.6, 164.0), (24.0, 172.0)),
        dome,
        straight((6.0, tip), (3.0, tip))?,
        straight((3.0, tip), (3.0, 158.0))?,
    ];
    let neck = tip + 5.0;
    // Where the ellipse of the knob comes down to the height of its neck.
    let low = -(6.0f64 / 7.0).asin();
    let knob = vec![
        straight((3.0, tip), (8.0, tip))?,
        spline(&[(8.0, tip), (5.0, tip + 2.5), (10.0 * low.cos(), neck)], None, None)?,
        ellipse(neck + 6.0, 10.0, 7.0, low, PI / 2.0),
        straight((0.0, neck + 13.0), (0.0, neck))?,
        straight((0.0, neck), (3.0, neck))?,
        straight((3.0, neck), (3.0, tip))?,
    ];
    let shaft_top = neck;
    let shaft = vec![
        straight((0.0, 2.0), (3.0, 2.0))?,
        straight((3.0, 2.0), (3.0, shaft_top))?,
        straight((3.0, shaft_top), (0.0, shaft_top))?,
        straight((0.0, shaft_top), (0.0, 2.0))?,
    ];
    Ok(vec![("BODY", body), ("CAP", cap), ("KNOB", knob), ("SHAFT", shaft)])
}

/// Whether a line stops short in the file: one that is long enough and does not run along the axis.
fn stops_short(piece: &Segment) -> bool {
    let long = piece.end - piece.start > 4.0 && piece.start_point().x.max(piece.end_point().x) > 0.0;
    matches!(piece.curve, Curve::Line { .. }) && long
}

/// The file: the half outlines, with lines that stop short, the ring and the grinder as polylines, and the axis.
fn drawing(waist: f64, gaps: f64) -> Result<dxf::Document> {
    let mut entities = Vec::new();
    for (layer, pieces) in outlines(waist)? {
        for mut piece in pieces {
            if stops_short(&piece) {
                piece.end -= gaps;
            }
            entities.push(Entity::new(layer, Shape::Curve(piece)));
        }
    }
    // The ring between body and cap, and the grinding cone: polylines.
    let ring = [(3.0, 155.0, 0.0), (19.0, 155.0, 0.4), (19.0, 158.0, 0.0), (3.0, 158.0, 0.0)];
    let grinder = [(3.0, 4.0, 0.0), (17.0, 4.0, 0.0), (10.0, 24.0, 0.0), (3.0, 24.0, 0.0)];
    entities.push(Entity::new("RING", polyline(&ring, true)));
    entities.push(Entity::new("GRINDER", polyline(&grinder, true)));
    entities.push(Entity::new("AXIS", Shape::Curve(line(at(0.0, -8.0), at(0.0, DRAWN + 6.0))?)));
    let layers = [("BODY", 3), ("CAP", 4), ("KNOB", 2), ("SHAFT", 8), ("RING", 2), ("GRINDER", 8), ("AXIS", 1)];
    Ok(document(Units::Millimetres, &layers, entities))
}

/// The curves of the drawing upright beside the mill, each kind in its colour, and dots where ends hung loose.
fn show_drawing(stage: &mut Stage, read: &dxf::Document, scale: f64, loose: &[Vec3]) -> Result<()> {
    let all = read.curves(&Choice { scale, ..Choice::default() })?;
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(-90.0 * scale, 0.0, 0.0) };
    let (axis, parts): (Vec<_>, Vec<_>) = all.into_iter().partition(|(layer, _)| layer == "AXIS");
    let parts: Vec<Segment> = parts.into_iter().map(|(_, piece)| piece).collect();
    let [lines, arcs, splines] = kinds(&parts);
    stage.note("Straight lines", lines as f64, "");
    stage.note("Arcs and ellipse pieces", arcs as f64, "");
    stage.note("Splines", splines as f64, "");
    let kind = |wanted: usize| {
        parts.iter().filter(move |one| kinds(std::slice::from_ref(*one))[wanted] == 1).cloned().collect::<Vec<_>>()
    };
    show_curves(stage, "Drawing: lines", Look::Blue, &kind(0), &upright, 0.9)?;
    show_curves(stage, "Drawing: arcs and ellipses", Look::Red, &kind(1), &upright, 0.9)?;
    show_curves(stage, "Drawing: splines", Look::Green, &kind(2), &upright, 0.9)?;
    let axis: Vec<Segment> = axis.into_iter().map(|(_, piece)| piece).collect();
    show_curves(stage, "Drawing: axis, left aside", Look::Yellow, &axis, &upright, 0.5)?;
    if !loose.is_empty() {
        let marks: Vec<Vec3> = loose.iter().map(|p| upright.point(*p)).collect();
        let balls = dots(&mut stage.shapes, &marks, 2.6)?;
        stage.mark("Ends that hung loose", balls)?;
    }
    Ok(())
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (waist, gaps) = (values.number("waist")?, values.number("gaps")?);
    let (scale, open) = (values.number("height")? / DRAWN, values.is_on("open")?);

    stage.step("Draw", format!("Half outlines of all parts; the longer lines stop {gaps} mm short of the next curve."));
    let file = bytes(&drawing(waist, gaps)?)?;
    stage.note("Size of the file", file.len() as f64, "bytes");

    stage.step("Read and close", format!("The reader joins ends up to {CLOSES} mm apart and reads at {scale:.3}."));
    let read = dxf::read(&file)?;
    let (mut loose, mut left) = (Vec::new(), 0);
    for layer in LAYERS {
        let layers = [layer];
        let choice = Choice { layers: Some(&layers), scale, gap: 1e-4, ..Choice::default() };
        loose.extend(read.sketch(&choice)?.loose);
        left += read.sketch(&Choice { gap: CLOSES * scale, ..choice })?.loose.len();
    }
    let short = outlines(waist)?.iter().flat_map(|(_, pieces)| pieces).filter(|piece| stops_short(piece)).count();
    let expected = if gaps > 0.0 { 2.0 * short as f64 } else { 0.0 };
    stage.proof("Ends loose before closing gaps", loose.len() as f64, "", expected);
    stage.proof("Loose ends after closing them", left as f64, "", 0.0);
    show_drawing(stage, &read, scale, &loose)?;

    let sweep = if open { 1.5 * PI } else { TAU };
    let looks = [Look::Wood, Look::Wood, Look::Brass, Look::Steel, Look::Brass, Look::Aluminium];
    let names = ["Body", "Cap", "Knob", "Shaft", "Ring", "Grinder"];
    for ((layer, name), look) in LAYERS.iter().zip(names).zip(looks) {
        stage.step(name, format!("The area in the layer {layer} is turned about the axis."));
        let layers = [*layer];
        let choice = Choice { layers: Some(&layers), scale, gap: CLOSES * scale, ..Choice::default() };
        let found = areas(&read, choice)?;
        let area = found.first().ok_or_else(|| Error::broken("a layer without an area"))?;
        // The shaft stays whole, also when the mill is cut open.
        let end = if *layer == "SHAFT" { TAU } else { sweep };
        let body = turned(stage, &area.borders, end)?;
        // Pappus: the area times the way of its centre.
        let pappus = area.size * area.centre.x * end;
        stage.proof(format!("Volume of the {name}"), measure(&stage.shapes, &body)?.volume, "mm³", pappus);
        stage.show(name, look, body)?;
    }
    Ok(())
}

/// The layers of the parts.
const LAYERS: [&str; 6] = ["BODY", "CAP", "KNOB", "SHAFT", "RING", "GRINDER"];

/// A half outline turned about the upright axis.
fn turned(stage: &mut Stage, borders: &[echoes_kernel::sketch::Border], end: f64) -> Result<Body> {
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place: upright, borders, axis, start: 0.0, end, solid: true };
    revolve(&mut stage.shapes, &step)
}
