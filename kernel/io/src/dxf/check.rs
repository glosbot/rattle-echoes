// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether a shape can be written at all, and how far a drawing reaches.

use super::document::{Entity, Fill, Hatch, Measured, Shape, Text};
use geom::{Curve, Frame, Segment};
use num::{Vec2, Vec3};

fn frame(frame: &Frame) -> bool {
    let axes = [frame.x, frame.y, frame.z];
    frame.origin.is_finite() && axes.iter().all(|axis| (axis.length() - 1.0).abs() < 1e-6)
}

fn flat(p: Vec2) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

fn curve(piece: &Segment) -> bool {
    let positive = |size: f64| size > 0.0 && size.is_finite();
    let sound = match &piece.curve {
        Curve::Line { origin, direction } => origin.is_finite() && (direction.length() - 1.0).abs() < 1e-6,
        Curve::Circle { frame: place, radius } => frame(place) && positive(*radius),
        Curve::Ellipse { frame: place, major, minor } => frame(place) && positive(*major) && positive(*minor),
        Curve::Spline(spline) => spline.check().is_ok(),
    };
    sound && piece.start.is_finite() && piece.end.is_finite() && piece.start != piece.end
}

fn text(text: &Text) -> bool {
    let sizes = [text.height, text.stretch];
    frame(&text.place)
        && sizes.iter().all(|&size| size > 0.0 && size.is_finite())
        && text.lean.abs() < 1.5
        && text.box_width.is_none_or(|width| width >= 0.0 && width.is_finite())
}

fn hatch(hatch: &Hatch) -> bool {
    let lines = match &hatch.fill {
        Fill::Solid => true,
        Fill::Lines { lines, .. } => lines.iter().all(|line| {
            line.angle.is_finite() && flat(line.origin) && flat(line.step) && line.dashes.iter().all(|d| d.is_finite())
        }),
    };
    let border = |border: &Vec<Segment>| !border.is_empty() && border.iter().all(curve);
    frame(&hatch.place) && !hatch.borders.is_empty() && hatch.borders.iter().all(border) && lines
}

/// Whether all its numbers are finite and all its sizes above 0.
pub fn is_sound(shape: &Shape) -> bool {
    match shape {
        Shape::Point(p) => p.is_finite(),
        Shape::Curve(piece) => curve(piece),
        Shape::Polyline(polyline) => {
            let corner = |corner: &super::Corner| flat(corner.point) && corner.bulge.is_finite();
            frame(&polyline.place)
                && polyline.width.is_finite()
                && polyline.corners.len() >= 2
                && polyline.corners.iter().all(corner)
        }
        Shape::Path { points, .. } | Shape::Leader { points, .. } => {
            points.len() >= 2 && points.iter().all(|p| p.is_finite())
        }
        Shape::Endless { origin, direction, .. } => origin.is_finite() && (direction.length() - 1.0).abs() < 1e-6,
        Shape::Facets { points, faces } => !faces.is_empty() && points.iter().all(|p| p.is_finite()),
        Shape::Hatch(one) => hatch(one),
        Shape::Text(one) => text(one),
        Shape::Dimension(one) => {
            let points = measured(&one.kind);
            let angle = if let Measured::Linear { angle, .. } = one.kind { angle } else { 0.0 };
            frame(&one.plane)
                && points.iter().chain(&one.words_at).all(|p| p.is_finite())
                && angle.is_finite()
                && one.size().is_ok()
        }
        Shape::Insert(insert) => {
            frame(&insert.place)
                && insert.scale.is_finite()
                && insert.count.iter().all(|&count| (1..=32_767).contains(&count))
                && insert.step.iter().all(|step| step.is_finite())
                && insert.notes.iter().all(|(_, note)| text(note))
        }
    }
}

fn measured(kind: &Measured) -> Vec<Vec3> {
    match *kind {
        Measured::Linear { from, to, line, .. } | Measured::Aligned { from, to, line } => vec![from, to, line],
        Measured::Angle { corner, from, to, arc } => vec![corner, from, to, arc],
        Measured::Between { first, second, arc } => vec![first[0], first[1], second[0], second[1], arc],
        Measured::Radius { centre, on } => vec![centre, on],
        Measured::Diameter { ends } => ends.to_vec(),
        Measured::Ordinate { zero, point, end, .. } => vec![zero, point, end],
    }
}

/// A box around the ends and corners of the entities: near enough to know where to look first. Blocks count with the
/// point where they are put.
pub fn extent(entities: &[Entity]) -> Option<(Vec3, Vec3)> {
    let mut bounds: Option<(Vec3, Vec3)> = None;
    let mut add = |p: Vec3| {
        let (low, high) = bounds.unwrap_or((p, p));
        let pick = |f: fn(f64, f64) -> f64, q: Vec3| Vec3::new(f(p.x, q.x), f(p.y, q.y), f(p.z, q.z));
        bounds = Some((pick(f64::min, low), pick(f64::max, high)));
    };
    let mut whole = |piece: &Segment, place: Option<&Frame>| {
        for i in 0..=8 {
            let p = piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / 8.0);
            add(place.map_or(p, |place| place.point(p)));
        }
    };
    for entity in entities {
        match &entity.shape {
            Shape::Curve(piece) => whole(piece, None),
            Shape::Hatch(hatch) => hatch.borders.iter().flatten().for_each(|piece| whole(piece, Some(&hatch.place))),
            Shape::Polyline(line) => {
                let pieces = super::pieces(&line.corners, line.closed);
                pieces.iter().for_each(|piece| whole(piece, Some(&line.place)));
            }
            _ => {}
        }
    }
    for entity in entities {
        match &entity.shape {
            Shape::Point(p) => add(*p),
            Shape::Path { points, .. } | Shape::Leader { points, .. } | Shape::Facets { points, .. } => {
                points.iter().for_each(|&p| add(p));
            }
            Shape::Text(text) => add(text.place.origin),
            Shape::Insert(insert) => add(insert.place.origin),
            Shape::Dimension(dimension) => measured(&dimension.kind).into_iter().for_each(&mut add),
            _ => {}
        }
    }
    bounds
}
