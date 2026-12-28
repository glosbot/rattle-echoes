// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The short names that are etched beside the holes, so that each hole gets the right screw or dowel when the sign is
//! glued up.
//!
//! | Name | Hole | Piece |
//! |---|---|---|
//! | `D1` | for a dowel | back panel |
//! | `F1` | a top screw goes through | panels base |
//! | `F2` | a base screw goes through | back panel |
//! | `T1` | for the insert of a top screw | top design |
//! | `T2` | for the insert of a base screw | panels base |

use crate::layer::sketch_at;
use crate::plane::{Point, foot, sides};
use crate::screws::INSERT;
use cad::python::{round, text};
use cad::shared::Extrude;
use cad::*;

/// From the middle of a hole to its name: free of the widest hole, and 4 mm more.
const FROM_HOLE: f64 = INSERT / 2.0 + 4.0;

/// The name of a hole.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// The name.
    pub name: &'static str,
    /// The middle of the hole.
    pub hole: Point,
    /// The middle of the left side of the text.
    pub at: Point,
}

/// The labels of all holes of one kind in one half of the sign. Each stands on the side of its hole that is away from the
/// border of the half, so that it does not run off the piece. Every layer is cut on the same seam; so this holds for all.
pub fn labels(name: &'static str, holes: &[Point], half: &[Point]) -> Result<Vec<Label>> {
    let millimetres = |at: Point| (round(at.0, 3), round(at.1, 3));
    let label = |hole: &Point| {
        let at = away_from_border(*hole, half)?;
        Ok(Label { name, hole: millimetres(*hole), at: millimetres(at) })
    };
    holes.iter().map(label).collect()
}

fn away_from_border(hole: Point, half: &[Point]) -> Result<Point> {
    let feet = sides(half).map(|side| foot(hole, side));
    // Of two sides that are as near, the first one counts.
    let nearest = feet.reduce(|best, next| if next.distance < best.distance { next } else { best });
    match nearest {
        Some(border) if border.distance > 1e-9 => {
            let (x, y) = ((hole.0 - border.at.0) / border.distance, (hole.1 - border.at.1) / border.distance);
            Ok((hole.0 + x * FROM_HOLE, hole.1 + y * FROM_HOLE))
        }
        _ => {
            let hole = format!("({}, {})", text(hole.0), text(hole.1));
            Err(Stop::value(format!(
                "_label_xy: hole {hole} sits on the piece boundary; no inward direction for its label"
            )))
        }
    }
}

/// How labels are etched into a face. Lengths in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct Etching<'a> {
    /// The name of their sketch. That of the cut has `_cut` behind it.
    pub name: &'a str,
    /// The height of the face.
    pub z: f64,
    /// The height of the letters.
    pub letters: f64,
    /// How deep, below 0 for a face that looks to the front.
    pub depth: f64,
}

impl Etching<'_> {
    /// Writes the labels into a body, all with one cut.
    #[track_caller]
    pub fn cut(&self, component: &Component, labels: &[&Label], body: &BRepBody) -> Result<()> {
        let sketch = sketch_at(component, self.name, self.z)?;
        sketch.set_is_compute_deferred(true)?;
        let texts = ObjectCollection::create(&sketch)?;
        for label in labels {
            texts.add(&self.write(&sketch, label)?)?;
        }
        sketch.set_is_compute_deferred(false)?;
        let name = format!("{}_cut", self.name);
        component.extrude_mm(&texts, self.depth, Extrude::cut(&name).within(std::slice::from_ref(body)))?;
        Ok(())
    }

    /// One text, in a box that has room for one letter more. It is not mirrored on a face that is seen from below.
    #[track_caller]
    fn write(&self, sketch: &Sketch, label: &Label) -> Result<SketchText> {
        let letters = self.letters;
        if letters <= 0.0 {
            return Err(Stop::value(format!("draw_text_mm: char height must be > 0, got {} mm", text(letters))));
        }
        let (x, y) = (label.at.0, label.at.1 - letters / 2.0);
        let width = letters * (label.name.len() as f64 + 1.0) * 0.75;
        let texts = sketch.sketch_texts()?;
        let input = texts.create_input2(label.name, mm(letters))?;
        let corner = sketch.model_to_sketch_space(&point(mm(x), mm(y), mm(self.z)))?;
        let opposite = sketch.model_to_sketch_space(&point(mm(x + width), mm(y + letters), mm(self.z)))?;
        let left = HorizontalAlignments::LeftHorizontalAlignment;
        input.set_as_multi_line(&corner, &opposite, left, VerticalAlignments::MiddleVerticalAlignment, 0.0)?;
        texts.add(&input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: [Point; 4] = [(0.0, 0.0), (500.0, 0.0), (500.0, 500.0), (0.0, 500.0)];

    #[test]
    fn a_label_stands_on_the_inner_side_of_its_hole() {
        let found = labels("D1", &[(8.0, 100.0), (250.0, 480.0)], &HALF).unwrap();
        // 12.7 / 2 + 4 = 10.35 mm from the hole.
        assert_eq!((found[0].at, found[1].at), ((18.35, 100.0), (250.0, 469.65)));
        assert_eq!((found[0].name, found[0].hole), ("D1", (8.0, 100.0)));
    }

    #[test]
    fn a_hole_on_the_border_has_no_inner_side() {
        let stop = labels("F2", &[(0.0, 100.0)], &HALF).unwrap_err();
        let expected = "_label_xy: hole (0.0, 100.0) sits on the piece boundary; no inward direction for its label";
        assert_eq!(stop.text, expected);
    }
}
