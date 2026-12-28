// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The top design: opaque plywood on the flush plane, which is what one sees of the sign. It is the whole drawing, a strip
//! along every stroke, with a strip along the outline, and hides the panels base and the groove of the wall. In its back
//! are the blind holes for the inserts of the screws.
//!
//! - `face`: the wood in one piece
//! - `facts`: what is told about it besides its bodies

mod face;
mod facts;

use face::{Covered, Face, HALVING, strip_width_in};
use facts::{face_facts, split_facts};

use crate::artwork::INCH;
use crate::body::Built;
use crate::holes::Holes;
use crate::labels::{Etching, Label, labels};
use crate::parameters::Parts;
use crate::screws::{INSERT, INSERT_POCKET, Screws, TOP_WEB};
use crate::sign::Sign;
use crate::stack::{Span, check_top_design};
use cad::python::{Value, round, text};
use cad::*;

/// Builds the top design from the height `back` on.
pub fn build(component: &Component, sign: &Sign, parts: &Parts, back: f64) -> Result<Built> {
    let base = Covered { strip_width_in: parts.pb_strip_width_in, border_width_mm: parts.pb_border_width_mm };
    let width_in = strip_width_in(parts.top_strip_width_in, parts.top_coverage_margin_in, base)?;
    let thickness = check_top_design(parts.top_design_thickness_mm)?;
    let (border, clipped) = (parts.top_border_strip, parts.top_clip_to_outline);
    let face = Face { component, size: sign.size, back, thickness, strip: width_in * INCH, border, clipped };
    let strips = face.strips();
    let mut bodies = vec![face.build(&strips)?];

    let top = TopDesign { component, sign, back, thickness };
    let span = Span { back, front: back + thickness };
    let mut seam = None;
    if parts.top_design_split {
        bodies = HALVING.cut(component, &bodies[0], &sign.seam.line, span)?.to_vec();
        seam = Some((parts.seam_mode.as_str(), &sign.seam));
    }
    let mut pockets = map([("cut", Value::Bool(false))]);
    let mut labels = map([]);
    if parts.top_design_insert_pockets {
        let screws = sign.screws()?;
        bodies = top.cut_insert_pockets(&screws, parts.top_design_split)?;
        pockets = top.pocket_facts(&screws, parts.top_design_split);
        if parts.td_hole_labels && parts.top_design_split {
            bodies = top.etch_labels(&screws, parts.td_hole_label_char_mm, parts.td_hole_label_depth_mm)?;
            labels = of_halves(&screws);
        }
    }
    let mut facts = vec![split_facts(seam), ("insert_info", pockets), ("td_hole_label_counts", labels)];
    facts.extend(face_facts(&face, &strips, width_in, parts.top_coverage_margin_in, base));
    Ok(Built { bodies, span, facts })
}

/// How many top screws each half has.
fn of_halves(screws: &Screws) -> Value {
    let [a, b] = &screws.top;
    map([("A", Value::Int(a.len() as i64)), ("B", Value::Int(b.len() as i64))])
}

fn map<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Map(entries.into_iter().map(|(name, value)| (name.to_string(), value)).collect())
}

/// The top design while it is built. Lengths in millimetres.
struct TopDesign<'a> {
    component: &'a Component,
    sign: &'a Sign,
    /// Its back lies on the flush plane.
    back: f64,
    thickness: f64,
}

impl TopDesign<'_> {
    /// Blind holes in the back for the inserts of the top screws. `check_screws` made sure that enough wood stays in front
    /// of them.
    fn cut_insert_pockets(&self, screws: &Screws, split: bool) -> Result<Vec<BRepBody>> {
        let fetch = |name: &str| self.body(name, "T7 insert pockets");
        let cut = |body: BRepBody, places: &[_], tag: &str| {
            let (name, what) = (format!("04_{tag}_insert_pockets"), format!("{tag} insert pockets"));
            let holes = Holes { name: &name, what: &what, z: self.back, diameter: INSERT, depth: INSERT_POCKET };
            holes.cut(self.component, places, &[body])
        };
        if !split {
            cut(fetch("top_design")?, &screws.top.concat(), "top")?;
            return Ok(vec![fetch("top_design")?]);
        }
        let (a, b) = (fetch("top_design_A")?, fetch("top_design_B")?);
        cut(a, &screws.top[0], "topA")?;
        cut(b, &screws.top[1], "topB")?;
        Ok(vec![fetch("top_design_A")?, fetch("top_design_B")?])
    }

    /// What is told about these holes.
    fn pocket_facts(&self, screws: &Screws, split: bool) -> Value {
        let count = Value::Int(screws.top.concat().len() as i64);
        map([
            ("cut", Value::Bool(true)),
            ("insert_od_mm", Value::Float(INSERT)),
            // An insert is as long as it is wide.
            ("insert_length_mm", Value::Float(INSERT)),
            ("pocket_depth_mm", Value::Float(round(INSERT_POCKET, 3))),
            ("web_mm", Value::Float(round(self.thickness - INSERT_POCKET, 3))),
            ("web_min_mm", Value::Float(TOP_WEB)),
            ("pocket_count", count.clone()),
            ("pocket_count_by_half", if split { of_halves(screws) } else { map([("all", count)]) }),
            ("pocket_back_face_z_mm", Value::Float(round(self.back, 3))),
        ])
    }

    /// Writes beside each of these holes that it is for a top insert.
    fn etch_labels(&self, screws: &Screws, letters: f64, depth: f64) -> Result<Vec<BRepBody>> {
        let web = self.thickness - INSERT_POCKET;
        if depth >= web - 1e-6 {
            return Err(Stop::runtime(format!(
                "top_design hole-label etch depth {} mm >= the web {web:.2} mm in front of the T7 insert pocket — a label \
                 would break the design face; shorten the label depth",
                text(depth)
            )));
        }
        let both = || -> Result<Vec<BRepBody>> {
            ["top_design_A", "top_design_B"].into_iter().map(|name| self.body(name, "T1 hole labels")).collect()
        };
        let names = ["04_top_design_A_hole_labels", "04_top_design_B_hole_labels"];
        for (half, (body, name)) in both()?.iter().zip(names).enumerate() {
            let labels = labels("T1", &screws.top[half], &self.sign.halves[half])?;
            let etching = Etching { name, z: self.back, letters, depth };
            etching.cut(self.component, &labels.iter().collect::<Vec<&Label>>(), body)?;
        }
        both()
    }

    /// Finds a body by its name. What an earlier step gave back can be stale after a split or a cut.
    fn body(&self, name: &str, step: &str) -> Result<BRepBody> {
        for body in self.component.b_rep_bodies()?.items()? {
            if body.name()? == name {
                return Ok(body);
            }
        }
        let mut names = Vec::new();
        for body in self.component.b_rep_bodies()?.items()? {
            names.push(format!("'{}'", body.name()?));
        }
        let names = names.join(", ");
        Err(Stop::runtime(format!(
            "{step}: body '{name}' not found for re-fetch (stale-ref guard) — bodies now [{names}]"
        )))
    }
}
