// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Words and dimensions, read.

use super::document::{Across, Dimension, Measured, Shape, Text, Up};
use super::read::{Reader, Record};
use super::text::{plain, plain_paragraphs, unescape};
use crate::Error;
use geom::Frame;
use num::Vec3;

/// The name of a style; the usual one when none is named.
fn style(record: &Record, code: i32) -> String {
    let name = unescape(record.text(code).trim());
    if name.is_empty() { "Standard".into() } else { name }
}

/// The height of the letters in millimetres, or `None` after a note.
fn height(reader: &mut Reader, record: &Record) -> Result<Option<f64>, Error> {
    let height = record.needed(40)? * reader.unit;
    if height <= 0.0 {
        reader.leave(record.kind, "it has no size", record.at);
        return Ok(None);
    }
    Ok(Some(height))
}

/// A `TEXT`, or the `ATTRIB` of an insert.
pub fn text(reader: &mut Reader, record: &Record) -> Result<Option<Text>, Error> {
    let Some(height) = height(reader, record)? else { return Ok(None) };
    let plane = reader.plane(record)?;
    let (across, up) = (record.whole(72, 0)?, record.whole(if record.kind == "ATTRIB" { 74 } else { 73 }, 0)?);
    let start = reader.point(record, 10)?;
    // 3 and 5 stretch the words between both points; the file has the height and the stretch that this led to
    let (across, up, at) = match (across, up) {
        (0, 0) | (3 | 5, _) => (Across::Left, Up::Baseline, start),
        (4, _) => (Across::Middle, Up::Middle, reader.maybe(record, 11)?.unwrap_or(start)),
        _ => {
            let across = [Across::Left, Across::Middle, Across::Right].get(across as usize).copied();
            let up = [Up::Baseline, Up::Bottom, Up::Middle, Up::Top].get(up as usize).copied();
            let (across, up) = across.zip(up).ok_or_else(|| {
                Error::new(
                    record.at.place(),
                    format!("{} has a place for its words that DXF does not know", record.kind),
                )
            })?;
            (across, up, reader.maybe(record, 11)?.unwrap_or(start))
        }
    };
    let (sin, cos) = record.real(50, 0.0)?.to_radians().sin_cos();
    let turned = record.whole(71, 0)?;
    let stretch = record.real(41, 1.0)?;
    Ok(Some(Text {
        place: Frame {
            origin: plane.vector(at),
            x: plane.x * cos + plane.y * sin,
            y: plane.y * cos - plane.x * sin,
            z: plane.z,
        },
        words: plain(record.text(1)),
        height,
        stretch: if stretch > 0.0 { stretch } else { 1.0 },
        lean: record.real(51, 0.0)?.to_radians(),
        mirrored: [turned & 2 != 0, turned & 4 != 0],
        across,
        up,
        box_width: None,
        style: style(record, 7),
    }))
}

/// An `MTEXT`.
pub fn paragraphs(reader: &mut Reader, record: &Record) -> Result<Option<Text>, Error> {
    let Some(height) = height(reader, record)? else { return Ok(None) };
    let normal = record.point(210)?.unwrap_or(Vec3::Z);
    let plane = reader.plane(record)?;
    let (sin, cos) = record.real(50, 0.0)?.to_radians().sin_cos();
    let along = record.point(11)?.unwrap_or(plane.x * cos + plane.y * sin);
    let place = Frame::new(reader.point(record, 10)?, normal, along)
        .ok_or_else(|| Error::new(record.at.place(), "the direction of this text has no length in its plane"))?;
    let all: String =
        record.tags.iter().filter(|tag| matches!(tag.code, 1 | 3)).map(|tag| tag.value.as_str()).collect();
    let (words, look) = plain_paragraphs(&all);
    if look {
        reader.leave(record.kind, "fonts, colours and heights within the words are not kept", record.at);
    }
    let corner = record.whole(71, 1)?;
    let Some(corner) = usize::try_from(corner - 1).ok().filter(|&corner| corner < 9) else {
        return Err(Error::new(record.at.place(), format!("a text has no corner {corner}")));
    };
    Ok(Some(Text {
        place,
        words,
        height,
        stretch: 1.0,
        lean: 0.0,
        mirrored: [false; 2],
        across: [Across::Left, Across::Middle, Across::Right][corner % 3],
        up: [Up::Top, Up::Middle, Up::Bottom][corner / 3],
        box_width: Some(record.real(41, 0.0)?.max(0.0) * reader.unit),
        style: style(record, 7),
    }))
}

/// A `DIMENSION`.
pub fn dimension(reader: &mut Reader, record: &Record) -> Result<Option<Shape>, Error> {
    let plane = reader.plane(record)?;
    let flags = record.whole(70, 0)?;
    let point = |code: i32| reader.point(record, code);
    let kind = match flags & 7 {
        0 => Measured::Linear {
            from: point(13)?,
            to: point(14)?,
            line: point(10)?,
            angle: record.real(50, 0.0)?.to_radians(),
        },
        1 => Measured::Aligned { from: point(13)?, to: point(14)?, line: point(10)? },
        // The point on the arc alone has the coordinates of the plane
        2 => Measured::Between {
            first: [point(13)?, point(14)?],
            second: [point(15)?, point(10)?],
            arc: plane.vector(point(16)?),
        },
        3 => Measured::Diameter { ends: [point(15)?, point(10)?] },
        4 => Measured::Radius { centre: point(10)?, on: point(15)? },
        5 => Measured::Angle { corner: point(15)?, from: point(13)?, to: point(14)?, arc: point(10)? },
        6 => Measured::Ordinate { zero: point(10)?, point: point(13)?, end: point(14)?, along_x: flags & 64 != 0 },
        other => return Err(Error::new(record.at.place(), format!("no dimension has the kind {other}"))),
    };
    let picture = unescape(record.text(2).trim());
    let (words, _) = plain_paragraphs(record.text(1));
    Ok(Some(Shape::Dimension(Dimension {
        plane,
        kind,
        words,
        words_at: reader.maybe(record, 11)?.map(|p| plane.vector(p)),
        style: style(record, 3),
        picture: (!picture.is_empty()).then_some(picture),
    })))
}
