// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is told about the top design besides its bodies.

use super::face::{Covered, Face};
use crate::lattice::Lattice;
use crate::seam::Seam;
use crate::stack::Span;
use crate::trace::Trace;
use cad::python::{Value, round};

/// The split: the way of the seam and through how many nodes it goes.
pub fn split_facts(seam: Option<(&str, &Seam)>) -> (&'static str, Value) {
    let mut split = vec![("split".to_string(), Value::Bool(seam.is_some()))];
    if let Some((mode, seam)) = seam {
        split.push(("seam_mode".to_string(), Value::Text(mode.to_string())));
        split.push(("seam_num_cut_nodes".to_string(), Value::Int(seam.nodes.len() as i64)));
    }
    ("split_info", Value::Map(split))
}

/// The rest. `width_in` is the width of the strips and `margin` the least that they stand out
/// over the base behind them, in inches.
pub fn face_facts(
    face: &Face,
    strips: &Lattice,
    width_in: f64,
    margin: f64,
    base: Covered,
) -> Vec<(&'static str, Value)> {
    let count = |count: usize| Value::Int(count as i64);
    let mut facts = vec![
        ("strip_count", count(strips.lines.len())),
        ("welded_segment_count", count(strips.lines.len())),
        ("welded_node_count", count(Trace::whole().nodes.len())),
        ("round_join_count", count(strips.nodes.len())),
        ("border_strip", Value::Bool(face.border)),
        ("strip_width_in", Value::Float(width_in)),
        ("strip_width_mm", Value::Float(round(face.strip, 2))),
        ("pb_strip_width_in", Value::Float(base.strip_width_in)),
        ("pb_border_width_mm", Value::Float(base.border_width_mm)),
        ("pb_footprint_mm", Value::Float(round(base.footprint(), 2))),
        // Otherwise `strip_width_in` would have stopped the build.
        ("covers_panels_base", Value::Bool(true)),
        ("coverage_margin_in", Value::Float(margin)),
        ("thickness_mm", Value::Float(round(face.thickness, 2))),
        // Strokes without a length. The net of the drawing has none.
        ("skipped", count(0)),
        ("clipped", Value::Bool(face.clipped)),
    ];
    facts.extend(Span { back: face.back, front: face.back + face.thickness }.facts());
    facts
}
