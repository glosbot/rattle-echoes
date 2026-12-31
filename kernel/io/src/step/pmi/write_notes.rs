// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Writes what is drawn beside the model: each note as a DRAUGHTING_CALLOUT with exact curves, all in one
//! DRAUGHTING_MODEL, linked to what it belongs to.

use super::super::extra::Spot;
use super::super::write::{Writer, quoted, references};
use super::Note;
use super::write::{aspect, described};
use crate::Error;
use geom::{Curve, Segment};
use num::Vec3;
use std::f64::consts::TAU;

/// Refuses a note that a file cannot hold.
pub(super) fn check(note: &Note, products: usize) -> Result<(), &'static str> {
    if note.product >= products {
        return Err("it is drawn in a product that is not there");
    }
    if note.lines.is_empty() {
        return Err("a note needs a line");
    }
    for line in &note.lines {
        if !(line.start.is_finite() && line.end.is_finite()) || line.start == line.end {
            return Err("a line of it has no length");
        }
        let round = matches!(line.curve, Curve::Circle { .. } | Curve::Ellipse { .. });
        if round && (line.end - line.start).abs() > TAU * (1.0 + 1e-12) {
            return Err("a line of it goes more than once around");
        }
    }
    Ok(())
}

/// Writes the notes. `written` holds what is written for which spots.
pub(super) fn notes(writer: &mut Writer, notes: &[Note], written: &[(Vec<Spot>, u64)]) -> Result<(), Error> {
    if notes.is_empty() {
        return Ok(());
    }
    let colour = writer.add("DRAUGHTING_PRE_DEFINED_COLOUR('white')");
    let font = writer.add("DRAUGHTING_PRE_DEFINED_CURVE_FONT('continuous')");
    let style = writer.add(&format!("CURVE_STYLE('',#{font},POSITIVE_LENGTH_MEASURE(0.1),#{colour})"));
    let style = writer.add(&format!("PRESENTATION_STYLE_ASSIGNMENT((#{style}))"));
    let mut callouts = Vec::new();
    // Each callout with what it belongs to
    let mut links = Vec::new();
    for note in notes {
        let curves = curves(writer, &note.lines);
        let set = writer.add(&format!("GEOMETRIC_CURVE_SET('',{})", references(&curves)));
        let name = quoted(&note.name);
        let drawn = writer.add(&format!("ANNOTATION_CURVE_OCCURRENCE({name},(#{style}),#{set})"));
        let callout = writer.add(&format!("DRAUGHTING_CALLOUT({name},(#{drawn}))"));
        callouts.push(callout);
        let definition = if note.on.is_empty() {
            // It only says where it is drawn
            described(writer, note.product)?
        } else {
            match written.iter().find(|(spots, _)| *spots == note.on) {
                Some(&(_, record)) => record,
                None => aspect(writer, "SHAPE_ASPECT", &note.on)?,
            }
        };
        links.push((definition, callout));
    }
    let (items, context) = (references(&callouts), writer.any_context());
    let model = writer.add(&format!("DRAUGHTING_MODEL('',{items},#{context})"));
    for (definition, callout) in links {
        writer.add(&format!(
            "DRAUGHTING_MODEL_ITEM_ASSOCIATION('PMI representation to presentation link','',#{definition},#{model},\
             #{callout})"
        ));
    }
    Ok(())
}

/// The curves of some lines. Straight ones that follow each other become one POLYLINE.
fn curves(writer: &mut Writer, lines: &[Segment]) -> Vec<u64> {
    let mut curves = Vec::new();
    let mut chain: Vec<Vec3> = Vec::new();
    let close = |writer: &mut Writer, chain: &mut Vec<Vec3>, curves: &mut Vec<u64>| {
        if chain.len() > 1 {
            let points: Vec<u64> = chain.iter().map(|&p| writer.point(p)).collect();
            curves.push(writer.add(&format!("POLYLINE('',{})", references(&points))));
        }
        chain.clear();
    };
    for line in lines {
        if matches!(line.curve, Curve::Line { .. }) {
            let (from, to) = (line.start_point(), line.end_point());
            if chain.last().is_none_or(|last| (*last - from).length() > 1e-9) {
                close(writer, &mut chain, &mut curves);
                chain.push(from);
            }
            chain.push(to);
            continue;
        }
        close(writer, &mut chain, &mut curves);
        curves.push(curve(writer, line));
    }
    close(writer, &mut chain, &mut curves);
    curves
}

/// A piece of a circle, an ellipse or a spline.
fn curve(writer: &mut Writer, line: &Segment) -> u64 {
    let Segment { curve, start, end } = line;
    let (start, end) = (*start, *end);
    let basis = match curve {
        Curve::Circle { frame, radius } => {
            let (frame, radius) = (writer.frame(frame), writer.real(*radius));
            writer.add(&format!("CIRCLE('',#{frame},{radius})"))
        }
        Curve::Ellipse { frame, major, minor } => {
            let (frame, major, minor) = (writer.frame(frame), writer.real(*major), writer.real(*minor));
            writer.add(&format!("ELLIPSE('',#{frame},{major},{minor})"))
        }
        Curve::Spline(spline) => {
            let piece = spline.piece(start.min(end), start.max(end));
            return writer.spline(&if start < end { piece } else { piece.reversed() });
        }
        // Straight pieces are made into polylines before
        Curve::Line { origin, direction } => {
            let (origin, direction) = (writer.point(*origin), writer.direction(*direction));
            let vector = writer.add(&format!("VECTOR('',#{direction},1.)"));
            writer.add(&format!("LINE('',#{origin},#{vector})"))
        }
    };
    let sense = if start < end { ".T." } else { ".F." };
    let (start, end) = (writer.real(start), writer.real(end));
    writer.add(&format!(
        "TRIMMED_CURVE('',#{basis},(PARAMETER_VALUE({start})),(PARAMETER_VALUE({end})),{sense},.PARAMETER.)"
    ))
}
