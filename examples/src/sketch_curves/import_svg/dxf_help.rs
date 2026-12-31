// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs out of DXF drawings share.

use crate::draw::{at, together, wires};
use crate::{Look, Stage};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec2, Vec3,
    curve::{Curve, Segment, Spline},
    file::dxf::{Choice, Colour, Corner, Document, Entity, How, LayerStyle, Polyline, Shape, Units},
    sketch::Area,
    solid::{Extrude, extrude},
};
use std::sync::Arc;

/// The variant that all designs here show.
pub(super) const VARIANT: &str = "DXF lines, arcs, polylines, splines as sketch curves";

/// A spline through points, as a draughtsman draws it; the directions say how it runs at its ends.
pub(super) fn spline(points: &[(f64, f64)], start: Option<(f64, f64)>, end: Option<(f64, f64)>) -> Result<Segment> {
    let points: Vec<Vec3> = points.iter().map(|&(x, y)| at(x, y)).collect();
    let way = |d: Option<(f64, f64)>| d.map(|(x, y)| at(x, y));
    let curve = Spline::through(&points, way(start), way(end)).map_err(Error::refused)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}

/// A circle or a piece of one through three points, from the first over the second to the third.
pub(super) fn arc_through(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Segment {
    let (a, b, c) = (Vec2::new(a.0, a.1), Vec2::new(b.0, b.1), Vec2::new(c.0, c.1));
    let (u, v) = (b - a, c - a);
    let d = 2.0 * u.cross(v);
    let centre = a + Vec2::new(v.y * u.dot(u) - u.y * v.dot(v), u.x * v.dot(v) - v.x * u.dot(u)) * (1.0 / d);
    let angle = |p: Vec2| (p.y - centre.y).atan2(p.x - centre.x);
    let turn = |from: f64, to: f64| (to - from).rem_euclid(std::f64::consts::TAU);
    let (start, whole) = (angle(a), turn(angle(a), angle(c)));
    // Counter-clockwise when the middle point lies on the way there, otherwise clockwise.
    let sweep = if turn(start, angle(b)) < whole { whole } else { whole - std::f64::consts::TAU };
    crate::draw::arc(at(centre.x, centre.y), (a - centre).length(), start, start + sweep)
}

/// A polyline: each corner with the bulge of the way to the next one, 0 for a straight one.
pub(super) fn polyline(corners: &[(f64, f64, f64)], closed: bool) -> Shape {
    let corners = corners.iter().map(|&(x, y, bulge)| Corner { point: Vec2::new(x, y), bulge }).collect();
    Shape::Polyline(Polyline { place: Frame::WORLD, corners, closed, width: 0.0 })
}

/// A document with these layers, each with its colour number, in these units. All lengths are millimetres here.
pub(super) fn document(units: Units, layers: &[(&str, u8)], entities: Vec<Entity>) -> Document {
    let layers = layers.iter().map(|&(name, colour)| {
        let mut layer = LayerStyle::new(name);
        layer.colour = Colour::Index(colour);
        layer
    });
    Document { units, layers: layers.collect(), entities, ..Document::default() }
}

/// The bytes of the document, as a DXF file of release 2000.
pub(super) fn bytes(document: &Document) -> Result<Vec<u8>> {
    Ok(document.write(&How::default())?)
}

/// The areas that the closed outlines of these layers hold, each outline inside another one a hole.
pub(super) fn areas(file: &Document, choice: Choice) -> Result<Vec<Area>> {
    let sketch = file.sketch(&choice)?;
    if !sketch.loose.is_empty() {
        return Err(Error::refused(format!("{} ends of the drawing hang loose", sketch.loose.len())));
    }
    Ok(sketch.filled()?)
}

/// Every area pushed up from the height `z`, as one body.
pub(super) fn raised(stage: &mut Stage, areas: &[Area], z: f64, height: f64) -> Result<echoes_kernel::Body> {
    let mut all = Vec::new();
    for area in areas {
        let step = Extrude {
            place: area.place_in(&crate::draw::level(z)),
            borders: &area.borders,
            start: 0.0,
            end: height,
            taper: [0.0; 2],
            solid: true,
        };
        all.push(extrude(&mut stage.shapes, &step)?);
    }
    together(&all)
}

/// The area of all areas together.
pub(super) fn size(areas: &[Area]) -> f64 {
    areas.iter().map(|area| area.size).sum()
}

/// Shows curves of the drawing as thin wires of one colour, put where the matrix says.
pub(super) fn show_curves(
    stage: &mut Stage,
    name: &str,
    look: Look,
    curves: &[Segment],
    matrix: &Matrix,
    thick: f64,
) -> Result<()> {
    if curves.is_empty() {
        return Ok(());
    }
    let moved = curves.iter().map(|one| one.moved(matrix).ok_or_else(|| Error::broken("a curve cannot move")));
    let moved = moved.collect::<Result<Vec<_>>>()?;
    let body = wires(&mut stage.shapes, &moved, thick)?;
    stage.show(name, look, body)
}

/// A shift as a matrix.
pub(super) fn shifted(origin: Vec3) -> Matrix {
    Matrix { origin, ..Matrix::IDENTITY }
}

/// The curves of one layer as the file gives them.
pub(super) fn layer_curves(file: &Document, layer: &str, scale: f64) -> Result<Vec<Segment>> {
    let layers = [layer];
    let curves = file.curves(&Choice { layers: Some(&layers), scale, ..Choice::default() })?;
    Ok(curves.into_iter().map(|(_, piece)| piece).collect())
}

/// How many of the curves are straight lines, circles or arcs, and splines.
pub(super) fn kinds(curves: &[Segment]) -> [usize; 3] {
    let mut out = [0; 3];
    for piece in curves {
        out[match piece.curve {
            Curve::Line { .. } => 0,
            Curve::Spline(_) => 2,
            _ => 1,
        }] += 1;
    }
    out
}
