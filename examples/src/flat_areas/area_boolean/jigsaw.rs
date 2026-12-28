// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A jigsaw puzzle: every knob is joined to one piece and cut out of its neighbour.

use super::{spline_loop, upright};
use crate::draw::{at, border, circle, raise, rectangle, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    area::{Area, common, cut, join},
    curve::{Curve, Segment, Spline},
    sketch::Border,
};
use std::f64::consts::PI;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "jigsaw",
    name: "Jigsaw puzzle with a landscape",
    about: "A puzzle of a lake between hills under the sun. A piece is its rectangle with the knobs it owns joined to \
            it and the knobs of its neighbours cut out. Its colours are what it has in common with the sun, the hills \
            and the lake, so the picture fits across all pieces.",
    look_at: "One piece is pulled out to the front. Because one outline serves both sides of a joint, the pieces leave \
              no gap and never overlap: their areas add up to the picture. Change the number of pieces or the knobs.",
    variants: &["outlines of lines, arcs, ellipses, splines"],
    settings: &[
        Setting::count("columns", "Pieces across", 4, 3, 5),
        Setting::count("rows", "Pieces high", 3, 2, 4),
        Setting::length("knob", "Size of the knobs", 28.0, 20.0, 32.0),
        Setting::length("apart", "Distance between the pieces", 5.0, 0.5, 14.0),
    ],
    build,
};

const WIDE: f64 = 240.0;
const HIGH: f64 = 180.0;
const ROUND: f64 = 14.0;

/// A knob on an edge: a mushroom that reaches a little back over its own edge. `way` points out of the piece that
/// gets it; the points run counter-clockwise.
fn knob(middle: Vec3, way: Vec3, size: f64) -> Result<Border> {
    const SHAPE: [(f64, f64); 10] = [
        (0.0, -0.12),
        (0.15, -0.09),
        (0.11, 0.09),
        (0.25, 0.22),
        (0.18, 0.39),
        (0.0, 0.44),
        (-0.18, 0.39),
        (-0.25, 0.22),
        (-0.11, 0.09),
        (-0.15, -0.09),
    ];
    let across = at(way.y, -way.x);
    let points: Vec<Vec3> = SHAPE.map(|(x, y)| middle + (across * x + way * y) * size).to_vec();
    spline_loop(&points)
}

/// A smooth curve from the first point to the last.
fn open_spline(points: &[Vec3]) -> Result<Segment> {
    let curve = Spline::through(points, None, None).map_err(Error::argument)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (columns, rows) = (values.count("columns")?, values.count("rows")?);
    let (size, apart) = (values.number("knob")?, values.number("apart")?);

    stage.step(
        "Picture",
        "A rounded rectangle for the sky, a circle for the sun and splines for the hills and the lake.",
    );
    let frame = rounded_rectangle(at(0.0, 0.0), at(WIDE, HIGH), ROUND)?;
    let sun = circle(at(176.0, 134.0), 24.0);
    let far = spline_loop(&[
        at(-30.0, -30.0),
        at(120.0, -30.0),
        at(270.0, -30.0),
        at(262.0, 74.0),
        at(212.0, 112.0),
        at(152.0, 72.0),
        at(96.0, 122.0),
        at(46.0, 82.0),
        at(-22.0, 98.0),
    ])?;
    let near = spline_loop(&[
        at(-30.0, -40.0),
        at(130.0, -40.0),
        at(270.0, -40.0),
        at(266.0, 38.0),
        at(196.0, 66.0),
        at(116.0, 44.0),
        at(58.0, 62.0),
        at(-26.0, 46.0),
    ])?;
    // Two open curves that meet in the tips of the lake.
    let upper = [at(66.0, 28.0), at(108.0, 45.0), at(142.0, 40.0), at(186.0, 40.0), at(206.0, 22.0)];
    let lower = [at(206.0, 22.0), at(150.0, 9.0), at(94.0, 12.0), at(66.0, 28.0)];
    let lake = border([open_spline(&upper)?.reversed(), open_spline(&lower)?.reversed()].into_iter().rev());
    // From back to front: each takes what the ones after it cover.
    let layers = [
        ("sky", Look::Blue, frame.clone()),
        ("sun", Look::Yellow, sun),
        ("far hills", Look::Wood, far),
        ("near hills", Look::Green, near),
        ("lake", Look::Aluminium, lake),
    ];

    stage.step(
        "Pieces",
        "Each rectangle joined with its own knobs, its neighbours' knobs cut off, then only what lies in the picture.",
    );
    let (wide, high) = (WIDE / f64::from(columns), HIGH / f64::from(rows));
    // Which side of an edge gets the knob changes from edge to edge.
    let forward = |i: u32, j: u32| (i + j).is_multiple_of(2);
    let mut pieces = Vec::new();
    for j in 0..rows {
        for i in 0..columns {
            let low = at(f64::from(i) * wide, f64::from(j) * high);
            let mut own = vec![rectangle(low, low + at(wide, high))?];
            let mut theirs = Vec::new();
            // The joints around the cell: middle, way out of this cell, and whether this cell owns the knob.
            let mut joints = Vec::new();
            if i + 1 < columns {
                joints.push((at(wide, high / 2.0), at(1.0, 0.0), forward(i, j)));
            }
            if i > 0 {
                joints.push((at(0.0, high / 2.0), at(-1.0, 0.0), !forward(i - 1, j)));
            }
            if j + 1 < rows {
                joints.push((at(wide / 2.0, high), at(0.0, 1.0), !forward(i, j)));
            }
            if j > 0 {
                joints.push((at(wide / 2.0, 0.0), at(0.0, -1.0), forward(i, j - 1)));
            }
            for (middle, way, owns) in joints {
                if owns {
                    own.push(knob(low + middle, way, size)?);
                } else {
                    theirs.push(knob(low + middle, -way, size)?);
                }
            }
            let shape = cut(&join(&own)?.into_iter().flat_map(|area| area.borders).collect::<Vec<_>>(), &theirs)?;
            let loops: Vec<Border> = shape.into_iter().flat_map(|area| area.borders).collect();
            pieces.push((i, j, common(&loops, std::slice::from_ref(&frame))?));
        }
    }
    let total: f64 = pieces.iter().flat_map(|(_, _, areas)| areas).map(|area: &Area| area.size).sum();
    let picture = WIDE * HIGH - (4.0 - PI) * ROUND * ROUND;
    stage.proof("All pieces together", total, "mm²", picture);
    stage.note("Number of pieces", pieces.len() as f64, "");

    stage.step(
        "Colours",
        "A piece's part of a layer is what both have in common, less what the layers in front of it cover.",
    );
    let mut painted = 0.0;
    for (number, (i, j, piece)) in pieces.iter().enumerate() {
        let loops: Vec<Border> = piece.iter().flat_map(|area| area.borders.clone()).collect();
        // The piece in the upper right corner comes out to the front.
        let pulled = if *i + 1 == columns && *j + 1 == rows { 1.0 } else { 0.0 };
        let x = f64::from(*i) * apart + pulled * 26.0;
        let z = f64::from(*j) * apart + pulled * 20.0;
        let place = upright(x, -36.0 * pulled, z);
        for (layer, (name, look, shape)) in layers.iter().enumerate() {
            let mut part = common(&loops, std::slice::from_ref(shape))?;
            let over: Vec<Border> = layers[layer + 1..].iter().map(|(_, _, shape)| shape.clone()).collect();
            if !over.is_empty() {
                let inside: Vec<Border> = part.into_iter().flat_map(|area| area.borders).collect();
                part = cut(&inside, &over)?;
            }
            for (piece_of, area) in part.iter().filter(|area| area.size > 0.5).enumerate() {
                painted += area.size;
                let body = raise(&mut stage.shapes, &place, &area.borders, 7.0)?;
                stage.show(format!("Piece {} {name} {}", number + 1, piece_of + 1), *look, body)?;
            }
        }
    }
    stage.note("All coloured parts together", painted, "mm²");
    Ok(())
}
