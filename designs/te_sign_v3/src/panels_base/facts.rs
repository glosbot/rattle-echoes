// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is told about the panels base besides its bodies.

use super::{Frame, Section, Widths};
use crate::artwork::Size;
use crate::seam::{SHEET, Seam};
use crate::stack::{Span, WALL_WIDTH};
use cad::python::{Value, round};
use cad::{BRepBody, Result};

/// What is measured on a base while it is built. Lengths in millimetres.
#[derive(Clone, Debug)]
pub struct Made {
    /// The size of the whole base, before it is cut in two.
    whole: Size,
    /// Its halves, if it is cut in two.
    pub halves: Option<Halves>,
}

/// A base that is cut in two.
#[derive(Clone, Debug)]
pub struct Halves {
    seam_mode: String,
    /// The nodes of the lattice through which the seam goes.
    nodes: usize,
    sizes: [Size; 2],
    /// How many plates hold the halves together.
    pub splices: usize,
}

impl Made {
    /// Measures the whole base.
    #[track_caller]
    pub fn of(whole: &BRepBody) -> Result<Made> {
        let bounds = whole.bounding_box()?;
        let width = (bounds.max_point()?.x()? - bounds.min_point()?.x()?) * 10.0;
        let height = (bounds.max_point()?.y()? - bounds.min_point()?.y()?) * 10.0;
        Ok(Made { whole: Size { width, height }, halves: None })
    }

    /// All of it, under the names of the original. `clearance` is the setting `pb_clearance_mm`, and `span` tells where the
    /// base lies with its splices.
    pub fn facts(&self, base: &Frame, widths: &Widths, clearance: f64, span: Span) -> Vec<(&'static str, Value)> {
        let Section { strip, middle, rebate, border, groove, lip, floor, .. } = base.section;
        let strips = Value::Int(base.strips.lines.len() as i64);
        let split = match &self.halves {
            Some(halves) => halves.facts(),
            None => Value::Map(vec![("split".to_string(), Value::Bool(false))]),
        };
        let mut facts = vec![
            ("split_info", split),
            ("segment_count", strips.clone()),
            ("selected_edge_count", strips),
            // A plan can also hold lines that are not in the drawing. `sign` refuses one that does.
            ("drawn_segment_count", Value::Int(0)),
            ("shared_node_count", Value::Int(base.strips.nodes.len() as i64)),
            ("welded", Value::Bool(true)),
            ("strip_width_mm", short(strip)),
            ("border_width_mm", short(border)),
            ("rebate_width_mm", short(rebate)),
            ("land_width_mm", short(middle)),
            ("poly_thickness_mm", short(widths.panel)),
            ("clearance_mm", Value::Float(clearance)),
            ("fit_clearance_mm", short(widths.play)),
            ("groove_width_mm", short(groove)),
            ("wall_lip_mm", short(lip)),
            ("border_outer_inset_mm", short(base.section.border_from())),
            ("border_inner_inset_mm", short(WALL_WIDTH)),
            ("z_floor_mm", short(floor)),
            ("whole_bbox_mm", size(self.whole)),
            ("fits_5x10_whole", Value::Bool(fits_sheet(self.whole))),
        ];
        facts.extend(span.facts());
        facts
    }
}

impl Halves {
    /// Measures them. The splices come later.
    #[track_caller]
    pub fn of(seam_mode: &str, seam: &Seam, halves: &[BRepBody; 2]) -> Result<Halves> {
        let sizes = [size_of(&halves[0])?, size_of(&halves[1])?];
        Ok(Halves { seam_mode: seam_mode.to_string(), nodes: seam.nodes.len(), sizes, splices: 0 })
    }

    fn facts(&self) -> Value {
        let [a, b] = self.sizes;
        let facts = [
            ("split", Value::Bool(true)),
            ("seam_mode", Value::Text(self.seam_mode.clone())),
            ("seam_num_cut_nodes", Value::Int(self.nodes as i64)),
            ("half_bbox_mm", Value::Map(vec![("A".to_string(), size(a)), ("B".to_string(), size(b))])),
            ("splice_count", Value::Int(self.splices as i64)),
        ];
        Value::Map(facts.into_iter().map(|(name, fact)| (name.to_string(), fact)).collect())
    }
}

/// The width and the height of the box around a body.
#[track_caller]
fn size_of(body: &BRepBody) -> Result<Size> {
    let width = body.bounding_box()?.max_point()?.x()? - body.bounding_box()?.min_point()?.x()?;
    let height = body.bounding_box()?.max_point()?.y()? - body.bounding_box()?.min_point()?.y()?;
    Ok(Size { width: width * 10.0, height: height * 10.0 })
}

fn size(size: Size) -> Value {
    Value::List(vec![short(size.width), short(size.height)])
}

/// A length to a hundredth of a millimetre.
fn short(length: f64) -> Value {
    Value::Float(round(length, 2))
}

/// Whether a board can be cut out of a sheet of plywood, turned or not.
fn fits_sheet(board: Size) -> bool {
    board.width.min(board.height) <= SHEET.width && board.width.max(board.height) <= SHEET.height
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artwork::INCH;

    #[test]
    fn the_whole_sign_is_too_large_for_a_sheet() {
        // The measured sign: 6'-9 3/4" by 8'-8".
        assert!(!fits_sheet(Size { width: 81.75 * INCH, height: 104.0 * INCH }));
        assert!(fits_sheet(Size { width: 104.0 * INCH, height: 50.0 * INCH }));
    }
}
