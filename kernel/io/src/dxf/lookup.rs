// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Numbers looked up in a drawing by name, so that a program follows the drawing: a dimension by its words, a place by two
//! crossing lines.

use super::document::{Document, Measured, Shape, same_name};
use super::sketch::Choice;
use crate::Error;
use geom::{Curve, Segment};
use num::Vec2;

/// Lines whose directions differ by less than this sine have no crossing that a few digits in a file could tell.
const PARALLEL: f64 = 1e-9;

impl Document {
    /// What the dimension with these words measures: millimetres times [`Choice::scale`], or radians for an angle. Somebody
    /// who draws writes a name such as `width` in place of the size, and a program asks for it, as with OpenSCAD's
    /// `dxf_dim`. The layers and [`Choice::hidden`] count as for curves; the origin does not change a size.
    ///
    /// Refused: no dimension with these words, or several that measure different sizes.
    pub fn measured(&self, words: &str, choice: &Choice) -> Result<f64, Error> {
        self.allowed(choice)?;
        let at = || format!("the dimension {words:?}");
        let mut found: Option<f64> = None;
        for entity in self.placed()?.iter().filter(|entity| self.takes(choice, entity)) {
            let Shape::Dimension(dimension) = &entity.shape else { continue };
            if dimension.words != words {
                continue;
            }
            let size = dimension.size()?;
            let size = match dimension.kind {
                Measured::Angle { .. } | Measured::Between { .. } => size,
                _ => size * choice.scale,
            };
            if found.is_some_and(|other| (other - size).abs() > 1e-9 * other.abs().max(1.0)) {
                return Err(Error::new(at(), "there are several of different sizes"));
            }
            found = Some(size);
        }
        found.ok_or_else(|| Error::new(at(), "the drawing has none with these words"))
    }

    /// Where the two lines cross that the choice leaves, seen from above, also when one has to be made longer for it: a
    /// place that was marked with a cross in a layer of its own, as with OpenSCAD's `dxf_cross`.
    ///
    /// Refused: more or fewer than two straight lines, and two that are parallel.
    pub fn cross(&self, choice: &Choice) -> Result<Vec2, Error> {
        let wrong = |what: String| Error::new("the cross", what);
        let curves = self.curves(choice)?;
        let lines: Vec<&Segment> =
            curves.iter().map(|(_, piece)| piece).filter(|piece| matches!(piece.curve, Curve::Line { .. })).collect();
        let [first, second] = lines[..] else {
            return Err(wrong(format!("it needs two lines, and there are {}", lines.len())));
        };
        let flat = |piece: &Segment| {
            let (from, to) = (piece.start_point(), piece.end_point());
            (Vec2::new(from.x, from.y), Vec2::new(to.x - from.x, to.y - from.y))
        };
        let ((a, u), (c, v)) = (flat(first), flat(second));
        let sine = u.cross(v);
        if sine.abs() <= PARALLEL * u.length() * v.length() {
            return Err(wrong("its two lines are parallel".into()));
        }
        Ok(a + u * ((c - a).cross(v) / sine))
    }

    /// Whether the choice takes an entity whose blocks are taken apart.
    pub(super) fn takes(&self, choice: &Choice, entity: &super::Entity) -> bool {
        let listed = choice.layers.is_none_or(|layers| layers.iter().any(|name| same_name(name, &entity.layer)));
        let shown = entity.shown && self.layer(&entity.layer).is_none_or(|layer| layer.shown);
        listed && (shown || choice.hidden)
    }

    /// Whether a choice can be followed at all.
    pub(super) fn allowed(&self, choice: &Choice) -> Result<(), Error> {
        let finite = choice.origin.x.is_finite() && choice.origin.y.is_finite();
        if choice.scale > 0.0 && choice.scale.is_finite() && finite {
            return Ok(());
        }
        Err(Error::new("the choice", "the scale has to be above 0, and the origin finite"))
    }
}
