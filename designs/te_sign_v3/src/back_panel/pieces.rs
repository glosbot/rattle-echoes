// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The plywood itself, in one or two pieces.

use crate::artwork::Size;
use crate::body::{Names, prism};
use crate::layer::sketch_at;
use crate::outline::outline;
use crate::plane::Point;
use crate::seam::Seam;
use crate::stack::{BACK_PANEL, BACK_PANEL_THICKNESS};
use cad::python::round;
use cad::*;

/// A piece of the back panel.
#[derive(Clone, Debug)]
pub struct Piece {
    /// `BP_A`, `BP_B`, or `outline` for the whole.
    pub name: &'static str,
    /// Its border in millimetres.
    pub outline: Vec<Point>,
    /// The board.
    pub body: BRepBody,
}

/// The panel in one piece.
pub fn whole(component: &Component, size: Size) -> Result<Piece> {
    piece(component, "outline", outline(size))
}

/// The two halves of the panel. A is the one with the lower left corner of the sign.
pub fn halves(component: &Component, seam: &Seam) -> Result<Vec<Piece>> {
    // The original writes the corners down with two places before it draws them.
    let two_places = |(x, y): &Point| (round(*x, 2), round(*y, 2));
    let halves = ["BP_A", "BP_B"].into_iter().zip(&seam.halves);
    halves.map(|(name, half)| piece(component, name, half.outline.iter().map(two_places).collect())).collect()
}

fn piece(component: &Component, name: &'static str, outline: Vec<Point>) -> Result<Piece> {
    let sketch = sketch_at(component, &format!("00_{name}"), BACK_PANEL.back)?;
    let (feature, what) = (format!("00_{name}_extrude"), format!("back panel {name}"));
    let names = Names { feature: &feature, body: name, what: &what };
    let body = prism(component, &sketch, &outline, BACK_PANEL.back, BACK_PANEL_THICKNESS, names)?;
    Ok(Piece { name, outline, body })
}
