// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! DXF files, read and written.
//!
//! [`read`] makes a [`Document`] of a file in text or binary form, tried with releases 12 to 2018: layers, line types,
//! text styles, blocks, and the entities of the model and the paper, exact and in millimetres. What it cannot keep stands
//! in [`Document::left_out`]. [`Document::write`] makes a file again. [`Document::placed`] takes blocks apart,
//! [`Document::sketch`] makes sketch curves, and [`Sketch::filled`] the areas in closed outlines.
//!
//! [`write()`] is the short way for cutting machines: closed outlines in the form of AutoCAD R12, which every program reads,
//! in millimetres.
//!
//! The format is written after Autodesk's published *DXF Reference*.

mod check;
mod dimension;
mod document;
mod entities;
mod frame;
mod hatch;
mod letters;
mod lookup;
mod place;
mod read;
mod sketch;
mod tags;
mod text;
mod through;
mod words;
mod writer;

pub use document::{
    Across, Block, Colour, Dimension, Document, Entity, Fill, Hatch, HatchLine, Insert, LayerStyle, LeftOut, LineType,
    Measured, Polyline, Shape, Text, TextStyle, Units, Up, Width,
};
pub use sketch::{Choice, Sketch};
pub use writer::{How, Version};

use crate::Error;
use crate::json::number_text;
use geom::{Curve, DISTANCE, Frame, Segment};
use num::{Vec2, Vec3};
use std::f64::consts::PI;

/// Reads a file in the units that it names itself. A file without units counts in millimetres; `Document::units` is then
/// `Units::None`, and [`read_in`] reads it in others.
///
/// An error names the line of a text file or the byte of a binary one: numbers that are none, a file that is cut off,
/// blocks without an end, splines whose parts do not fit. What is whole but cannot be kept is listed in
/// [`Document::left_out`]: bodies in the closed format ACIS, pictures, entities without a size, inserts of a block that the
/// file does not have.
pub fn read(data: &[u8]) -> Result<Document, Error> {
    read::read(&tags::read(data)?, None)
}

/// Reads a file whose numbers count in these units, whatever it says itself.
pub fn read_in(data: &[u8], units: Units) -> Result<Document, Error> {
    read::read(&tags::read(data)?, Some(units))
}

/// The lines and arcs between the corners, in walking order, in the plane z = 0. Corners that lie on the one before are
/// passed over.
pub fn pieces(corners: &[Corner], closed: bool) -> Vec<Segment> {
    let count = corners.len();
    let ways = if closed { count } else { count.saturating_sub(1) };
    let lift = |p: Vec2| Vec3::new(p.x, p.y, 0.0);
    let one = |i: usize| {
        let (from, to, bulge) = (corners[i].point, corners[(i + 1) % count].point, corners[i].bulge);
        if bulge == 0.0 {
            return entities::line(lift(from), lift(to));
        }
        let way = to - from;
        if way.length() == 0.0 {
            return None;
        }
        // The bulge is the tangent of a quarter of the angle
        let middle = (from + to) * 0.5 + Vec2::new(-way.y, way.x) * ((1.0 - bulge * bulge) / (4.0 * bulge));
        let radius = way.length() * (1.0 + bulge * bulge) / (4.0 * bulge.abs());
        let start = (from.y - middle.y).atan2(from.x - middle.x);
        let frame = Frame { origin: lift(middle), ..Frame::WORLD };
        // As flat as this it is a line: its centre is further away than a circle can have
        if radius > 1e9 {
            return entities::line(lift(from), lift(to));
        }
        Some(Segment { curve: Curve::Circle { frame, radius }, start, end: start + 4.0 * bulge.atan() })
    };
    (0..ways).filter_map(one).collect()
}

/// Outlines that a machine treats alike, under one name.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// Up to 31 letters, digits, `_`, `$` and `-`.
    pub name: String,
    /// Closed: the last corner is joined to the first one. `outline` makes one from exact curves.
    pub outlines: Vec<Vec<Corner>>,
}

/// A corner of an outline, and the way from there to the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    /// In millimetres.
    pub point: Vec2,
    /// The way to the next corner: 0 is straight; an arc has the tangent of a quarter of its angle, above 0 when it
    /// turns counter-clockwise.
    pub bulge: f64,
}

/// The border of an area in the plane of x and y. Lines and arcs stay exact; other curves become straight lines that
/// stay within 0.002 mm.
pub fn outline<'a>(border: impl IntoIterator<Item = &'a Segment>) -> Result<Vec<Corner>, Error> {
    let wrong = |what: &str| Err(Error::new("the outline", what));
    let border: Vec<&Segment> = border.into_iter().collect();
    let mut corners = Vec::new();
    let finite = |p: Vec3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    if !border.iter().all(|piece| finite(piece.start_point()) && finite(piece.end_point())) {
        return wrong("an end of it is not made of numbers");
    }
    for (i, piece) in border.iter().enumerate() {
        if (piece.end_point() - border[(i + 1) % border.len()].start_point()).length() > DISTANCE {
            return wrong("it is not closed");
        }
        let (stops, bulge) = match &piece.curve {
            Curve::Line { .. } => (vec![piece.start, piece.end], 0.0),
            Curve::Circle { frame, .. } => {
                // Some machines do not understand more than half a turn at once
                let turn = piece.end - piece.start;
                let parts = if turn.abs() > PI + 1e-9 { 2 } else { 1 };
                let stops = (0..=parts).map(|k| piece.start + turn * k as f64 / parts as f64).collect();
                let bulge = (turn / parts as f64 / 4.0).tan();
                (stops, if frame.z.z < 0.0 { -bulge } else { bulge })
            }
            Curve::Ellipse { .. } => {
                let stops = piece.facets(DISTANCE, &[]);
                (stops.map_err(|error| Error::new("the outline", error.to_string()))?, 0.0)
            }
            Curve::Spline(spline) => {
                let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
                let inner = spline.facets(DISTANCE).into_iter().filter(|&t| low < t && t < high);
                let mut stops: Vec<f64> = std::iter::once(low).chain(inner).chain([high]).collect();
                if piece.end < piece.start {
                    stops.reverse();
                }
                (stops, 0.0)
            }
        };
        for &t in &stops[..stops.len() - 1] {
            let point = piece.curve.point(t);
            let level = !matches!(&piece.curve, Curve::Circle { frame, .. } if frame.z.z.abs() < 1.0 - 1e-9);
            if point.z.abs() > 1e-6 || !level {
                return wrong("it does not lie in the plane of x and y");
            }
            corners.push(Corner { point: Vec2::new(point.x, point.y), bulge });
        }
    }
    Ok(corners)
}

/// The same outlines give the same bytes. `program` is the name of the program that writes the file.
pub fn write(program: &str, layers: &[Layer]) -> Result<Vec<u8>, Error> {
    if layers.is_empty() {
        return Err(Error::new("DXF", "there is no layer to write"));
    }
    for (i, layer) in layers.iter().enumerate() {
        let fits = |c: char| c.is_ascii_alphanumeric() || "_$-".contains(c);
        if !(1..=31).contains(&layer.name.len()) || !layer.name.chars().all(fits) {
            let what = "a layer needs a name of up to 31 letters, digits, _, $ and -";
            return Err(Error::new(format!("layer {:?}", layer.name), what));
        }
        if layers[..i].iter().any(|other| other.name == layer.name) {
            return Err(Error::new(format!("layer {:?}", layer.name), "two layers have this name"));
        }
        for outline in &layer.outlines {
            let numbers = |c: &Corner| c.point.x.is_finite() && c.point.y.is_finite() && c.bulge.is_finite();
            if outline.len() < 2 || !outline.iter().all(numbers) {
                let what = "an outline needs two corners or more, with real numbers";
                return Err(Error::new(format!("layer {:?}", layer.name), what));
            }
        }
    }
    let curved = layers.iter().flat_map(|layer| layer.outlines.iter().flatten()).any(|corner| corner.bulge != 0.0);
    let curves = if curved { "exact arcs" } else { "straight segments (curves as tessellated)" };
    let mut out = String::new();
    let mut add = |entries: &[(u32, &str)]| {
        for (code, value) in entries {
            out.push_str(&format!("{code:3}\n{value}\n"));
        }
    };
    let program = program.replace(['\r', '\n'], " ");
    add(&[(999, &format!("{program} machining template, millimetre, {curves}"))]);
    add(&[(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1009"), (9, "$INSUNITS"), (70, "4")]);
    add(&[(9, "$MEASUREMENT"), (70, "1"), (0, "ENDSEC")]);
    add(&[(0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LTYPE"), (70, "1"), (0, "LTYPE"), (2, "CONTINUOUS")]);
    add(&[(70, "0"), (3, "Solid line"), (72, "65"), (73, "0"), (40, "0.0"), (0, "ENDTAB")]);
    add(&[(0, "TABLE"), (2, "LAYER"), (70, &layers.len().to_string())]);
    for layer in layers {
        add(&[(0, "LAYER"), (2, &layer.name), (70, "0"), (62, "7"), (6, "CONTINUOUS")]);
    }
    add(&[(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")]);
    for layer in layers {
        for outline in &layer.outlines {
            add(&[(0, "POLYLINE"), (8, &layer.name), (66, "1"), (10, "0.0"), (20, "0.0"), (30, "0.0"), (70, "1")]);
            for corner in outline {
                let (x, y) = (real(corner.point.x), real(corner.point.y));
                add(&[(0, "VERTEX"), (8, &layer.name), (10, &x), (20, &y), (30, "0.0")]);
                if corner.bulge != 0.0 {
                    add(&[(42, &real(corner.bulge))]);
                }
            }
            add(&[(0, "SEQEND"), (8, &layer.name)]);
        }
    }
    add(&[(0, "ENDSEC"), (0, "EOF")]);
    Ok(out.into_bytes())
}

fn real(number: f64) -> String {
    if number == 0.0 { "0.0".into() } else { number_text(number) }
}
