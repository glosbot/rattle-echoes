// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the records of a file to its entities: curves, polylines, points, facets and inserts.

use super::document::{Entity, Insert, Polyline, Shape, Width};
use super::read::{Reader, Record, colour, flat, width};
use super::text::unescape;
use super::{Corner, hatch, through, words};
use crate::Error;
use geom::{Curve, Frame, Segment, Spline};
use num::{Vec2, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Knots closer than this part of the whole range are one knot: files round them to six digits or more.
const SAME_KNOT: f64 = 1e-9;

/// The entities of a section or a block, and those that lie on the sheet of paper.
pub fn list(reader: &mut Reader, records: &[Record]) -> Result<(Vec<Entity>, Vec<Entity>), Error> {
    let (mut model, mut paper) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < records.len() {
        let record = &records[at];
        // Some entities go on in the records behind them, up to an end mark
        let follows: &[&str] = match record.kind {
            "POLYLINE" => &["VERTEX"],
            "INSERT" if record.whole(66, 0)? != 0 => &["ATTRIB"],
            _ => &[],
        };
        let count = if follows.is_empty() {
            0
        } else {
            records[at + 1..].iter().take_while(|next| follows.contains(&next.kind)).count()
        };
        let parts = &records[at + 1..at + 1 + count];
        at += 1 + count;
        if !follows.is_empty() {
            match records.get(at) {
                Some(end) if end.kind == "SEQEND" => at += 1,
                _ => return Err(Error::new(record.at.place(), format!("{} has no end mark SEQEND", record.kind))),
            }
        }
        let Some(shape) = shape(reader, record, parts)? else { continue };
        let layer = unescape(record.text(8).trim());
        let linetype = unescape(record.text(6).trim());
        let entity = Entity {
            layer: if layer.is_empty() { "0".into() } else { layer },
            colour: colour(record, super::Colour::ByLayer)?,
            linetype: if linetype.is_empty() { "ByLayer".into() } else { linetype },
            width: width(record, Width::ByLayer)?,
            shown: record.whole(60, 0)? == 0,
            thickness: record.real(39, 0.0)? * reader.unit,
            shape,
        };
        if record.whole(67, 0)? == 0 { model.push(entity) } else { paper.push(entity) }
    }
    Ok((model, paper))
}

/// One entity, or `None` after `Reader::leave` when it cannot be kept.
fn shape(reader: &mut Reader, record: &Record, parts: &[Record]) -> Result<Option<Shape>, Error> {
    let empty = "it has no size";
    let shape = match record.kind {
        "POINT" => Some(Shape::Point(reader.point(record, 10)?)),
        "LINE" => line(reader.point(record, 10)?, reader.point(record, 11)?).map(Shape::Curve),
        "CIRCLE" | "ARC" => {
            let plane = reader.plane(record)?;
            let radius = record.needed(40)? * reader.unit;
            let (start, turn) =
                if record.kind == "CIRCLE" { (0.0, TAU) } else { angles(record.needed(50)?, record.needed(51)?) };
            let origin = plane.vector(reader.point(record, 10)?);
            let curve = Curve::Circle { frame: Frame { origin, ..plane }, radius };
            let piece = Segment { curve, start, end: start + turn };
            (radius > 0.0).then(|| Shape::Curve(level(piece)))
        }
        "ELLIPSE" => {
            let (centre, long) = (reader.point(record, 10)?, reader.point(record, 11)?);
            let normal = record.point(210)?.unwrap_or(Vec3::Z);
            let (start, end) = (record.real(41, 0.0)?, record.real(42, TAU)?);
            ellipse(centre, long, normal, record.needed(40)?, start, end).map(|piece| Shape::Curve(level(piece)))
        }
        // A helix is a spline with more words about it
        "SPLINE" | "HELIX" => return spline(reader, record),
        "LWPOLYLINE" => light(reader, record)?,
        "POLYLINE" => return heavy(reader, record, parts),
        "3DFACE" | "SOLID" | "TRACE" => {
            let mut points =
                [10, 11, 12].map(|code| reader.point(record, code)).into_iter().collect::<Result<Vec<_>, _>>()?;
            points.extend(reader.maybe(record, 13)?);
            if record.kind != "3DFACE" {
                let plane = reader.plane(record)?;
                points.iter_mut().for_each(|p| *p = plane.vector(*p));
                // Their corners go line by line, not around
                if points.len() == 4 {
                    points.swap(2, 3);
                }
            }
            points.dedup();
            while points.len() > 1 && points.first() == points.last() {
                points.pop();
            }
            let faces = vec![(0..points.len() as u32).collect()];
            (points.len() >= 3).then_some(Shape::Facets { points, faces })
        }
        "MESH" => return mesh(reader, record),
        "XLINE" | "RAY" => {
            let origin = reader.point(record, 10)?;
            let direction = record.point(11)?.ok_or_else(|| record.lacks(11))?.unit();
            direction.map(|direction| Shape::Endless { origin, direction, both: record.kind == "XLINE" })
        }
        "INSERT" => Some(Shape::Insert(insert(reader, record, parts)?)),
        // The rows and columns of a table are drawn in a block
        "ACAD_TABLE" if !record.text(2).trim().is_empty() => {
            reader.leave(record.kind, "its cells are not read, only the block with its picture", record.at);
            let place = Frame { origin: reader.point(record, 10)?, ..reader.plane(record)? };
            Some(Shape::Insert(Insert::new(unescape(record.text(2).trim()), place)))
        }
        "HATCH" => return hatch::read(reader, record),
        "TEXT" | "ATTDEF" => {
            if record.kind == "ATTDEF" {
                // It shows nothing itself: every insert has its own words
                reader.leave(record.kind, "only the words of the inserts are kept, not their pattern", record.at);
                return Ok(None);
            }
            words::text(reader, record)?.map(Shape::Text)
        }
        "MTEXT" => words::paragraphs(reader, record)?.map(Shape::Text),
        "DIMENSION" => return words::dimension(reader, record),
        "LEADER" => {
            let mut points = Vec::new();
            for (i, tag) in record.tags.iter().enumerate().filter(|(_, tag)| tag.code == 10) {
                let rest = Record { tags: &record.tags[i..], at: tag, ..*record };
                points.push(reader.point(&rest, 10)?);
            }
            (points.len() >= 2).then_some(Shape::Leader { points, curved: record.whole(72, 0)? == 1 })
        }
        // The window through which the paper shows the model
        "VIEWPORT" => {
            reader.leave(record.kind, "views of the model on the paper are not read", record.at);
            return Ok(None);
        }
        "3DSOLID" | "BODY" | "REGION" | "SURFACE" | "EXTRUDEDSURFACE" | "LOFTEDSURFACE" | "REVOLVEDSURFACE"
        | "SWEPTSURFACE" | "PLANESURFACE" => {
            reader.leave(record.kind, "it holds a body in the closed format ACIS", record.at);
            return Ok(None);
        }
        kind => {
            reader.leave(kind, "this kind of entity is not read", record.at);
            return Ok(None);
        }
    };
    if shape.is_none() {
        reader.leave(record.kind, empty, record.at);
    }
    Ok(shape)
}

/// The straight piece between two points, unless they are one.
pub fn line(from: Vec3, to: Vec3) -> Option<Segment> {
    let way = to - from;
    Some(Segment { curve: Curve::Line { origin: from, direction: way.unit()? }, start: 0.0, end: way.length() })
}

/// From two angles in degrees to the first one in radians and the turn from there, counter-clockwise. The same angle
/// twice is a whole turn.
fn angles(from: f64, to: f64) -> (f64, f64) {
    let turn = (to - from).rem_euclid(360.0);
    // What is left of a whole turn after rounding is one, not nothing
    let whole = turn < 1e-9 || 360.0 - turn < 1e-9;
    (from.to_radians(), if whole { TAU } else { turn.to_radians() })
}

/// A circle or an ellipse whose axis looks straight down gets one that looks up. It is walked the same way.
pub fn level(piece: Segment) -> Segment {
    let up = |frame: Frame| Frame { y: -frame.y, z: -frame.z, ..frame };
    let turned = |curve| Segment { curve, start: -piece.start, end: -piece.end };
    match &piece.curve {
        Curve::Circle { frame, radius } if frame.z == -Vec3::Z => {
            turned(Curve::Circle { frame: up(*frame), radius: *radius })
        }
        Curve::Ellipse { frame, major, minor } if frame.z == -Vec3::Z => {
            turned(Curve::Ellipse { frame: up(*frame), major: *major, minor: *minor })
        }
        _ => piece,
    }
}

/// The piece of an ellipse between two parameters, counter-clockwise around its normal. `long` goes from the centre to
/// the end of the first axis, `ratio` is the second axis as a part of it. `None` when it has no size.
pub fn ellipse(centre: Vec3, long: Vec3, normal: Vec3, ratio: f64, start: f64, end: f64) -> Option<Segment> {
    let frame = Frame::new(centre, normal, long)?;
    let (first, second) = (long.length(), long.length() * ratio.abs());
    let turn = end - start;
    // Whole ones are written as 0 and 2π with some digits
    let turn = if turn.abs() > TAU - 1e-6 || turn.abs() < 1e-9 { TAU } else { turn.rem_euclid(TAU) };
    let (curve, start) = if first == second {
        (Curve::Circle { frame, radius: first }, start)
    } else if first > second {
        (Curve::Ellipse { frame, major: first, minor: second }, start)
    } else {
        // The longer axis first: a quarter turn further, the parameter falls by as much
        let frame = Frame { x: frame.y, y: -frame.x, ..frame };
        (Curve::Ellipse { frame, major: second, minor: first }, start - TAU / 4.0)
    };
    (second > 1e-9 && first > 1e-9).then_some(Segment { curve, start, end: start + turn })
}

/// A spline out of its parts, with knots that lie on one another made the same. `None` when it is no curve.
pub fn nurbs(degree: usize, mut knots: Vec<f64>, points: Vec<Vec3>, mut weights: Vec<f64>) -> Option<Segment> {
    let range = knots.last()? - knots.first()?;
    for i in 1..knots.len() {
        if (knots[i] - knots[i - 1]).abs() <= SAME_KNOT * range {
            knots[i] = knots[i - 1];
        }
    }
    if weights.iter().all(|&weight| weight == 1.0) {
        weights.clear();
    }
    let spline = Spline { degree, knots, points, weights };
    spline.check().ok()?;
    let (start, end) = spline.domain();
    (end > start).then(|| Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

fn spline(reader: &mut Reader, record: &Record) -> Result<Option<Shape>, Error> {
    let (mut knots, mut weights) = (Vec::new(), Vec::new());
    let (mut points, mut on) = (Vec::<Vec3>::new(), Vec::<Vec3>::new());
    // The groups 11 to 33 of a helix belong to its axis, which stands behind its spline
    let own = record.tags.iter().position(|tag| tag.code == 100 && tag.word() == "AcDbHelix");
    for tag in &record.tags[..own.unwrap_or(record.tags.len())] {
        let part = |list: &mut Vec<Vec3>| -> Result<(), Error> {
            let value = tag.real()? * reader.unit;
            match (tag.code / 10, list.last_mut()) {
                (1, _) => list.push(Vec3::new(value, 0.0, 0.0)),
                (2, Some(last)) => last.y = value,
                (3, Some(last)) => last.z = value,
                _ => return Err(Error::new(tag.place(), "a point of a spline has no x")),
            }
            Ok(())
        };
        match tag.code {
            40 => knots.push(tag.real()?),
            41 => weights.push(tag.real()?),
            10 | 20 | 30 => part(&mut points)?,
            11 | 21 | 31 => part(&mut on)?,
            _ => {}
        }
    }
    let degree = record.whole(71, 3)?;
    if !points.is_empty() {
        let degree = usize::try_from(degree).unwrap_or(0);
        let curve = nurbs(degree, knots, points, weights);
        return match curve {
            Some(curve) => Ok(Some(Shape::Curve(curve))),
            None => Err(Error::new(record.at.place(), "the knots, points and weights of this spline do not fit")),
        };
    }
    let closed = record.whole(70, 0)? & 1 != 0;
    on.dedup_by(|a, b| (*a - *b).length() < 1e-9);
    if closed && on.len() > 1 && (on[0] - on[on.len() - 1]).length() < 1e-9 {
        on.pop();
    }
    if on.len() < 2 {
        reader.leave(record.kind, "it has no size", record.at);
        return Ok(None);
    }
    // A direction of length 0 stands for none
    let end = |code| Ok(record.point(code)?.filter(|way| way.length() > 0.0));
    let curve = through::through(&on, closed, [end(12)?, end(13)?])
        .map_err(|error| Error::new(record.at.place(), format!("no spline goes through these points: {error}")))?;
    reader.leave(
        "SPLINE",
        "the file has only points on it, not the curve: a cubic curve was laid through them",
        record.at,
    );
    let (start, end) = curve.domain();
    Ok(Some(Shape::Curve(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })))
}

/// The corners of a polyline without those that repeat the one before. A closed one whose last corner lies on its first
/// one loses it.
pub fn corners(mut corners: Vec<Corner>, closed: bool) -> Vec<Corner> {
    let mut out: Vec<Corner> = Vec::with_capacity(corners.len());
    for corner in corners.drain(..) {
        match out.last_mut() {
            // The way between them has no length, so only the second one's way counts
            Some(last) if last.point == corner.point => *last = corner,
            _ => out.push(corner),
        }
    }
    if closed && out.len() > 1 && out[0].point == out[out.len() - 1].point {
        out.pop();
    }
    out
}

fn light(reader: &mut Reader, record: &Record) -> Result<Option<Shape>, Error> {
    let mut found: Vec<Corner> = Vec::new();
    let mut widths = Vec::new();
    for tag in record.tags {
        match (tag.code, found.last_mut()) {
            (10, _) => {
                found.push(Corner { point: Vec2::new(tag.real()? * reader.unit, 0.0), bulge: 0.0 });
                widths.push([0.0; 2]);
            }
            (20, Some(corner)) => corner.point.y = tag.real()? * reader.unit,
            (42, Some(corner)) => corner.bulge = tag.real()?,
            (40 | 41, Some(_)) => {
                let last = widths.len() - 1;
                widths[last][usize::from(tag.code == 41)] = tag.real()? * reader.unit;
            }
            _ => {}
        }
    }
    let closed = record.whole(70, 0)? & 1 != 0;
    let mut place = reader.plane(record)?;
    place.origin = place.z * (record.real(38, 0.0)? * reader.unit);
    let width = record.tag(43).map(|tag| Ok::<_, Error>(tag.real()? * reader.unit)).transpose()?;
    let width = even_width(reader, record, width, &widths);
    let corners = corners(found, closed);
    Ok((corners.len() >= 2).then_some(Shape::Polyline(Polyline { place, corners, closed, width })))
}

/// The one width of a band. When it changes along the way it is lost, and noted.
fn even_width(reader: &mut Reader, record: &Record, whole: Option<f64>, each: &[[f64; 2]]) -> f64 {
    let first = whole.or(each.first().map(|w| w[0])).unwrap_or(0.0);
    if whole.is_none() && each.iter().flatten().any(|&width| width != first) {
        reader.leave(record.kind, "its width changes along the way; only its middle line is kept", record.at);
        return 0.0;
    }
    first
}

/// A polyline of the old kind, whose corners are records of their own. It is also the way in which meshes were written.
fn heavy(reader: &mut Reader, record: &Record, parts: &[Record]) -> Result<Option<Shape>, Error> {
    let flags = record.whole(70, 0)?;
    let closed = flags & 1 != 0;
    if flags & 64 != 0 {
        return polyface(reader, record, parts);
    }
    // The points that pull a smoothed line are not on it
    let mut on = Vec::new();
    for part in parts {
        if part.whole(70, 0)? & 16 == 0 {
            on.push(part);
        }
    }
    if flags & 16 != 0 {
        return grid(reader, record, &on);
    }
    let points = on.iter().map(|part| reader.point(part, 10)).collect::<Result<Vec<_>, _>>()?;
    if flags & 8 != 0 {
        let mut points = points;
        points.dedup();
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        let good = points.len() >= 2;
        if !good {
            reader.leave(record.kind, "it has no size", record.at);
        }
        return Ok(good.then_some(Shape::Path { points, closed }));
    }
    let mut place = reader.plane(record)?;
    place.origin = place.z * (record.real(30, 0.0)? * reader.unit);
    let usual = [record.real(40, 0.0)?, record.real(41, 0.0)?];
    let (mut found, mut widths) = (Vec::new(), Vec::new());
    for (part, point) in on.iter().zip(points) {
        found.push(Corner { point: flat(point), bulge: part.real(42, 0.0)? });
        widths.push([part.real(40, usual[0])? * reader.unit, part.real(41, usual[1])? * reader.unit]);
    }
    let width = even_width(reader, record, None, &widths);
    let corners = corners(found, closed);
    if corners.len() < 2 {
        reader.leave(record.kind, "it has no size", record.at);
        return Ok(None);
    }
    Ok(Some(Shape::Polyline(Polyline { place, corners, closed, width })))
}

/// A mesh of rows and columns.
fn grid(reader: &mut Reader, record: &Record, on: &[&Record]) -> Result<Option<Shape>, Error> {
    let flags = record.whole(70, 0)?;
    // A smoothed one has other numbers of points
    let codes = if flags & 4 != 0 { [73, 74] } else { [71, 72] };
    let (rows, columns) = (record.whole(codes[0], 0)?, record.whole(codes[1], 0)?);
    let fits = rows >= 2 && columns >= 2 && rows.checked_mul(columns) == i64::try_from(on.len()).ok();
    if !fits {
        let what = format!("a mesh of {rows} x {columns} points has {}", on.len());
        return Err(Error::new(record.at.place(), what));
    }
    let points = on.iter().map(|part| reader.point(part, 10)).collect::<Result<Vec<_>, _>>()?;
    let (rows, columns) = (rows as usize, columns as usize);
    let number = |row: usize, column: usize| ((row % rows) * columns + column % columns) as u32;
    let mut faces = Vec::new();
    for row in 0..rows - usize::from(flags & 1 == 0) {
        for column in 0..columns - usize::from(flags & 32 == 0) {
            faces.push(vec![
                number(row, column),
                number(row, column + 1),
                number(row + 1, column + 1),
                number(row + 1, column),
            ]);
        }
    }
    Ok(Some(Shape::Facets { points, faces }))
}

/// A mesh whose last records name the corners of its pieces.
fn polyface(reader: &mut Reader, record: &Record, parts: &[Record]) -> Result<Option<Shape>, Error> {
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    for part in parts {
        // 128 with 64 is a point, 128 alone a piece
        if part.whole(70, 0)? & 64 != 0 {
            points.push(reader.point(part, 10)?);
            continue;
        }
        let mut face = Vec::new();
        for code in 71..=74 {
            // Below 0 for a side that is not shown
            let number = part.whole(code, 0)?.unsigned_abs();
            if number != 0 {
                face.push(number as u32 - 1);
            }
        }
        // Single points and lines have no area
        if face.len() >= 3 {
            faces.push(face);
        }
    }
    facets(reader, record, points, faces)
}

fn facets(
    reader: &mut Reader,
    record: &Record,
    points: Vec<Vec3>,
    faces: Vec<Vec<u32>>,
) -> Result<Option<Shape>, Error> {
    if faces.iter().flatten().any(|&corner| corner as usize >= points.len()) {
        return Err(Error::new(record.at.place(), "a piece of this mesh names a point that is not there"));
    }
    if faces.is_empty() {
        reader.leave(record.kind, "it has no size", record.at);
        return Ok(None);
    }
    Ok(Some(Shape::Facets { points, faces }))
}

/// A mesh with a list of points and a list of faces. Smoother levels are not worked out.
fn mesh(reader: &mut Reader, record: &Record) -> Result<Option<Shape>, Error> {
    let tags = record.tags;
    let wrong = || Error::new(record.at.place(), "the lists of this mesh are shorter than they say");
    let start = |code: i32| tags.iter().position(|tag| tag.code == code);
    let points = start(92).map_or(&tags[..0], |from| &tags[from + 1..]);
    let (count, points) = (record.whole(92, 0)?, points.iter().take_while(|tag| [10, 20, 30].contains(&tag.code)));
    let numbers = points.map(|tag| Ok(tag.real()? * reader.unit)).collect::<Result<Vec<f64>, Error>>()?;
    let points: Vec<Vec3> = numbers.chunks_exact(3).map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    if count != points.len() as i64 {
        return Err(wrong());
    }
    let list = start(93).map_or(&tags[..0], |from| &tags[from + 1..]);
    let list = list.iter().take_while(|tag| tag.code == 90).map(|tag| tag.whole()).collect::<Result<Vec<_>, _>>()?;
    let (mut faces, mut at) = (Vec::new(), 0);
    while let Some(&length) = list.get(at) {
        let end = usize::try_from(length).ok().and_then(|length| length.checked_add(at + 1)).ok_or_else(wrong)?;
        let face = list.get(at + 1..end).ok_or_else(wrong)?;
        faces.push(face.iter().map(|&corner| u32::try_from(corner).unwrap_or(u32::MAX)).collect());
        at = end;
    }
    if record.whole(91, 0)? > 0 {
        reader.leave(record.kind, "it is shown smoother than its points say, which is not worked out", record.at);
    }
    facets(reader, record, points, faces)
}

fn insert(reader: &mut Reader, record: &Record, parts: &[Record]) -> Result<Insert, Error> {
    let name = unescape(record.text(2).trim());
    if name.is_empty() {
        return Err(record.lacks(2));
    }
    let plane = reader.plane(record)?;
    let (sin, cos) = record.real(50, 0.0)?.to_radians().sin_cos();
    let place = Frame {
        origin: plane.vector(reader.point(record, 10)?),
        x: plane.x * cos + plane.y * sin,
        y: plane.y * cos - plane.x * sin,
        z: plane.z,
    };
    let count = |code: i32| -> Result<u32, Error> {
        let count = record.whole(code, 1)?;
        // Some programs write 0 for one
        u32::try_from(count.max(1)).map_err(|_| Error::new(record.at.place(), format!("{count} copies of a block")))
    };
    let mut notes = Vec::new();
    for part in parts {
        if let Some(text) = words::text(reader, part)? {
            notes.push((unescape(part.text(2).trim()), text));
        }
    }
    Ok(Insert {
        block: name,
        place,
        scale: Vec3::new(record.real(41, 1.0)?, record.real(42, 1.0)?, record.real(43, 1.0)?),
        count: [count(70)?, count(71)?],
        step: [record.real(44, 0.0)? * reader.unit, record.real(45, 0.0)? * reader.unit],
        notes,
    })
}
