// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The holes for the screws and the labels beside them. All but the plain holes are cut from the back, on which nobody
//! looks when the sign is done.

use super::PanelsBase;
use crate::holes::Holes;
use crate::labels::{Etching, labels};
use crate::plane::Point;
use crate::screws::{CLEARANCE, INSERT, INSERT_POCKET, Screws, TOP_HEAD, TOP_HEAD_DEPTH};
use cad::python::text;
use cad::*;

impl PanelsBase<'_> {
    /// Holes through the whole base for the screws of the top design.
    pub fn let_top_screws_through(&self, whole: &BRepBody, places: &[Vec<Point>; 2]) -> Result<()> {
        let places = places.concat();
        if places.is_empty() {
            return Ok(());
        }
        let (name, what) = ("03_pb_border_screw_holes", "panels_base border screw holes");
        let front = self.section.front;
        let holes = Holes { name, what, z: front, diameter: CLEARANCE, depth: -(front - self.section.back) };
        holes.cut(self.component, &places, std::slice::from_ref(whole))
    }

    /// Recesses for the heads of these screws. They are always 14 mm wide: the setting for the width of the heads only
    /// reaches the back panel. `check_screws` made sure that enough wood stays between them and the rebates.
    pub fn sink_heads(&self, bodies: &[BRepBody], places: &[Vec<Point>; 2]) -> Result<()> {
        self.cut_from_back(bodies, places, "f1_counterbore", "F1 bottom counterbores", (TOP_HEAD, TOP_HEAD_DEPTH))
    }

    /// Blind holes for the inserts of the base screws.
    pub fn cut_insert_pockets(&self, bodies: &[BRepBody], places: &[Vec<Point>; 2]) -> Result<()> {
        self.cut_from_back(bodies, places, "base_insert_pockets", "base insert pockets", (INSERT, INSERT_POCKET))
    }

    /// Cuts holes of this diameter and depth, those of each half into its body, or all into the one body.
    fn cut_from_back(
        &self,
        bodies: &[BRepBody],
        places: &[Vec<Point>; 2],
        name: &str,
        what: &str,
        (diameter, depth): (f64, f64),
    ) -> Result<()> {
        let cut = |body: &BRepBody, places: &[Point], tag: &str| {
            if places.is_empty() {
                return Ok(());
            }
            let (name, what) = (format!("03_{tag}_{name}"), format!("{tag} {what}"));
            let holes = Holes { name: &name, what: &what, z: self.section.back, diameter, depth };
            holes.cut(self.component, places, std::slice::from_ref(body))
        };
        match bodies {
            [a, b] => {
                cut(a, &places[0], "pb_A")?;
                cut(b, &places[1], "pb_B")
            }
            _ => cut(&bodies[0], &places.concat(), "pb"),
        }
    }

    /// Writes beside each hole on the back which screw or insert it is for. Gives how many labels each half has.
    pub fn etch_labels(&self, halves: [&BRepBody; 2], screws: &Screws) -> Result<[usize; 2]> {
        let depth = self.parts.pb_hole_label_depth_mm;
        if depth >= TOP_HEAD_DEPTH - 1e-6 {
            let (depth, head) = (text(depth), text(TOP_HEAD_DEPTH));
            return Err(Stop::runtime(format!(
                "panels_base hole-label etch depth {depth} mm >= the F1 counterbore depth {head} mm on the same base \
                 bottom face — a label over an F1 axis would break into the counterbore; shorten the label depth"
            )));
        }
        let mut counts = [0, 0];
        for (half, body) in halves.into_iter().enumerate() {
            let outline = &self.sign.halves[half];
            let mut names = labels("F1", &screws.top[half], outline)?;
            names.extend(labels("T2", &screws.base[half], outline)?);
            counts[half] = names.len();
            if names.is_empty() {
                continue;
            }
            let name = ["03_pb_A_hole_labels", "03_pb_B_hole_labels"][half];
            let etching = Etching { name, z: self.section.back, letters: self.parts.pb_hole_label_char_mm, depth };
            etching.cut(self.component, &names.iter().collect::<Vec<_>>(), body)?;
        }
        Ok(counts)
    }
}
