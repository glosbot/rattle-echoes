// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! DXF.

mod bicycle_dropout;
mod chain_ring;
mod clock_dial;
mod clock_file;
mod dropout_drawing;
mod guitar_drawing;
mod guitar_templates;
mod head_gasket;
mod ink;
mod pencil_box;
mod sheet;
mod words;

use crate::Example;
use crate::draw::{arc, at, border, line};
use echoes_kernel::{Error, Result, Vec2, Vec3, file, sketch::Border};

pub(super) const ABOUT: &str = "Writes and reads DXF drawings in millimetres or inches: outlines for a laser or \
                                water jet cutter, exact arcs and splines, layers, line types, blocks, filled areas \
                                and dimensions with their arrows and words.";

pub(super) const EXAMPLES: &[Example] = &[
    pencil_box::EXAMPLE,
    head_gasket::EXAMPLE,
    chain_ring::EXAMPLE,
    guitar_templates::EXAMPLE,
    bicycle_dropout::EXAMPLE,
    clock_dial::EXAMPLE,
];

/// A closed outline as the file has it: the corners, each with the bulge of the way to the next one.
type Outline = Vec<(Vec2, f64)>;

/// The file with these borders in one layer, as `io::dxf` writes it.
fn file_of(borders: &[Border]) -> Result<Vec<u8>> {
    let outlines = borders.iter().map(|one| file::dxf::outline(one.iter().map(|(_, piece)| piece)));
    let layer = file::dxf::Layer { name: "CUT".into(), outlines: outlines.collect::<std::result::Result<_, _>>()? };
    Ok(file::dxf::write("rattle", &[layer])?)
}

/// What a cutting program reads out of the bytes: a DXF file is pairs of lines, a code and its value.
fn read(data: &[u8]) -> Result<Vec<Outline>> {
    let text = std::str::from_utf8(data).map_err(|_| Error::argument("the file is not text"))?;
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let (mut outlines, mut vertex) = (Vec::<Outline>::new(), false);
    for pair in lines.as_chunks::<2>().0 {
        let (code, value) = (pair[0], pair[1]);
        if code == "0" {
            vertex = value == "VERTEX";
            if value == "POLYLINE" {
                outlines.push(Outline::new());
            } else if vertex && let Some(outline) = outlines.last_mut() {
                outline.push((Vec2::new(0.0, 0.0), 0.0));
            }
        } else if vertex && let Some(corner) = outlines.last_mut().and_then(|outline| outline.last_mut()) {
            let number = || value.parse::<f64>().map_err(|_| Error::argument("a number that cannot be read"));
            match code {
                "10" => corner.0.x = number()?,
                "20" => corner.0.y = number()?,
                "42" => corner.1 = number()?,
                _ => {}
            }
        }
    }
    Ok(outlines)
}

/// The corners with the one that follows each of them.
fn sides(outline: &Outline) -> impl Iterator<Item = (Vec2, Vec2, f64)> {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|((from, bulge), (to, _))| (*from, *to, *bulge))
}

/// The area that an outline holds: the shoelace sum, and for each arc the slice between it and its chord. Above 0 for
/// an outline that runs counter-clockwise, below 0 for a hole.
fn area(outline: &Outline) -> f64 {
    sides(outline)
        .map(|(a, b, bulge)| {
            let slice = if bulge == 0.0 {
                0.0
            } else {
                let angle = 4.0 * bulge.atan();
                let radius = (b - a).length() * (1.0 + bulge * bulge) / (4.0 * bulge.abs());
                radius * radius / 2.0 * (angle - angle.sin())
            };
            (a.x * b.y - a.y * b.x) / 2.0 + slice
        })
        .sum()
}

/// The border that an outline of the file means, moved by `shift`.
fn border_of(outline: &Outline, shift: Vec3) -> Result<Border> {
    let pieces = sides(outline).map(|(a, b, bulge)| {
        let (from, to) = (at(a.x, a.y) + shift, at(b.x, b.y) + shift);
        if bulge == 0.0 {
            return line(from, to);
        }
        let way = to - from;
        let centre = (from + to) * 0.5 + Vec3::new(-way.y, way.x, 0.0) * ((1.0 - bulge * bulge) / (4.0 * bulge));
        let start = (from.y - centre.y).atan2(from.x - centre.x);
        Ok(arc(centre, (from - centre).length(), start, start + 4.0 * bulge.atan()))
    });
    Ok(border(pieces.collect::<Result<Vec<_>>>()?))
}
