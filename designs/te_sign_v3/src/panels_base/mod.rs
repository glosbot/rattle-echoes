// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The panels base: a lattice of 3/4" plywood that holds the panels of polycarbonate.
//!
//! Strips run where two panels meet, and a border runs all around in the groove of the wall, behind its lip. In section a
//! strip looks like the lead of a stained window: a high middle, and on both sides of it a rebate in which a panel lies.
//! The panels, the middle of the strips and the wall end in one plane, on which the top design is glued.
//!
//! ```text
//!   panel  |######|  panel        front, the flush plane
//!  ________|######|________
//!  ########################       the floor of the rebate
//!  ########################       back, the floor of the groove
//! ```
//!
//! - `section`: the measures, and what does not go together
//! - `frame`: the border and the strips
//! - `splices`: the plates behind the seam that hold both halves together
//! - `fastening`: the holes for the screws, and their labels
//! - `facts`: what is told about the base besides its bodies

mod facts;
mod fastening;
mod frame;
mod section;
mod splices;

use facts::{Halves, Made};
use frame::Frame;
use section::{Section, Widths};
use splices::Splices;

use crate::artwork::Size;
use crate::board::Silhouette;
use crate::body::Built;
use crate::halving::Halving;
use crate::lattice::{Beyond, Lattice};
use crate::parameters::Parts;
use crate::sign::Sign;
use crate::stack::Span;
use crate::trace::Trace;
use cad::python::Value;
use cad::*;

/// How the base is cut in two.
const HALVING: Halving = Halving {
    layer: "panels_base",
    names: ["panels_base_A", "panels_base_B"],
    tag: "03_pb",
    hint: "seam disconnects the lattice -> scorer bug",
};

/// The strips of a base. Behind a node a strip goes on by half of its width, and at a free end it ends with its line.
fn strips(trace: &Trace, size: Size, section: &Section) -> Lattice {
    let half_width = section.strip / 2.0;
    Lattice::of(trace, size, half_width, Beyond { at_node: half_width, at_free_end: 0.0 })
}

/// Builds the panels base: both halves and the splices behind them.
pub fn build(component: &Component, sign: &Sign, parts: &Parts) -> Result<Built> {
    let widths = Widths {
        strip_in: parts.pb_strip_width_in,
        rebate_in: parts.pb_rebate_width_in,
        border: parts.pb_border_width_mm,
        play: parts.pb_fit_clearance_mm,
        panel: parts.pb_poly_thickness_mm,
    };
    let section = Section::of(&widths, sign.wall.flush())?;
    // It fills the groove of the wall, so there must be one.
    sign.wall.groove_floor()?;
    let silhouette = Silhouette::of(sign.size)?;
    let strips = strips(&sign.strokes_of_base()?, sign.size, &section);
    let frame = Frame { component, silhouette: &silhouette, section, strips };
    let base = PanelsBase { component, sign, parts, section };
    let Section { back, front, .. } = section;

    let whole = frame.build()?;
    let screws = sign.screws()?;
    base.let_top_screws_through(&whole, &screws.top)?;
    let mut made = Made::of(&whole)?;

    let mut bodies = vec![whole];
    let mut splices = Vec::new();
    if parts.panels_base_split {
        let halves = HALVING.cut(component, &bodies[0], &sign.seam.line, Span { back, front })?;
        let mut both = Halves::of(&parts.seam_mode, &sign.seam, &halves)?;
        let plates = Splices { length: parts.pb_splice_span_mm, thickness: parts.pb_splice_thickness_mm };
        splices = plates.build(&frame, &sign.seam)?;
        both.splices = splices.len();
        (made.halves, bodies) = (Some(both), halves.to_vec());
    }
    base.sink_heads(&bodies, &screws.top)?;
    let mut pockets = 0;
    if parts.pb_base_insert_pockets {
        base.cut_insert_pockets(&bodies, &screws.base)?;
        pockets = screws.base.concat().len();
    }
    let mut labels = Vec::new();
    if let (true, [a, b]) = (parts.pb_hole_labels, bodies.as_slice()) {
        let counts = base.etch_labels([a, b], &screws)?;
        labels.extend(["A", "B"].map(String::from).into_iter().zip(counts.map(count)));
    }

    let back = if splices.is_empty() { back } else { back - parts.pb_splice_thickness_mm };
    bodies.extend(splices);
    let span = Span { back, front };
    let mut facts = made.facts(&frame, &widths, parts.pb_clearance_mm, span);
    facts.extend([
        ("wall_layer_count", Value::Int(sign.wall.count())),
        ("screw_hole_count", count(screws.top.concat().len())),
        ("f1_counterbore_count", count(screws.top.concat().len())),
        ("base_insert_pocket_count", count(pockets)),
        ("base_insert_pockets_per_half", count(pockets / 2)),
        ("pb_hole_label_counts", Value::Map(labels)),
    ]);
    Ok(Built { bodies, span, facts })
}

fn count(things: usize) -> Value {
    Value::Int(things as i64)
}

/// The panels base while it is built.
struct PanelsBase<'a> {
    component: &'a Component,
    sign: &'a Sign,
    parts: &'a Parts,
    section: Section,
}
