// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the pairs of a file to a [`Document`]: sections, header, tables and blocks.

use super::document::{
    Block, Colour, Document, Entity, LayerStyle, LeftOut, LineType, Shape, TextStyle, Units, Width, same_name,
};
use super::entities;
use super::tags::{Tag, Tags};
use crate::Error;
use geom::Frame;
use num::{Vec2, Vec3};
use std::collections::BTreeSet;

/// What begins with a group 0: its name and the pairs up to the next one.
#[derive(Clone, Copy)]
pub struct Record<'a> {
    pub kind: &'a str,
    pub tags: &'a [Tag],
    /// Where it begins.
    pub at: &'a Tag,
}

impl<'a> Record<'a> {
    /// The first pair with this group code.
    pub fn tag(&self, code: i32) -> Option<&'a Tag> {
        self.tags.iter().find(|tag| tag.code == code)
    }

    /// A text; empty when there is none.
    pub fn text(&self, code: i32) -> &'a str {
        self.tag(code).map_or("", |tag| &tag.value)
    }

    /// A number, or what holds when there is none.
    pub fn real(&self, code: i32, otherwise: f64) -> Result<f64, Error> {
        self.tag(code).map_or(Ok(otherwise), Tag::real)
    }

    /// A number that has to be there.
    pub fn needed(&self, code: i32) -> Result<f64, Error> {
        self.tag(code).ok_or_else(|| self.lacks(code))?.real()
    }

    /// The error for something that is not there.
    pub fn lacks(&self, code: i32) -> Error {
        Error::new(self.at.place(), format!("{} has no group {code}", self.kind))
    }

    /// A whole number, or what holds when there is none.
    pub fn whole(&self, code: i32, otherwise: i64) -> Result<i64, Error> {
        self.tag(code).map_or(Ok(otherwise), Tag::whole)
    }

    /// A point whose first group is there; a missing height is 0. Without the units.
    pub fn point(&self, code: i32) -> Result<Option<Vec3>, Error> {
        let Some(x) = self.tag(code) else { return Ok(None) };
        Ok(Some(Vec3::new(x.real()?, self.real(code + 10, 0.0)?, self.real(code + 20, 0.0)?)))
    }
}

/// The pairs of a stretch, divided at group 0. What stands before the first one is left out. What a program hangs on an
/// entity for itself, between `{` and `}`, as extended data or as an embedded object, is taken off.
pub fn records(tags: &[Tag]) -> Vec<Record<'_>> {
    let starts: Vec<usize> = (0..tags.len()).filter(|&i| tags[i].code == 0).collect();
    let mut out = Vec::with_capacity(starts.len());
    for (i, &start) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(tags.len());
        let own = &tags[start + 1..end];
        let foreign = own.iter().position(|tag| tag.code >= 1000 || tag.code == 101).unwrap_or(own.len());
        out.push(Record { kind: tags[start].word(), tags: &own[..foreign], at: &tags[start] });
    }
    out
}

/// What the parts of the reader share.
pub struct Reader {
    /// Millimetres in one unit of the file.
    pub unit: f64,
    pub left_out: Vec<LeftOut>,
}

impl Reader {
    /// Notes that something is lost, once for each kind and reason.
    pub fn leave(&mut self, what: &str, why: &str, at: &Tag) {
        match self.left_out.iter_mut().find(|other| other.what == what && other.why == why) {
            Some(known) => known.count += 1,
            None => {
                let first = at.place();
                self.left_out.push(LeftOut { what: what.into(), why: why.into(), count: 1, first });
            }
        }
    }

    /// The point in millimetres that a record has to have.
    pub fn point(&self, record: &Record, code: i32) -> Result<Vec3, Error> {
        record.point(code)?.map(|p| p * self.unit).ok_or_else(|| record.lacks(code))
    }

    /// The point in millimetres, or none.
    pub fn maybe(&self, record: &Record, code: i32) -> Result<Option<Vec3>, Error> {
        Ok(record.point(code)?.map(|p| p * self.unit))
    }

    /// The plane of an entity: its normal is in the groups 210 to 230.
    pub fn plane(&self, record: &Record) -> Result<Frame, Error> {
        plane_of(record.point(210)?.unwrap_or(Vec3::Z)).ok_or_else(|| {
            Error::new(record.at.place(), format!("the normal of the plane of {} has no length", record.kind))
        })
    }
}

/// The axes that DXF gives to the plane with this normal ("arbitrary axis algorithm" in the reference): x is square to
/// the y axis of space when the normal is nearly along z, otherwise to the z axis.
pub fn plane_of(normal: Vec3) -> Option<Frame> {
    if normal == Vec3::Z {
        return Some(Frame::WORLD);
    }
    let z = normal.unit()?;
    let near = z.x.abs() < 1.0 / 64.0 && z.y.abs() < 1.0 / 64.0;
    Frame::new(Vec3::ZERO, z, if near { Vec3::Y.cross(z) } else { Vec3::Z.cross(z) })
}

/// Reads a file in the units that it names itself, or in the given ones.
pub fn read(file: &Tags, units: Option<Units>) -> Result<Document, Error> {
    let tags = &file.all;
    let mut document = Document { units: Units::None, ..Document::default() };
    let sections = sections(tags)?;
    let of = |name: &'static str| sections.iter().filter(move |section| section.0 == name).map(|section| section.1);
    let mut reader = Reader { unit: 1.0, left_out: Vec::new() };
    if let Some(page) = &file.unknown_letters {
        let why = "the letters beyond ASCII cannot be read".to_string();
        let first = "the whole file".to_string();
        reader.left_out.push(LeftOut { what: format!("code page {page}"), why, count: 1, first });
    }
    for header in of("HEADER") {
        if let Some(at) = header.iter().position(|tag| tag.code == 9 && tag.word() == "$INSUNITS")
            && let Some(tag) = header.get(at + 1)
        {
            let number = tag.whole()?;
            document.units = Units::of_number(number)
                .ok_or_else(|| Error::new(tag.place(), format!("no units have the number {number}")))?;
        }
    }
    document.units = units.unwrap_or(document.units);
    reader.unit = document.units.millimetres();
    for tables in of("TABLES") {
        for record in records(tables) {
            table_entry(&mut document, &mut reader, &record)?;
        }
    }
    for blocks in of("BLOCKS") {
        read_blocks(&mut document, &mut reader, &records(blocks))?;
    }
    for entities in of("ENTITIES") {
        let (model, paper) = entities::list(&mut reader, &records(entities))?;
        document.entities.extend(model);
        document.paper.extend(paper);
    }
    document.left_out = reader.left_out;
    without_blocks(&mut document);
    Ok(document)
}

/// Takes out what shows blocks that are not in the file, and notes it.
fn without_blocks(document: &mut Document) {
    let names: BTreeSet<String> = document.blocks.iter().map(|block| block.name.to_lowercase()).collect();
    let mut lost: Vec<String> = Vec::new();
    let mut clean = |entities: &mut Vec<Entity>| {
        entities.retain_mut(|entity| match &mut entity.shape {
            Shape::Insert(insert) if !names.contains(&insert.block.to_lowercase()) => {
                lost.push(insert.block.clone());
                false
            }
            Shape::Dimension(dimension) => {
                // The writer draws a new picture
                dimension.picture.take_if(|name| !names.contains(&name.to_lowercase()));
                true
            }
            _ => true,
        });
    };
    clean(&mut document.entities);
    clean(&mut document.paper);
    document.blocks.iter_mut().for_each(|block| clean(&mut block.entities));
    lost.sort_unstable();
    for name in lost {
        let (what, first) = ("INSERT".to_string(), format!("the block {name:?}"));
        match document.left_out.iter_mut().find(|other| other.what == what && other.first == first) {
            Some(known) => known.count += 1,
            None => {
                let why = "the file does not have its block".into();
                document.left_out.push(LeftOut { what, why, count: 1, first });
            }
        }
    }
}

/// The sections with their names. A file of the oldest kind may have nothing but its entities.
fn sections(tags: &[Tag]) -> Result<Vec<(&str, &[Tag])>, Error> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < tags.len() {
        let start = &tags[at];
        if start.code != 0 || start.word() != "SECTION" {
            return Err(Error::new(start.place(), format!("{:?} stands where a section begins", start.word())));
        }
        let end = tags[at..].iter().position(|tag| tag.code == 0 && tag.word() == "ENDSEC").map(|n| at + n);
        let end = end.ok_or_else(|| Error::new(start.place(), "this section has no end"))?;
        let Some(name) = tags.get(at + 1).filter(|tag| tag.code == 2 && at + 1 < end) else {
            return Err(Error::new(start.place(), "this section has no name"));
        };
        out.push((name.word(), &tags[at + 2..end]));
        at = end + 1;
    }
    if out.is_empty() {
        return Err(Error::new("the start of the file", "this is no DXF file: it has no sections"));
    }
    Ok(out)
}

/// A colour by its number, which is below 0 for a layer that is switched off.
fn colour_of(number: i64) -> Option<Colour> {
    match number.abs() {
        0 => Some(Colour::ByBlock),
        256 => Some(Colour::ByLayer),
        number => u8::try_from(number).ok().map(Colour::Index),
    }
}

/// The colour of a layer or an entity.
pub fn colour(record: &Record, otherwise: Colour) -> Result<Colour, Error> {
    if let Some(tag) = record.tag(420) {
        let rgb = tag.whole()?;
        return Ok(Colour::Rgb([16, 8, 0].map(|shift| (rgb >> shift & 255) as u8)));
    }
    let Some(tag) = record.tag(62) else { return Ok(otherwise) };
    let number = tag.whole()?;
    colour_of(number).ok_or_else(|| Error::new(tag.place(), format!("no colour has the number {number}")))
}

/// The width of lines, which files give in hundredths of a millimetre.
pub fn width(record: &Record, otherwise: Width) -> Result<Width, Error> {
    let Some(tag) = record.tag(370) else { return Ok(otherwise) };
    Ok(match tag.whole()? {
        -1 => Width::ByLayer,
        -2 => Width::ByBlock,
        number if number < 0 => Width::Usual,
        number => Width::Of(number as f64 / 100.0),
    })
}

fn table_entry(document: &mut Document, reader: &mut Reader, record: &Record) -> Result<(), Error> {
    let name = super::text::unescape(record.text(2).trim());
    let flags = record.whole(70, 0)?;
    match record.kind {
        // The entry itself, not the head of its table
        "LAYER" => {
            let number = record.whole(62, 7)?;
            let style = LayerStyle {
                colour: colour(record, Colour::Index(7))?,
                linetype: Some(record.text(6).trim()).filter(|name| !name.is_empty()).unwrap_or("Continuous").into(),
                width: width(record, Width::Usual)?,
                shown: number >= 0 && flags & 1 == 0,
                locked: flags & 4 != 0,
                printed: record.whole(290, 1)? != 0,
                name,
            };
            if document.layer(&style.name).is_none() {
                document.layers.push(style);
            }
        }
        "LTYPE" => {
            let usual = ["ByLayer", "ByBlock", "Continuous"];
            if usual.iter().any(|other| same_name(other, &name)) {
                return Ok(());
            }
            let dashes = record.tags.iter().filter(|tag| tag.code == 49);
            let dashes = dashes.map(|tag| Ok(tag.real()? * reader.unit)).collect::<Result<_, Error>>()?;
            if record.tags.iter().any(|tag| tag.code == 74 && tag.word() != "0") {
                reader.leave("LTYPE", "the words or signs between its dashes are not read", record.at);
            }
            let about = super::text::unescape(record.text(3));
            document.linetypes.push(LineType { name, about, dashes });
        }
        "STYLE" if flags & 1 == 0 => {
            let stretch = record.real(41, 1.0)?;
            document.styles.push(TextStyle {
                name,
                font: super::text::unescape(record.text(3)),
                stretch: if stretch > 0.0 { stretch } else { 1.0 },
                lean: record.real(50, 0.0)?.to_radians(),
            });
        }
        _ => {}
    }
    Ok(())
}

fn read_blocks(document: &mut Document, reader: &mut Reader, records: &[Record]) -> Result<(), Error> {
    let mut at = 0;
    while at < records.len() {
        let head = &records[at];
        if head.kind != "BLOCK" {
            return Err(Error::new(head.at.place(), format!("{} stands where a block begins", head.kind)));
        }
        let length = records[at..].iter().position(|record| record.kind == "ENDBLK");
        let end = at + length.ok_or_else(|| Error::new(head.at.place(), "this block has no end"))?;
        let name = super::text::unescape(head.text(2).trim());
        let (model, paper) = entities::list(reader, &records[at + 1..end])?;
        let entities: Vec<_> = model.into_iter().chain(paper).collect();
        let small = name.to_lowercase();
        let is_paper = small.starts_with("*paper_space") || small.starts_with("$paper_space");
        if head.whole(70, 0)? & 4 != 0 {
            reader.leave("BLOCK", "it stands for another file, which is not here", head.at);
        } else if is_paper || small == "*model_space" || small == "$model_space" {
            // The second and later sheets keep their entities here
            document.paper.extend(entities);
        } else if document.block(&name).is_some() {
            return Err(Error::new(head.at.place(), format!("two blocks have the name {name:?}")));
        } else {
            let base = reader.maybe(head, 10)?.unwrap_or(Vec3::ZERO);
            document.blocks.push(Block { name, base, entities });
        }
        at = end + 1;
    }
    Ok(())
}

/// A point of the plane out of a point of space.
pub fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.y)
}
