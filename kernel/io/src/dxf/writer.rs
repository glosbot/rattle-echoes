// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A [`Document`] as a file: what is checked, and the entities.

use super::Corner;
use super::document::{Across, Block, Colour, Dimension, Document, Entity, Fill, Hatch, Insert, Measured, Polyline};
use super::document::{Shape, Text, Units, Up, Width, same_name};
use super::entities::level;
use super::frame;
use super::read::{flat, plane_of};
use super::tags::Sink;
use super::text::{escape, escape_name, escape_paragraphs};
use crate::Error;
use geom::{Curve, Frame, Segment};
use num::{Matrix, Vec2, Vec3};
use std::f64::consts::TAU;

/// The form of a file, by the release of AutoCAD that brought it. Later programs read all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Version {
    /// Release 12 (`AC1009`), which cutting machines and the oldest programs read. It has lines, arcs, polylines, flat
    /// pieces, single lines of words, blocks and dimensions; the width of lines and whether a layer is printed cannot be
    /// said. Ellipses and splines need [`How::lines`]. Hatches, paragraphs, leaders and endless lines are refused, and so
    /// are colours of red, green and blue.
    R12,
    /// Release 2000 (`AC1015`): everything but colours of red, green and blue, which are refused.
    #[default]
    R2000,
    /// Release 2004 (`AC1018`): everything.
    R2004,
}

/// How a file is written.
#[derive(Clone, Debug, PartialEq)]
pub struct How {
    /// The name of the program, for a comment at the beginning.
    pub program: String,
    /// The form of the file.
    pub version: Version,
    /// Binary instead of text: about half as large, and every number keeps all its bits in both.
    pub binary: bool,
    /// Ellipses and splines as straight lines that stay within this distance in millimetres, for programs that do not know
    /// these curves. `None` writes them as what they are.
    pub lines: Option<f64>,
    /// The height of the words in the pictures that are made for dimensions, in millimetres.
    pub words: f64,
    /// So many places behind the point have the sizes in those pictures at most.
    pub digits: usize,
}

impl Default for How {
    fn default() -> How {
        How { program: "Rattle".into(), version: Version::R2000, binary: false, lines: None, words: 3.5, digits: 2 }
    }
}

/// What the parts of the writer share.
pub struct Writer<'a> {
    pub sink: Sink,
    pub how: &'a How,
    /// Millimetres in one unit of the file.
    pub unit: f64,
    /// The next number for the picture of a dimension.
    pictures: usize,
    /// The blocks that were made for dimensions.
    pub made: Vec<Block>,
}

impl Document {
    /// The document as a DXF file in its own units. The same document gives the same bytes.
    ///
    /// Arcs are written counter-clockwise around their axis, as the format wants it: the way in which one is walked is
    /// lost. The width of a line becomes the nearest of the 24 that the format knows. A dimension without a picture gets
    /// one.
    ///
    /// Refused: what the version does not have, as [`Version`] says; names with letters that DXF does not allow; two
    /// layers, blocks, line types or styles with one name; inserts of a block that is not there; numbers that are not
    /// finite.
    pub fn write(&self, how: &How) -> Result<Vec<u8>, Error> {
        frame::check(self, how)?;
        let unit = self.units.millimetres();
        let mut writer = Writer { sink: Sink::new(how.binary), how, unit, pictures: 0, made: Vec::new() };
        // Pictures first, because the blocks stand before the entities that show them
        let draw = |writer: &mut Writer, entities: &[Entity]| {
            entities.iter().map(|entity| writer.with_picture(self, entity)).collect::<Result<Vec<_>, _>>()
        };
        let model = draw(&mut writer, &self.entities)?;
        let paper = draw(&mut writer, &self.paper)?;
        let mut blocks = Vec::new();
        for block in &self.blocks {
            blocks.push(Block { entities: draw(&mut writer, &block.entities)?, ..block.clone() });
        }
        blocks.append(&mut writer.made);
        frame::file(&mut writer, self, &blocks, &model, &paper)?;
        Ok(writer.sink.out)
    }
}

/// Whether the file can say it, with the entity and its layer in the message.
fn cannot(entity: &Entity, what: &str) -> Error {
    Error::new(format!("an entity in the layer {:?}", entity.layer), what)
}

impl Writer<'_> {
    /// Whether the file has the newer form with handles and classes.
    pub fn new_form(&self) -> bool {
        self.how.version > Version::R12
    }

    /// The entity; a dimension without a picture gets the name of one, which is made.
    fn with_picture(&mut self, document: &Document, entity: &Entity) -> Result<Entity, Error> {
        let Shape::Dimension(dimension) = &entity.shape else { return Ok(entity.clone()) };
        if dimension.picture.as_ref().is_some_and(|name| document.block(name).is_some()) {
            return Ok(entity.clone());
        }
        let name = loop {
            self.pictures += 1;
            let name = format!("*D{}", self.pictures);
            if document.block(&name).is_none() {
                break name;
            }
        };
        // A file without units counts in millimetres
        let entities = dimension.picture(self.how.words, self.how.digits, self.unit)?;
        self.made.push(Block { name: name.clone(), base: Vec3::ZERO, entities });
        let shape = Shape::Dimension(Dimension { picture: Some(name), ..dimension.clone() });
        Ok(Entity { shape, ..entity.clone() })
    }

    /// A length in the units of the file.
    pub fn length(&mut self, code: i32, length: f64) {
        self.sink.real(code, length / self.unit);
    }

    /// A point in the units of the file.
    pub fn point(&mut self, code: i32, p: Vec3) {
        self.sink.point(code, p * (1.0 / self.unit));
    }

    fn flat(&mut self, code: i32, p: Vec2) {
        self.sink.flat(code, p * (1.0 / self.unit));
    }

    /// The name of a class, which the old form does not have.
    pub fn class(&mut self, name: &str) {
        if self.new_form() {
            self.sink.text(100, name);
        }
    }

    /// The beginning of an entity: its kind, its look and its class. Gives its handle.
    fn begin(&mut self, entity: &Entity, owner: &Owner, kind: &str, class: &str) -> String {
        self.sink.text(0, kind);
        let mut handle = String::new();
        if self.new_form() {
            handle = self.sink.handle();
            self.sink.texts(&[(5, &handle), (330, &owner.record), (100, "AcDbEntity")]);
        }
        if owner.paper {
            self.sink.whole(67, 1);
        }
        self.sink.text(8, &escape_name(&entity.layer));
        if !same_name(&entity.linetype, "ByLayer") {
            self.sink.text(6, &escape_name(&entity.linetype));
        }
        match entity.colour {
            Colour::ByLayer => {}
            Colour::ByBlock => self.sink.whole(62, 0),
            Colour::Index(number) => self.sink.whole(62, i64::from(number)),
            Colour::Rgb(rgb) => self.sink.whole(420, frame::rgb(rgb)),
        }
        if self.new_form() && entity.width != Width::ByLayer {
            self.sink.whole(370, frame::width(entity.width));
        }
        if !entity.shown {
            self.sink.whole(60, 1);
        }
        self.class(class);
        if entity.thickness != 0.0 {
            self.length(39, entity.thickness);
        }
        handle
    }

    /// The normal of a plane; the usual one goes without saying.
    fn normal(&mut self, normal: Vec3) {
        if normal != Vec3::Z {
            self.sink.point(210, normal);
        }
    }

    /// Writes one entity.
    pub fn entity(&mut self, owner: &Owner, entity: &Entity) -> Result<(), Error> {
        let old = !self.new_form();
        let lacks = |what: &str| Err(cannot(entity, &format!("release 12 of the format has no {what}")));
        match &entity.shape {
            Shape::Point(p) => {
                self.begin(entity, owner, "POINT", "AcDbPoint");
                self.point(10, *p);
            }
            Shape::Curve(piece) => return self.curve(owner, entity, piece),
            Shape::Polyline(polyline) => self.polyline(owner, entity, polyline)?,
            Shape::Path { points, closed } => self.path(owner, entity, points, *closed),
            Shape::Endless { .. } if old => return lacks("endless lines"),
            Shape::Endless { origin, direction, both } => {
                let (kind, class) = if *both { ("XLINE", "AcDbXline") } else { ("RAY", "AcDbRay") };
                self.begin(entity, owner, kind, class);
                self.point(10, *origin);
                self.sink.point(11, *direction);
            }
            Shape::Facets { points, faces } => self.facets(owner, entity, points, faces)?,
            Shape::Hatch(_) if old => return lacks("hatches"),
            Shape::Hatch(hatch) => self.hatch(owner, entity, hatch)?,
            Shape::Text(text) if text.box_width.is_some() => {
                if old {
                    return lacks("texts of several lines");
                }
                self.paragraphs(owner, entity, text)?;
            }
            Shape::Text(text) => {
                self.text(owner, entity, text, None)?;
            }
            Shape::Dimension(dimension) => self.dimension(owner, entity, dimension)?,
            Shape::Leader { .. } if old => return lacks("leaders"),
            Shape::Leader { points, curved } => {
                self.begin(entity, owner, "LEADER", "AcDbLeader");
                self.sink.text(3, "Standard");
                self.sink.wholes(&[(71, 1), (72, i64::from(*curved)), (73, 3), (74, 0), (75, 0)]);
                self.sink.whole(76, points.len() as i64);
                points.iter().for_each(|p| self.point(10, *p));
            }
            Shape::Insert(insert) => self.insert(owner, entity, insert)?,
        }
        Ok(())
    }

    fn curve(&mut self, owner: &Owner, entity: &Entity, piece: &Segment) -> Result<(), Error> {
        if let (Some(distance), Curve::Ellipse { .. } | Curve::Spline(_)) = (self.how.lines, &piece.curve) {
            let points = straight(piece, distance)?;
            let closed = points.len() > 3 && (points[0] - points[points.len() - 1]).length() < 1e-9;
            let points = &points[..points.len() - usize::from(closed)];
            let height = points[0].z;
            if points.iter().any(|p| p.z != height) {
                self.path(owner, entity, points, closed);
                return Ok(());
            }
            let corners = points.iter().map(|&p| Corner { point: flat(p), bulge: 0.0 }).collect();
            let place = Frame { origin: Vec3::Z * height, ..Frame::WORLD };
            return self.polyline(owner, entity, &Polyline { place, corners, closed, width: 0.0 });
        }
        let old = !self.new_form();
        let level = level(piece.clone());
        let piece = &level;
        // Counter-clockwise around the axis
        let (start, end) = (piece.start.min(piece.end), piece.start.max(piece.end));
        let whole = end - start >= TAU - 1e-12;
        match &piece.curve {
            Curve::Line { .. } => {
                self.begin(entity, owner, "LINE", "AcDbLine");
                self.point(10, piece.start_point());
                self.point(11, piece.end_point());
            }
            Curve::Circle { frame, radius } => {
                let plane = ocs(frame.z)?;
                self.begin(entity, owner, if whole { "CIRCLE" } else { "ARC" }, "AcDbCircle");
                self.point(10, plane.local(frame.origin));
                self.length(40, *radius);
                self.normal(frame.z);
                if !whole {
                    let turned = turned(&plane, frame.x);
                    self.class("AcDbArc");
                    self.sink.real(50, (turned + start).to_degrees().rem_euclid(360.0));
                    self.sink.real(51, (turned + end).to_degrees().rem_euclid(360.0));
                }
            }
            Curve::Ellipse { .. } | Curve::Spline(_) if old => {
                let what =
                    "release 12 of the format has no ellipses and splines; `How::lines` makes straight lines of them";
                return Err(cannot(entity, what));
            }
            Curve::Ellipse { frame, major, minor } => {
                self.begin(entity, owner, "ELLIPSE", "AcDbEllipse");
                self.point(10, frame.origin);
                self.point(11, frame.x * *major);
                self.sink.point(210, frame.z);
                self.sink.real(40, minor / major);
                let first = if whole { 0.0 } else { start.rem_euclid(TAU) };
                self.sink.real(41, first);
                self.sink.real(42, if whole { TAU } else { first + (end - start) });
            }
            Curve::Spline(spline) => {
                let (first, last) = spline.domain();
                let own;
                let spline = if start > first || end < last {
                    own = spline.piece(start, end);
                    &own
                } else {
                    spline
                };
                self.begin(entity, owner, "SPLINE", "AcDbSpline");
                let height = spline.points[0].z;
                let is_flat = spline.points.iter().all(|p| p.z == height);
                if is_flat {
                    self.sink.point(210, Vec3::Z);
                }
                let weighted = !spline.weights.is_empty();
                let flags = [(1, spline.is_closed()), (4, weighted), (8, is_flat)];
                let flags = flags.iter().filter(|flag| flag.1).map(|flag| flag.0).sum();
                self.sink.wholes(&[(70, flags), (71, spline.degree as i64), (72, spline.knots.len() as i64)]);
                self.sink.wholes(&[(73, spline.points.len() as i64), (74, 0)]);
                self.sink.real(42, 1e-10);
                self.sink.real(43, 1e-10);
                spline.knots.iter().for_each(|&knot| self.sink.real(40, knot));
                spline.weights.iter().for_each(|&weight| self.sink.real(41, weight));
                spline.points.iter().for_each(|&p| self.point(10, p));
            }
        }
        Ok(())
    }

    fn polyline(&mut self, owner: &Owner, entity: &Entity, polyline: &Polyline) -> Result<(), Error> {
        let Polyline { place, corners, closed, width } = polyline;
        let plane = ocs(place.z)?;
        let height = place.origin.dot(place.z);
        // The corners in the axes that DXF gives to this plane
        let in_plane = |p: Vec2| {
            if *place == plane { p } else { flat(plane.local(place.point(Vec3::new(p.x, p.y, 0.0)))) }
        };
        if self.new_form() {
            self.begin(entity, owner, "LWPOLYLINE", "AcDbPolyline");
            self.sink.wholes(&[(90, corners.len() as i64), (70, i64::from(*closed))]);
            self.length(43, *width);
            if height != 0.0 {
                self.length(38, height);
            }
            for corner in corners {
                self.flat(10, in_plane(corner.point));
                if corner.bulge != 0.0 {
                    self.sink.real(42, corner.bulge);
                }
            }
            self.normal(place.z);
            return Ok(());
        }
        self.begin(entity, owner, "POLYLINE", "");
        self.sink.whole(66, 1);
        self.point(10, Vec3::Z * height);
        self.sink.whole(70, i64::from(*closed));
        if *width != 0.0 {
            self.length(40, *width);
            self.length(41, *width);
        }
        self.normal(place.z);
        for corner in corners {
            self.sink.texts(&[(0, "VERTEX"), (8, &escape_name(&entity.layer))]);
            let p = in_plane(corner.point);
            self.point(10, Vec3::new(p.x, p.y, height));
            if corner.bulge != 0.0 {
                self.sink.real(42, corner.bulge);
            }
        }
        self.sink.texts(&[(0, "SEQEND"), (8, &escape_name(&entity.layer))]);
        Ok(())
    }

    /// Something behind an entity that belongs to it.
    fn part(&mut self, entity: &Entity, owner: &str, paper: bool, kind: &str) {
        self.sink.text(0, kind);
        if self.new_form() {
            let handle = self.sink.handle();
            self.sink.texts(&[(5, &handle), (330, owner), (100, "AcDbEntity")]);
        }
        if paper {
            self.sink.whole(67, 1);
        }
        self.sink.text(8, &escape_name(&entity.layer));
    }

    fn path(&mut self, owner: &Owner, entity: &Entity, points: &[Vec3], closed: bool) {
        let handle = self.begin(entity, owner, "POLYLINE", "AcDb3dPolyline");
        self.sink.whole(66, 1);
        self.point(10, Vec3::ZERO);
        self.sink.whole(70, 8 + i64::from(closed));
        for &p in points {
            self.part(entity, &handle, owner.paper, "VERTEX");
            self.class("AcDbVertex");
            self.class("AcDb3dPolylineVertex");
            self.point(10, p);
            self.sink.whole(70, 32);
        }
        self.part(entity, &handle, owner.paper, "SEQEND");
    }

    fn facets(&mut self, owner: &Owner, entity: &Entity, points: &[Vec3], faces: &[Vec<u32>]) -> Result<(), Error> {
        for face in faces {
            let corners = face.iter().map(|&i| points.get(i as usize).copied()).collect::<Option<Vec<Vec3>>>();
            let corners = corners.ok_or_else(|| cannot(entity, "a flat piece names a corner that is not there"))?;
            let [a, b, c, ref rest @ ..] = corners[..] else {
                return Err(cannot(entity, "a flat piece has fewer than three corners"));
            };
            let d = match *rest {
                [] => c,
                [d] => d,
                _ => return Err(cannot(entity, "a flat piece has more than four corners: divide it")),
            };
            // A single level piece is filled, others are the skin of a body
            if faces.len() == 1 && corners.iter().all(|p| p.z == a.z) {
                self.begin(entity, owner, "SOLID", "AcDbTrace");
                // Line by line
                let last = if rest.is_empty() { [c, c] } else { [d, c] };
                [(10, a), (11, b), (12, last[0]), (13, last[1])].iter().for_each(|&(code, p)| self.point(code, p));
            } else {
                self.begin(entity, owner, "3DFACE", "AcDbFace");
                [(10, a), (11, b), (12, c), (13, d)].iter().for_each(|&(code, p)| self.point(code, p));
            }
        }
        Ok(())
    }

    fn hatch(&mut self, owner: &Owner, entity: &Entity, hatch: &Hatch) -> Result<(), Error> {
        let Frame { origin, x, y, z } = hatch.place;
        let plane = ocs(z)?;
        let along = |v: Vec3| Vec3::new(v.dot(plane.x), v.dot(plane.y), v.dot(plane.z));
        let matrix = Matrix { x: along(x), y: along(y), z: along(z), origin: flat_part(along(origin)) };
        self.begin(entity, owner, "HATCH", "AcDbHatch");
        self.point(10, Vec3::Z * origin.dot(z));
        self.sink.point(210, z);
        let (name, solid) = match &hatch.fill {
            Fill::Solid => ("SOLID", true),
            Fill::Lines { name, .. } => (name.as_str(), false),
        };
        self.sink.text(2, &escape_name(name));
        self.sink.wholes(&[(70, i64::from(solid)), (71, 0), (91, hatch.borders.len() as i64)]);
        for (i, border) in hatch.borders.iter().enumerate() {
            // The first border is the outer one
            self.sink.wholes(&[(92, i64::from(i == 0)), (93, border.len() as i64)]);
            for piece in border {
                let moved = if hatch.place == plane { piece.clone() } else { self.in_plane(entity, piece, &matrix)? };
                self.edge(&level(moved));
            }
            self.sink.whole(97, 0);
        }
        self.sink.wholes(&[(75, 0), (76, i64::from(solid))]);
        if let Fill::Lines { lines, .. } = &hatch.fill {
            let turned = turned(&plane, x);
            let (sin, cos) = turned.sin_cos();
            let turn = |v: Vec2| Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
            self.sink.real(52, 0.0);
            self.sink.real(41, 1.0);
            self.sink.wholes(&[(77, 0), (78, lines.len() as i64)]);
            for line in lines {
                self.sink.real(53, (line.angle + turned).to_degrees());
                let origin = turn(line.origin) + flat(matrix.origin);
                for (code, value) in [(43, origin.x), (44, origin.y)] {
                    self.length(code, value);
                }
                let step = turn(line.step);
                self.length(45, step.x);
                self.length(46, step.y);
                self.sink.whole(79, line.dashes.len() as i64);
                line.dashes.iter().for_each(|&dash| self.length(49, dash));
            }
        }
        self.sink.whole(98, 0);
        Ok(())
    }

    fn in_plane(&self, entity: &Entity, piece: &Segment, matrix: &Matrix) -> Result<Segment, Error> {
        piece.moved(matrix).ok_or_else(|| cannot(entity, "the axes of its plane are not at right angles"))
    }

    fn edge(&mut self, piece: &Segment) {
        match &piece.curve {
            Curve::Line { .. } => {
                self.sink.whole(72, 1);
                self.flat(10, flat(piece.start_point()));
                self.flat(11, flat(piece.end_point()));
            }
            Curve::Circle { frame, radius } => {
                self.sink.whole(72, 2);
                self.flat(10, flat(frame.origin));
                self.length(40, *radius);
                // The angles of a clockwise edge are counted clockwise too
                let way = if piece.end >= piece.start { 1.0 } else { -1.0 };
                let turned = frame.x.y.atan2(frame.x.x);
                let start = ((turned + piece.start) * way).to_degrees().rem_euclid(360.0);
                self.sink.real(50, start);
                self.sink.real(51, start + (piece.end - piece.start).abs().to_degrees().min(360.0));
                self.sink.whole(73, i64::from(way > 0.0));
            }
            Curve::Ellipse { .. } | Curve::Spline(_) => {
                // An ellipse is exactly a spline with weights; programs differ in how they read the angles of one
                let spline = piece.to_spline();
                let weighted = !spline.weights.is_empty();
                self.sink.whole(72, 4);
                self.sink.wholes(&[(94, spline.degree as i64), (73, i64::from(weighted)), (74, 0)]);
                self.sink.wholes(&[(95, spline.knots.len() as i64), (96, spline.points.len() as i64)]);
                spline.knots.iter().for_each(|&knot| self.sink.real(40, knot));
                for (i, &p) in spline.points.iter().enumerate() {
                    self.flat(10, flat(p));
                    if let Some(&weight) = spline.weights.get(i) {
                        self.sink.real(42, weight);
                    }
                }
            }
        }
    }

    /// One line of words; with `note` the words of an insert under this name.
    fn text(&mut self, owner: &Owner, entity: &Entity, text: &Text, note: Option<&str>) -> Result<(), Error> {
        if text.words.contains('\n') {
            return Err(cannot(entity, "a text of several lines needs a `box_width`"));
        }
        let plane = ocs(text.place.z)?;
        let at = plane.local(text.place.origin);
        self.begin(entity, owner, if note.is_some() { "ATTRIB" } else { "TEXT" }, "AcDbText");
        self.point(10, at);
        self.length(40, text.height);
        self.sink.text(1, &escape(&text.words));
        self.sink.real(50, turned(&plane, text.place.x).to_degrees());
        self.sink.real(41, text.stretch);
        self.sink.real(51, text.lean.to_degrees());
        self.sink.text(7, &escape_name(&text.style));
        self.sink.whole(71, 2 * i64::from(text.mirrored[0]) + 4 * i64::from(text.mirrored[1]));
        let across = text.across as i64;
        let up = text.up as i64;
        self.sink.whole(72, across);
        if (across, up) != (0, 0) {
            self.point(11, at);
        }
        self.normal(text.place.z);
        if let Some(name) = note {
            self.class("AcDbAttribute");
            self.sink.text(2, &escape_name(name));
            self.sink.wholes(&[(70, 0), (74, up)]);
        } else {
            self.class("AcDbText");
            self.sink.whole(73, up);
        }
        Ok(())
    }

    fn paragraphs(&mut self, owner: &Owner, entity: &Entity, text: &Text) -> Result<(), Error> {
        let row = match text.up {
            Up::Top => 0,
            Up::Middle => 1,
            Up::Bottom => 2,
            Up::Baseline => return Err(cannot(entity, "a text of several lines does not stand on its baseline")),
        };
        if text.mirrored != [false; 2] {
            return Err(cannot(entity, "a text of several lines cannot be mirrored"));
        }
        let column = match text.across {
            Across::Left => 1,
            Across::Middle => 2,
            Across::Right => 3,
        };
        self.begin(entity, owner, "MTEXT", "AcDbMText");
        self.point(10, text.place.origin);
        self.length(40, text.height);
        self.length(41, text.box_width.unwrap_or(0.0));
        self.sink.wholes(&[(71, 3 * row + column), (72, 1)]);
        let mut words = escape_paragraphs(&text.words);
        if text.lean != 0.0 {
            words.insert_str(0, &format!("\\Q{};", text.lean.to_degrees()));
        }
        if text.stretch != 1.0 {
            words.insert_str(0, &format!("\\W{};", text.stretch));
        }
        // At most 250 letters in one group; the last one has another code. All of them are ASCII here
        let parts: Vec<&[u8]> = words.as_bytes().chunks(250).collect();
        for (i, part) in parts.iter().enumerate() {
            let code = if i + 1 == parts.len() { 1 } else { 3 };
            self.sink.text(code, &String::from_utf8_lossy(part));
        }
        if parts.is_empty() {
            self.sink.text(1, "");
        }
        self.sink.text(7, &escape_name(&text.style));
        self.sink.point(210, text.place.z);
        self.sink.point(11, text.place.x);
        Ok(())
    }

    fn insert(&mut self, owner: &Owner, entity: &Entity, insert: &Insert) -> Result<(), Error> {
        let plane = ocs(insert.place.z)?;
        let handle = self.begin(entity, owner, "INSERT", "AcDbBlockReference");
        if !insert.notes.is_empty() {
            self.sink.whole(66, 1);
        }
        self.sink.text(2, &escape_name(&insert.block));
        self.point(10, plane.local(insert.place.origin));
        for (code, scale) in [(41, insert.scale.x), (42, insert.scale.y), (43, insert.scale.z)] {
            self.sink.real(code, scale);
        }
        self.sink.real(50, turned(&plane, insert.place.x).to_degrees());
        if insert.count != [1; 2] {
            self.sink.wholes(&[(70, i64::from(insert.count[0])), (71, i64::from(insert.count[1]))]);
            self.length(44, insert.step[0]);
            self.length(45, insert.step[1]);
        }
        self.normal(insert.place.z);
        if insert.notes.is_empty() {
            return Ok(());
        }
        let own = Owner { record: handle.clone(), paper: owner.paper };
        for (name, text) in &insert.notes {
            self.text(&own, entity, text, Some(name))?;
        }
        self.part(entity, &handle, owner.paper, "SEQEND");
        Ok(())
    }

    fn dimension(&mut self, owner: &Owner, entity: &Entity, dimension: &Dimension) -> Result<(), Error> {
        let plane = ocs(dimension.plane.z)?;
        // The angles of a plane that is turned beside the axes of DXF
        let turned = turned(&plane, dimension.plane.x);
        let (kind, first) = match dimension.kind {
            Measured::Linear { line, .. } => (0, line),
            Measured::Aligned { line, .. } => (1, line),
            Measured::Between { second, .. } => (2, second[1]),
            Measured::Diameter { ends } => (3, ends[1]),
            Measured::Radius { centre, .. } => (4, centre),
            Measured::Angle { arc, .. } => (5, arc),
            Measured::Ordinate { zero, along_x, .. } => {
                if turned.abs() > 1e-12 {
                    return Err(cannot(entity, "a size from a zero point is written along the axes of DXF alone"));
                }
                (if along_x { 6 + 64 } else { 6 }, zero)
            }
        };
        self.begin(entity, owner, "DIMENSION", "AcDbDimension");
        self.sink.text(2, dimension.picture.as_deref().unwrap_or_default());
        self.point(10, first);
        let words_at = dimension.words_at.map_or(Vec3::ZERO, |p| plane.local(p));
        self.point(11, words_at);
        // 128 when the words have a place of their own
        self.sink.whole(70, kind + 32 + if dimension.words_at.is_some() { 128 } else { 0 });
        self.sink.text(1, &escape_paragraphs(&dimension.words));
        self.sink.text(3, &escape_name(&dimension.style));
        self.normal(dimension.plane.z);
        if self.new_form() {
            let angular = matches!(dimension.kind, Measured::Angle { .. } | Measured::Between { .. });
            let size = dimension.size()?;
            self.sink.real(42, if angular { size } else { size / self.unit });
        }
        match dimension.kind {
            Measured::Linear { from, to, angle, .. } => {
                self.class("AcDbAlignedDimension");
                self.point(13, from);
                self.point(14, to);
                self.sink.real(50, (angle + turned).to_degrees());
                self.class("AcDbRotatedDimension");
            }
            Measured::Aligned { from, to, .. } => {
                self.class("AcDbAlignedDimension");
                self.point(13, from);
                self.point(14, to);
            }
            Measured::Angle { corner, from, to, .. } => {
                self.class("AcDb3PointAngularDimension");
                self.point(13, from);
                self.point(14, to);
                self.point(15, corner);
            }
            Measured::Between { first, second, arc } => {
                self.class("AcDb2LineAngularDimension");
                self.point(13, first[0]);
                self.point(14, first[1]);
                self.point(15, second[0]);
                self.point(16, plane.local(arc));
            }
            Measured::Radius { on, .. } => {
                self.class("AcDbRadialDimension");
                self.point(15, on);
                self.sink.real(40, 0.0);
            }
            Measured::Diameter { ends } => {
                self.class("AcDbDiametricDimension");
                self.point(15, ends[0]);
                self.sink.real(40, 0.0);
            }
            Measured::Ordinate { point, end, .. } => {
                self.class("AcDbOrdinateDimension");
                self.point(13, point);
                self.point(14, end);
            }
        }
        Ok(())
    }
}

/// What an entity belongs to.
pub struct Owner {
    /// The handle of the record of its block.
    pub record: String,
    /// Whether it lies on the sheet of paper.
    pub paper: bool,
}

/// The axes that DXF gives to a plane.
fn ocs(normal: Vec3) -> Result<Frame, Error> {
    plane_of(normal).ok_or_else(|| Error::new("a plane", "its normal has no length"))
}

/// The angle in a plane from its x axis to a direction, in radians.
fn turned(plane: &Frame, x: Vec3) -> f64 {
    x.dot(plane.y).atan2(x.dot(plane.x))
}

fn flat_part(p: Vec3) -> Vec3 {
    Vec3 { z: 0.0, ..p }
}

/// Points on a curve; the straight lines between them stay within the distance.
fn straight(piece: &Segment, distance: f64) -> Result<Vec<Vec3>, Error> {
    let wrong = |error: num::Error| Error::new("a curve", error.to_string());
    // `facets` keeps half of what it is given
    let stops = piece.facets((2.0 * distance).max(2e-6), &[]).map_err(wrong)?;
    Ok(stops.into_iter().map(|t| piece.curve.point(t)).collect())
}

/// Whether sizes are counted in the units of machines (inches) or in metric ones.
pub fn is_metric(units: Units) -> bool {
    !matches!(units, Units::Inches | Units::Feet | Units::Other(3 | 8 | 9 | 10 | 21))
}
