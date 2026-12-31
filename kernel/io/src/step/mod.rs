// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! STEP files (AP203, AP214, AP242): solids and surface bodies with exact faces, names, colors and the tree of parts.
//!
//! ```
//! # fn show(data: &[u8]) -> Result<(), io::Error> {
//! let step = io::step::read(data)?;
//! for one in step.model.placed(10_000).ok_or(io::Error::new("the parts", "too many"))? {
//!     let corner = one.place.point(one.body.corners[0]); // the body has its own coordinates, `place` brings it into the model
//!     println!("{} {}: {} faces, {corner:?}", one.path.join("/"), one.body.name, one.body.faces.len());
//! }
//! # Ok(())
//! # }
//! ```
//!
//! `exact` describes the data. It is plain, and nothing here makes a mesh. What a user of it should know:
//! - Lengths come in millimetres and angles in radians, whatever the file has.
//! - Swept and turned curves become spline surfaces, and hyperbolas and parabolas spline curves with weights: the same
//!   shape, exactly. A swept surface reaches a little further than its face. `Reading::curves_on_surfaces` asks for the
//!   curves on surfaces (PCURVE), too.
//! - What is no body stands in `Step::extra`: single curves and points, layers, materials, properties, dimensions and
//!   tolerances. Each says to which part, face or edge it belongs.
//! - A part whose place in the file mirrors or enlarges it becomes a product of its own that is mirrored or enlarged, so
//!   that every place only turns and moves.
//! - Edges end where their curve is nearest to the corner. `Body::gap` says how far apart the two are; files with
//!   0.17 mm are known, and OpenCascade gives the corner the same tolerance there.
//! - A solid whose faces all look into it is turned, and a surface body with more than two faces at an edge is read as
//!   several. `Step::repairs` says so.
//! - OpenCascade writes some faces with their borders the wrong way round. Neighbours prove which; these are turned and
//!   listed in `Step::repairs`. A shell that does not close even so is an error.
//! - A whole sphere has only a point as its border, or nothing. OpenCascade adds a seam there; this does not.
//! - A face of a scene that runs all around its surface gets a seam. Where no straight line fits between its holes it
//!   keeps two borders, and `Made::notes` says so. A face on a spline surface that lies across the beginning of its
//!   surface gets a surface that begins elsewhere, or is written as several faces. Its edges shorter than 1e-6 mm and
//!   its faces narrower than that are left out, and so are splinters up to 0.001 mm wide whose sides cross each other.
//!
//! Out go the models that `read` gives, or the bodies of a scene:
//!
//! ```
//! # fn save(scene: &io::Scene) -> Result<Vec<u8>, io::Error> {
//! use io::step::{Header, Made, model, write};
//! let Made { model, notes } = model(scene)?;
//! notes.iter().for_each(|note| println!("{note}")); // what is not exact in the file, or unusual
//! write(&model, &Header { name: "lamp.step".into(), system: "rattle".into(), ..Header::default() })
//! # }
//! ```

mod assembly;
mod attributes;
mod borders;
mod bounded;
pub(crate) mod chart;
mod curve;
mod damage;
mod ends;
mod extra;
mod facets;
mod laid;
mod lines;
mod mend;
mod mirrored;
mod own;
pub mod pmi;
mod reading;
pub(crate) mod scene;
pub(crate) mod seams;
mod shape;
mod single;
mod slivers;
pub(crate) mod spline;
mod start;
mod surface;
mod text;
mod thin;
mod trace;
mod tree;
mod twins;
mod unit;
pub(crate) mod write;

pub use assembly::assembly;
pub use extra::{Document, Extra, Layer, Material, Property, Shape, Single, Spot, Thing, Trace, Value};
pub use mirrored::unmirrored;
pub use pmi::Pmi;
pub(crate) use scene::closed;
pub use scene::{Made, bodies, model};
pub(crate) use tree::has_circle;
pub use write::{write, write_with};

use crate::Error;
use crate::exact::{Color, Model};
use geom::Frame;
use num::Vec3;
use std::collections::BTreeMap;
use text::{File, Record};
use unit::Units;

/// Beyond this nothing is a part any more, and computing with it would give infinite numbers. In millimetres.
const FAR: f64 = 1e12;

/// The name of a face that is a flat piece of a curved one.
pub const FACET: &str = "facet";

/// What a STEP file holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// What the file says about itself.
    pub header: Header,
    /// The parts and their bodies, in millimetres.
    pub model: Model,
    /// What the file has beside its bodies.
    pub extra: Extra,
    /// What the file has and neither `model` nor `extra` holds, with its count: kinds of shapes that cannot be read, such
    /// as triangles. Empty for a file that was read completely.
    pub left_out: BTreeMap<String, usize>,
    /// Faults of the file, each with its place: faces whose borders ran the wrong way round and were turned, and bodies
    /// whose edges end farther beside their corners than the file promises, see `exact::Body::gap`. Those stay as they
    /// are. Empty for a file without such faults.
    pub repairs: Vec<Error>,
}

/// What a file says about itself. `Header::default()` says nothing, which a file may do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Header {
    /// Mostly the name that the file had when it was written.
    pub name: String,
    /// Empty, or as the file writes it: "2026-08-13T09:14:30-07:00".
    pub time: String,
    /// The program that made the shapes: "Autodesk Translation Framework v15.8.0.0" is Fusion.
    pub system: String,
    /// The edition of the standard, such as "AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }". `write` always writes that one
    /// and leaves this out of account.
    pub schema: String,
    /// How exact the shapes are, in millimetres: how far edges and corners may be from the faces that they belong to.
    /// 0 where the file does not say it. Fusion says 0.01 and OpenCascade 1e-7, which its own files do not always keep.
    pub accuracy: f64,
}

/// How a file is read. The default reads what `read` does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// Reads the curves that a file has of its edges in the parameters of their surfaces into `Extra::traces`, too. It
    /// takes longer.
    pub curves_on_surfaces: bool,
    /// Goes on behind a fault: a face or a body that cannot be read is left out and counted in `Step::left_out`, a solid
    /// that is open becomes a surface body, and a file that ends too early is read as far as it goes. Each fault stands in
    /// `Step::repairs`. Without this the first fault ends the reading with an error.
    pub keep_going: bool,
}

/// Reads a whole file.
///
/// An error names the line and the record: what is not STEP, damaged, a kind of surface or curve that this crate does not
/// know, a shell without faces, with a face twice or that does not close, or a number too large to compute with.
///
/// Whether the edges lie on the surfaces of their faces is not looked at here: a cylinder with a wrong radius is read as
/// the file has it. `body::faces::body` checks it when it makes a solid of the faces. The ends of the edges are compared
/// with their corners, see `exact::Body::gap` and `Step::repairs`.
pub fn read(data: &[u8]) -> Result<Step, Error> {
    read_with(data, &Reading::default())
}

/// Reads a whole file as `want` says. See `read`.
pub fn read_with(data: &[u8], want: &Reading) -> Result<Step, Error> {
    read_as(data, want, true)
}

/// Reads a file whose bodies may be damaged, and hands them on as they are, for `body::heal`.
///
/// Other than in `read`, a border may have its edges in a wrong order or direction, a shell may name a face twice, and a
/// solid may have an open shell or faces that do not agree about its outside. Such a body keeps `solid`, for that is what
/// the file says, but its `Shell::closed` is false, and `Step::repairs` names it. No face is turned, and no edges become one.
///
/// `Reading::keep_going` is for the other wish: as much as can be read of a damaged file, with sound bodies only.
pub fn read_damaged(data: &[u8]) -> Result<Step, Error> {
    read_as(data, &Reading::default(), false)
}

fn read_as(data: &[u8], want: &Reading, strict: bool) -> Result<Step, Error> {
    let mut repairs = Vec::new();
    let file = if want.keep_going { File::as_far(data, &mut repairs)? } else { File::new(data)? };
    let header = match header(&file) {
        Ok(header) => header,
        Err(error) if want.keep_going => {
            repairs.push(error);
            Header::default()
        }
        Err(error) => return Err(error),
    };
    // Records can refer to each other so that a small file describes endless many faces. Real ones read most records once
    let left = 100_000 + 100 * file.size();
    let mut reader = Reader {
        file,
        want: *want,
        flat: false,
        colors: BTreeMap::new(),
        line_colors: BTreeMap::new(),
        spots: BTreeMap::new(),
        extra: Extra::default(),
        left_out: BTreeMap::new(),
        repairs,
        accuracy: 0.0,
        left,
        strict,
    };
    tree::colors(&mut reader)?;
    let mut model = tree::model(&mut reader)?;
    attributes::read(&mut reader)?;
    reader.extra.pmi = pmi::read(&mut reader)?;
    mirrored::unmirrored(&mut model, &mut reader.extra)?;
    let header = Header { accuracy: reader.accuracy, ..header };
    Ok(Step { header, model, extra: reader.extra, left_out: reader.left_out, repairs: reader.repairs })
}

fn header(file: &File) -> Result<Header, Error> {
    let mut header = Header::default();
    if let Some(part) = file.header("FILE_NAME")? {
        header = Header { name: part.text(0)?, time: part.text(1)?, system: part.text(5)?, ..header };
    }
    if let Some(part) = file.header("FILE_SCHEMA")?
        && let Some(text::Value::Text(schema)) = part.list(0)?.first()
    {
        header.schema = schema.clone();
    }
    Ok(header)
}

struct Reader<'a> {
    file: File<'a>,
    want: Reading,
    /// While a curve on a surface is read: its points have two numbers, and no units.
    flat: bool,
    /// By the record that has the color: a body or a face.
    colors: BTreeMap<u64, Color>,
    /// The same for curves and points.
    line_colors: BTreeMap<u64, Color>,
    /// What has become of a record: of a product definition, a body, a face, an edge, a corner, a curve or a point.
    spots: BTreeMap<u64, Vec<Spot>>,
    extra: Extra,
    left_out: BTreeMap<String, usize>,
    repairs: Vec<Error>,
    /// Of the least exact bodies, in millimetres.
    accuracy: f64,
    /// How many more bytes of records may be read, each as often as its record is.
    left: usize,
    /// Bodies that do not close or hang together are refused.
    strict: bool,
}

impl<'a> Reader<'a> {
    fn record(&mut self, id: u64) -> Result<Record<'a>, Error> {
        let record = self.file.record(id)?;
        if self.left < record.bytes {
            return Err(self.file.error(id, "the file uses its own pieces so often that the shapes would never end"));
        }
        self.left -= record.bytes;
        Ok(record)
    }

    /// Notes what has become of a record.
    fn found(&mut self, id: u64, spot: Spot) {
        self.spots.entry(id).or_default().push(spot);
    }

    fn leave_out(&mut self, what: impl Into<String>) {
        *self.left_out.entry(what.into()).or_default() += 1;
    }

    /// When the reading goes on behind faults: counts what was lost and notes why. Otherwise the fault is an error.
    fn excuse(&mut self, error: Error, what: &str) -> Result<(), Error> {
        if !self.want.keep_going {
            return Err(error);
        }
        self.leave_out(format!("{what}, damaged"));
        self.repairs.push(error);
        Ok(())
    }

    /// The three numbers of a point or a direction.
    fn triple(&mut self, id: u64, kind: &str) -> Result<Vec3, Error> {
        let record = self.record(id)?;
        let Some(part) = record.part(kind) else {
            return Err(record.error(format!("this should be a {kind}, not a {}", record.kind())));
        };
        match part.numbers(1)?[..] {
            [x, y, z] => Ok(Vec3::new(x, y, z)),
            [x, y] if self.flat => Ok(Vec3::new(x, y, 0.0)),
            _ => Err(part.error(format!("a {kind} needs three numbers"))),
        }
    }

    fn point(&mut self, id: u64, units: &Units) -> Result<Vec3, Error> {
        let p = self.triple(id, "CARTESIAN_POINT")? * units.length;
        if p.length() < FAR { Ok(p) } else { Err(self.file.error(id, "this point is too far away")) }
    }

    fn direction(&mut self, id: u64) -> Result<Vec3, Error> {
        let direction = self.triple(id, "DIRECTION")?;
        direction.unit().ok_or_else(|| self.file.error(id, "this direction has no length"))
    }

    fn frame(&mut self, id: u64, units: &Units) -> Result<Frame, Error> {
        let record = self.record(id)?;
        if self.flat
            && let Some(part) = record.part("AXIS2_PLACEMENT_2D")
        {
            let origin = self.point(part.reference(1)?, units)?;
            let x = if let Some(id) = text::reference(part.value(2)) { self.direction(id)? } else { Vec3::X };
            return Frame::new(origin, Vec3::Z, x).ok_or_else(|| part.error("this place has no direction"));
        }
        let Some(part) = record.part("AXIS2_PLACEMENT_3D") else {
            return Err(record.error(format!("this should be an AXIS2_PLACEMENT_3D, not a {}", record.kind())));
        };
        let origin = self.point(part.reference(1)?, units)?;
        let z = if let Some(id) = text::reference(part.value(2)) { self.direction(id)? } else { Vec3::Z };
        // Without a direction for x the standard takes the world's x, or y where z is x
        let x = match text::reference(part.value(3)) {
            Some(id) => self.direction(id)?,
            None if z.cross(Vec3::X).length() < 1e-9 => Vec3::Y,
            None => Vec3::X,
        };
        Frame::new(origin, z, x).ok_or_else(|| part.error("the two axes of this place are the same"))
    }
}
