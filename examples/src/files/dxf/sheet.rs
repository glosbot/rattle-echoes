// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a drawing file holds, laid out on a white sheet: the curves of each layer in its colour, and every dimension with
//! its lines, arrows and words. All of it comes from the file as it was read, drawn flat and then put where it belongs.

use super::ink::strokes;
use super::words::words;
use crate::draw::{at, level, line, polygon, raise, rounded_rectangle, together};
use crate::{Look, Stage};
use echoes_kernel::{
    Body, Error, Matrix, Result, Vec2, Vec3,
    curve::{Curve, Segment},
    file::{
        dxf::{Choice, Colour, Document, Entity, Shape},
        font::Face,
    },
    moved,
};

/// The thickness of the sheet, and how far letters and arrows stand out of it.
const PAPER: f64 = 1.5;
pub(super) const INK: f64 = 0.6;

/// A drawing that stands upright and faces the front: its x runs along x, its y upwards, and its front is towards -y.
pub(super) fn standing(origin: Vec3) -> Matrix {
    Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin }
}

/// Shows a body that was made flat, in its place.
pub(super) fn show_at(
    stage: &mut Stage,
    name: impl Into<String>,
    look: Look,
    body: Body,
    place: &Matrix,
) -> Result<()> {
    let body = moved(&mut stage.shapes, &body, place)?;
    stage.show(name, look, body)
}

/// The colour that stands for the number of a DXF colour.
pub(super) fn look_of(colour: Colour) -> Look {
    match colour {
        Colour::Index(1) => Look::Red,
        Colour::Index(2) => Look::Yellow,
        Colour::Index(3) => Look::Green,
        Colour::Index(4 | 5) => Look::Blue,
        Colour::Index(6) => Look::Copper,
        Colour::Index(8 | 9) => Look::Grey,
        _ => Look::Black,
    }
}

/// A sheet with its lower left corner and its size in the coordinates of the drawing, and how wide its lines are drawn.
pub(super) struct Sheet {
    pub low: Vec2,
    pub size: Vec2,
    pub wire: f64,
}

impl Sheet {
    /// The paper itself.
    pub fn paper(&self, stage: &mut Stage, place: &Matrix) -> Result<()> {
        let low = at(self.low.x, self.low.y);
        let outline = rounded_rectangle(low, low + at(self.size.x, self.size.y), 6.0)?;
        let paper = raise(&mut stage.shapes, &level(-PAPER), &[outline], PAPER)?;
        show_at(stage, "Sheet of the drawing", Look::White, paper, place)
    }

    /// The curves of each layer of the file as one part in the colour of the layer. Dashed line types are drawn in
    /// dashes.
    pub fn layers(&self, stage: &mut Stage, document: &Document, place: &Matrix) -> Result<()> {
        let curves = document.curves(&Choice::default())?;
        for layer in &document.layers {
            let mine = curves.iter().filter(|(name, _)| *name == layer.name).map(|(_, piece)| piece.clone());
            let mut pieces: Vec<Segment> = mine.collect();
            if pieces.is_empty() {
                continue;
            }
            let dashes = document.linetypes.iter().find(|kind| kind.name == layer.linetype);
            if let Some(kind) = dashes.filter(|kind| !kind.dashes.is_empty()) {
                pieces = dashed(pieces, &kind.dashes)?;
            }
            let body = strokes(stage, &pieces, self.wire)?;
            show_at(stage, format!("Layer {}", layer.name), look_of(layer.colour), body, place)?;
        }
        Ok(())
    }

    /// Every dimension of the file with the picture that the file holds for it: a part each, all of it in the colour of
    /// marks.
    pub fn dimensions(&self, stage: &mut Stage, document: &Document, place: &Matrix, face: &Face) -> Result<()> {
        let mut number = 0;
        for entity in &document.entities {
            let Shape::Dimension(dimension) = &entity.shape else { continue };
            let picture = dimension.picture.as_deref().and_then(|name| document.block(name));
            let picture = picture.ok_or_else(|| Error::refused("a dimension without its picture"))?;
            number += 1;
            let body = self.picture(stage, &picture.entities, face)?;
            let body = moved(&mut stage.shapes, &body, place)?;
            let words = dimension.shown(1, 1.0)?;
            stage.mark(format!("Dimension {number}: {words}"), body)?;
        }
        Ok(())
    }

    /// Lines, arrows and words of a picture as one flat body.
    fn picture(&self, stage: &mut Stage, entities: &[Entity], face: &Face) -> Result<Body> {
        let mut all = Vec::new();
        for entity in entities {
            match &entity.shape {
                Shape::Curve(piece) => all.push(strokes(stage, std::slice::from_ref(piece), self.wire * 0.7)?),
                Shape::Facets { points, faces } => {
                    for corners in faces {
                        let mut corners: Vec<Vec3> = corners.iter().map(|&i| points[i as usize]).collect();
                        if (corners[1] - corners[0]).cross(corners[2] - corners[0]).z < 0.0 {
                            corners.reverse();
                        }
                        let arrow = polygon(&corners)?;
                        all.push(raise(&mut stage.shapes, &level(-0.05), &[arrow], INK)?);
                    }
                }
                Shape::Text(text) => all.push(words(stage, text, face)?),
                _ => {}
            }
        }
        together(&all)
    }
}

/// Straight pieces in dashes and gaps as a line type says, centred on each piece; curved pieces stay whole.
fn dashed(pieces: Vec<Segment>, dashes: &[f64]) -> Result<Vec<Segment>> {
    let period: f64 = dashes.iter().map(|dash| dash.abs()).sum();
    let mut out = Vec::new();
    for piece in pieces {
        if !matches!(piece.curve, Curve::Line { .. }) || period <= 0.0 {
            out.push(piece);
            continue;
        }
        let (from, to) = (piece.start_point(), piece.end_point());
        let long = (to - from).length();
        let way = (to - from) * (1.0 / long);
        let mut s = -((period - long.rem_euclid(period)) % period) / 2.0;
        while s < long {
            for &dash in dashes {
                let (a, b) = (s.max(0.0), (s + dash.abs()).min(long));
                if dash > 0.0 && b - a > 1.0 {
                    out.push(line(from + way * a, from + way * b)?);
                }
                s += dash.abs();
            }
        }
    }
    Ok(out)
}
