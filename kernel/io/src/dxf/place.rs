// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Entities where a matrix puts them, and blocks taken apart at the places where they are shown.

use super::document::{Colour, Dimension, Document, Entity, Hatch, HatchLine, Insert, Measured, Polyline, Shape, Text};
use super::document::{Fill, Width, same_name};
use super::entities::{level, line};
use super::{Corner, pieces};
use crate::Error;
use geom::{Curve, Frame, Segment};
use num::{Matrix, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;

/// More entities than this do not come out of the blocks of one file: a few nested rows and columns are enough to ask for
/// more than any memory holds.
const MOST: usize = 2_000_000;
/// Blocks in blocks in blocks: deeper than this is refused, so that the stack is never used up.
const DEEPEST: usize = 64;

/// The way through blocks in blocks.
struct Walk {
    /// The names of the blocks around the present place.
    within: Vec<String>,
    out: Vec<Entity>,
    /// All entities met so far, also inserts of blocks that show nothing.
    steps: usize,
}

impl Document {
    /// What the model shows, with every block taken apart: no [`Insert`] is left, and every entity has its own layer,
    /// colour and line type, also where the block said "as the insert has it". The words of an insert become texts. A
    /// dimension in a block keeps what it measures but not its picture.
    ///
    /// Circles and arcs that a block stretches in one direction become ellipses.
    ///
    /// Refused: a block that shows itself, one that the document does not have, more than two million entities, and what
    /// a scale of 0 would squeeze flat.
    pub fn placed(&self) -> Result<Vec<Entity>, Error> {
        let mut walk = Walk { within: Vec::new(), out: Vec::new(), steps: 0 };
        for entity in &self.entities {
            self.place(entity.clone(), &Matrix::IDENTITY, &mut walk)?;
        }
        Ok(walk.out)
    }

    /// Puts an entity where a matrix says.
    fn place(&self, entity: Entity, matrix: &Matrix, walk: &mut Walk) -> Result<(), Error> {
        walk.steps += 1;
        if walk.steps > MOST {
            return Err(Error::new("the blocks", format!("they show more than {MOST} entities")));
        }
        let nothing = || {
            let block = walk.within.last().map_or("", String::as_str);
            Error::new(format!("an insert of the block {block:?}"), "its scale leaves nothing of what it shows")
        };
        let Shape::Insert(insert) = &entity.shape else {
            if walk.within.is_empty() {
                walk.out.push(entity);
            } else {
                let placed = moved(&entity, matrix).ok_or_else(nothing)?;
                walk.out.extend(placed);
            }
            return Ok(());
        };
        for (_, text) in &insert.notes {
            let shape = Shape::Text(text_moved(text, matrix).ok_or_else(nothing)?);
            walk.out.push(Entity { shape, ..entity.clone() });
        }
        let at = || format!("an insert of the block {:?}", insert.block);
        let block = self.block(&insert.block).ok_or_else(|| Error::new(at(), "there is no such block"))?;
        if walk.within.iter().any(|name| same_name(name, &block.name)) {
            return Err(Error::new(at(), "the block shows itself"));
        }
        if walk.within.len() >= DEEPEST {
            return Err(Error::new(at(), format!("blocks lie in blocks more than {DEEPEST} deep")));
        }
        if block.entities.is_empty() {
            return Ok(());
        }
        walk.within.push(block.name.clone());
        for row in 0..insert.count[1] {
            for column in 0..insert.count[0] {
                let own = insert.matrix(block.base, column, row).then(matrix);
                for inner in &block.entities {
                    self.place(dressed(inner, &entity), &own, walk)?;
                }
            }
        }
        walk.within.pop();
        Ok(())
    }
}

impl Insert {
    /// Where the block goes, for the copy in this column and row.
    fn matrix(&self, base: Vec3, column: u32, row: u32) -> Matrix {
        let Frame { origin, x, y, z } = self.place;
        let axes = Matrix { x: x * self.scale.x, y: y * self.scale.y, z: z * self.scale.z, origin: Vec3::ZERO };
        let shift = x * (self.step[0] * f64::from(column)) + y * (self.step[1] * f64::from(row));
        Matrix { origin: origin + shift - axes.vector(base), ..axes }
    }
}

/// The entity of a block with the look that the insert gives it.
fn dressed(inner: &Entity, insert: &Entity) -> Entity {
    let mut out = inner.clone();
    if out.layer == "0" {
        out.layer.clone_from(&insert.layer);
    }
    if out.colour == Colour::ByBlock {
        out.colour = insert.colour;
    }
    if same_name(&out.linetype, "ByBlock") {
        out.linetype.clone_from(&insert.linetype);
    }
    if out.width == Width::ByBlock {
        out.width = insert.width;
    }
    out.shown &= insert.shown;
    out
}

/// The entity where the matrix puts it. One that has no form of its own there, such as a polyline with stretched arcs,
/// comes back in several pieces. `None` when nothing is left of it.
pub fn moved(entity: &Entity, matrix: &Matrix) -> Option<Vec<Entity>> {
    let with = |shape: Shape| Entity { shape, ..entity.clone() };
    let points = |list: &[Vec3]| list.iter().map(|&p| matrix.point(p)).collect::<Vec<_>>();
    let shape = match &entity.shape {
        Shape::Point(p) => Shape::Point(matrix.point(*p)),
        Shape::Curve(piece) => Shape::Curve(stretched(piece, matrix)?),
        Shape::Polyline(polyline) => {
            let shapes = polyline_moved(polyline, matrix)?;
            let factor = thicker(polyline.place.z, matrix);
            let one = |shape| Entity { thickness: entity.thickness * factor, ..with(shape) };
            return Some(shapes.into_iter().map(one).collect());
        }
        Shape::Path { points: path, closed } => Shape::Path { points: points(path), closed: *closed },
        Shape::Endless { origin, direction, both } => {
            Shape::Endless { origin: matrix.point(*origin), direction: matrix.vector(*direction).unit()?, both: *both }
        }
        Shape::Facets { points: corners, faces } => Shape::Facets { points: points(corners), faces: faces.clone() },
        Shape::Hatch(hatch) => Shape::Hatch(hatch_moved(hatch, matrix)?),
        Shape::Text(text) => Shape::Text(text_moved(text, matrix)?),
        Shape::Dimension(dimension) => Shape::Dimension(dimension_moved(dimension, matrix)?),
        Shape::Leader { points: path, curved } => Shape::Leader { points: points(path), curved: *curved },
        // `Document::place` takes these apart itself
        Shape::Insert(_) => return None,
    };
    Some(vec![Entity { thickness: entity.thickness * thicker(Vec3::Z, matrix), ..with(shape) }])
}

/// By how much a length along `up` grows.
fn thicker(up: Vec3, matrix: &Matrix) -> f64 {
    matrix.vector(up).length()
}

/// A piece of a curve where any matrix puts it, walked the same way. A circle becomes an ellipse where the matrix
/// stretches it. `None` when it is squeezed flat.
pub fn stretched(piece: &Segment, matrix: &Matrix) -> Option<Segment> {
    if let Some(moved) = piece.moved(matrix) {
        return Some(level(moved));
    }
    let (frame, first, second) = match &piece.curve {
        Curve::Line { .. } => return line(matrix.point(piece.start_point()), matrix.point(piece.end_point())),
        Curve::Spline(spline) => {
            return Some(Segment { curve: Curve::Spline(spline.moved(matrix).into()), ..*piece });
        }
        Curve::Circle { frame, radius } => (frame, *radius, *radius),
        Curve::Ellipse { frame, major, minor } => (frame, *major, *minor),
    };
    // The point at t is centre + u cos t + v sin t. Turned by the right angle, u and v are the axes of the ellipse
    let (u, v) = (matrix.vector(frame.x * first), matrix.vector(frame.y * second));
    let mut back = 0.5 * (2.0 * u.dot(v)).atan2(u.dot(u) - v.dot(v));
    let axes = |t: f64| (u * t.cos() + v * t.sin(), v * t.cos() - u * t.sin());
    let (mut long, mut short) = axes(back);
    if short.length() > long.length() {
        back += FRAC_PI_2;
        (long, short) = axes(back);
    }
    if short.length() <= 1e-9 * long.length() {
        return None;
    }
    let frame = Frame::new(matrix.point(frame.origin), long.cross(short), long)?;
    let (major, minor) = (long.length(), short.length());
    let curve = if major - minor <= 1e-12 * major {
        Curve::Circle { frame, radius: major }
    } else {
        Curve::Ellipse { frame, major, minor }
    };
    Some(level(Segment { curve, start: piece.start - back, end: piece.end - back }))
}

/// The matrix from the coordinates in one plane to those in the plane where a matrix puts it, and that plane. The new
/// plane looks up when it is level.
fn within(place: &Frame, matrix: &Matrix) -> Option<(Matrix, Frame)> {
    let (x, y) = (matrix.vector(place.x), matrix.vector(place.y));
    let mut normal = x.cross(y).unit()?;
    if normal == -Vec3::Z {
        normal = Vec3::Z;
    }
    let frame = Frame::new(matrix.point(place.origin), normal, x)?;
    let local = |v: Vec3| Vec3::new(v.dot(frame.x), v.dot(frame.y), 0.0);
    // The third axis only keeps an even matrix even: nothing lies along it
    let z = Vec3::Z * x.length();
    Some((Matrix { x: local(x), y: local(y), z, origin: Vec3::ZERO }, frame))
}

fn polyline_moved(polyline: &Polyline, matrix: &Matrix) -> Option<Vec<Shape>> {
    let (inner, place) = within(&polyline.place, matrix)?;
    let mirror = if inner.determinant() < 0.0 { -1.0 } else { 1.0 };
    let straight = polyline.corners.iter().all(|corner| corner.bulge == 0.0);
    if inner.even_scale().is_none() && !straight {
        let place = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
        let curves = pieces(&polyline.corners, polyline.closed);
        let curves = curves.iter().map(|piece| Some(Shape::Curve(level(stretched(piece, &inner)?.moved(&place)?))));
        return curves.collect();
    }
    let corner = |corner: &Corner| {
        let p = inner.point(Vec3::new(corner.point.x, corner.point.y, 0.0));
        Corner { point: Vec2::new(p.x, p.y), bulge: corner.bulge * mirror }
    };
    let corners = polyline.corners.iter().map(corner).collect();
    let width = polyline.width * inner.x.length();
    Some(vec![Shape::Polyline(Polyline { place, corners, closed: polyline.closed, width })])
}

fn hatch_moved(hatch: &Hatch, matrix: &Matrix) -> Option<Hatch> {
    let (inner, place) = within(&hatch.place, matrix)?;
    let border = |border: &Vec<Segment>| border.iter().map(|piece| stretched(piece, &inner)).collect::<Option<_>>();
    let borders = hatch.borders.iter().map(border).collect::<Option<Vec<_>>>()?;
    let put = |v: Vec2| {
        let v = inner.vector(Vec3::new(v.x, v.y, 0.0));
        Vec2::new(v.x, v.y)
    };
    let fill = match &hatch.fill {
        Fill::Solid => Fill::Solid,
        Fill::Lines { name, lines } => {
            let line = |line: &HatchLine| {
                let way = put(Vec2::new(line.angle.cos(), line.angle.sin()));
                HatchLine {
                    angle: way.y.atan2(way.x),
                    origin: put(line.origin),
                    step: put(line.step),
                    dashes: line.dashes.iter().map(|dash| dash * way.length()).collect(),
                }
            };
            Fill::Lines { name: name.clone(), lines: lines.iter().map(line).collect() }
        }
    };
    Some(Hatch { place, borders, fill })
}

fn text_moved(text: &Text, matrix: &Matrix) -> Option<Text> {
    let (x, y) = (matrix.vector(text.place.x), matrix.vector(text.place.y));
    let place = Frame::new(matrix.point(text.place.origin), x.cross(y), x)?;
    // The way up of a leaning letter tells its new height and how far it leans then
    let up = y + x * text.lean.tan();
    let higher = up.dot(place.y);
    if !(higher > 0.0) {
        return None;
    }
    let lean = up.dot(place.x).atan2(higher);
    Some(Text {
        place,
        words: text.words.clone(),
        height: text.height * higher,
        stretch: text.stretch * x.length() / higher,
        lean: if lean.abs() < 1e-12 { 0.0 } else { lean },
        box_width: text.box_width.map(|width| width * x.length()),
        style: text.style.clone(),
        ..*text
    })
}

fn dimension_moved(dimension: &Dimension, matrix: &Matrix) -> Option<Dimension> {
    let (inner, plane) = within(&dimension.plane, matrix)?;
    let p = |p: Vec3| matrix.point(p);
    let kind = match dimension.kind {
        Measured::Linear { from, to, line, angle } => {
            let way = inner.vector(Vec3::new(angle.cos(), angle.sin(), 0.0));
            Measured::Linear { from: p(from), to: p(to), line: p(line), angle: way.y.atan2(way.x) }
        }
        Measured::Aligned { from, to, line } => Measured::Aligned { from: p(from), to: p(to), line: p(line) },
        Measured::Angle { corner, from, to, arc } => {
            Measured::Angle { corner: p(corner), from: p(from), to: p(to), arc: p(arc) }
        }
        Measured::Between { first, second, arc } => {
            Measured::Between { first: first.map(p), second: second.map(p), arc: p(arc) }
        }
        Measured::Radius { centre, on } => Measured::Radius { centre: p(centre), on: p(on) },
        Measured::Diameter { ends } => Measured::Diameter { ends: ends.map(p) },
        Measured::Ordinate { zero, point, end, along_x } => {
            // Along one of the axes of the plane, which a quarter turn swaps
            let way = inner.vector(if along_x { Vec3::X } else { Vec3::Y });
            Measured::Ordinate { zero: p(zero), point: p(point), end: p(end), along_x: way.x.abs() >= way.y.abs() }
        }
    };
    Some(Dimension {
        plane: Frame { origin: Vec3::ZERO, ..plane },
        kind,
        words: dimension.words.clone(),
        words_at: dimension.words_at.map(p),
        style: dimension.style.clone(),
        picture: None,
    })
}
