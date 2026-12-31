// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! IGES 5.3 files: bodies with exact faces, the parts that they are put together from, and loose curves and points.
//!
//! The format is older than STEP, and programs still send surfaces with it. Two ways to hold a body are in use, and
//! `Form` says which one is written:
//!
//! - `Form::Solids`: solids (type 186) whose faces share their edges, so that nothing has to be sewn together.
//! - `Form::Faces`: trimmed surfaces (type 144), each with borders of its own. Every program reads them. Reading sews
//!   the faces of a group together where their borders are the same, and a closed skin becomes a solid.
//!
//! ```
//! use io::exact::{Model, Product};
//! use io::iges::{self, Iges, Unit};
//! use geom::{Curve, Segment};
//! use num::Vec3;
//!
//! let line = Curve::Line { origin: Vec3::ZERO, direction: Vec3::X };
//! let mut file = Iges { unit: Unit::Inch, ..Iges::default() };
//! file.loose.wires.push(iges::Wire { curves: vec![Segment { curve: line, start: 0.0, end: 25.4 }], ..Default::default() });
//! let back = iges::read(&iges::write(&file)?)?;
//! // Millimetres inside the kernel, whatever the file has
//! assert!((back.loose.wires[0].curves[0].length() - 25.4).abs() < 1e-9);
//! # Ok::<(), io::Error>(())
//! ```

mod csg;
mod curves;
mod faces;
mod file;
mod lines;
mod solids;
mod surfaces;
mod tree;
mod unit;
mod write;

pub use crate::brep::shared::{Loose, Spot, Wire};
pub use unit::Unit;
pub use write::write;

use crate::Error;
use crate::brep::shared::FAR;
use crate::exact::{Color, Model};
use file::{File, Record, Value};
use num::{Matrix, Vec3};
use std::collections::BTreeMap;

/// What an IGES file holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Iges {
    /// What the file says about itself.
    pub header: Header,
    /// The unit in which its numbers are. Only the file has it: everything here is in millimetres.
    pub unit: Unit,
    /// How `write` puts bodies into the file. `read` says `Faces` when it had to sew faces together.
    pub form: Form,
    /// The parts and their bodies, in millimetres.
    pub model: Model,
    /// Curves and points that belong to no body, in the coordinates of the model.
    pub loose: Loose,
    /// What the file has and the rest lacks, with its count, such as notes and dimensions. Empty for a file that was read
    /// completely.
    pub left_out: BTreeMap<String, usize>,
    /// Faults of the file that could be repaired, each with its place.
    pub repairs: Vec<Error>,
}

/// What a file says about itself. `Header::default()` says nothing, which a file may do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Header {
    /// What the sender calls the product: the name of the root. `write` takes that of the root where this is empty.
    pub product: String,
    /// The name that the file had when it was written.
    pub name: String,
    /// The program that made the shapes.
    pub system: String,
    /// The program that wrote the file.
    pub program: String,
    /// When it was written: "20260813.091430", or with two digits for the year.
    pub time: String,
    /// Who made it.
    pub author: String,
    /// For whom they work.
    pub organization: String,
    /// The smallest distance that counts, in millimetres. 0 where the file does not say it; `write` then says 1e-6.
    pub accuracy: f64,
}

/// How a file holds its bodies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// Solids and shells whose faces share their edges (types 186 and 514).
    #[default]
    Solids,
    /// Trimmed surfaces, each alone (type 144), those of one body in a group.
    Faces,
}

/// Reads a whole file.
///
/// An error names the entry and its type: what is not IGES or is damaged, a border that is not closed, a solid with a
/// hole in its skin, a number too large to compute with. Files in the compressed and in the binary form are refused.
///
/// Entries that are no shapes, such as notes, dimensions and views, are counted in `Iges::left_out`.
pub fn read(data: &[u8]) -> Result<Iges, Error> {
    let file = File::new(data)?;
    let (header, unit, size) = head(&file)?;
    // Entries can refer to each other so that a small file describes endless many faces. Real ones read most once
    let left = 1_000_000 + 100 * data.len();
    let accuracy = header.accuracy / size;
    let mut reader =
        Reader { file, size, accuracy, left_out: BTreeMap::new(), repairs: Vec::new(), left, sewed: false };
    let (model, loose) = tree::model(&mut reader, &header.product)?;
    let form = if reader.sewed { Form::Faces } else { Form::Solids };
    Ok(Iges { header, unit, form, model, loose, left_out: reader.left_out, repairs: reader.repairs })
}

/// What the file says about itself, its unit, and the millimetres of one of its numbers.
fn head(file: &File) -> Result<(Header, Unit, f64), Error> {
    let wrong = |what: &str| Error::new("the part G", what);
    let text = |at: usize| match file.global.get(at) {
        Some(Value::Text(text)) => text.trim().to_string(),
        _ => String::new(),
    };
    let number = |at: usize| match file.global.get(at) {
        Some(Value::Number(number)) => Some(*number),
        _ => None,
    };
    let flag = number(13).unwrap_or(1.0);
    // 3 says that only the name counts; a name that is known is believed first
    let unit = match Unit::from_flag(flag) {
        Some(unit) => unit,
        None => Unit::from_name(&text(14)).ok_or_else(|| wrong("a unit of length that is not known"))?,
    };
    let scale = number(12).filter(|scale| *scale != 0.0).unwrap_or(1.0);
    let size = unit.millimetres() / scale;
    if !(size.is_finite() && size > 0.0) {
        return Err(wrong("a scale that cannot be one"));
    }
    let accuracy = number(18).map_or(0.0, |least| least * size);
    let header = Header {
        product: text(2),
        name: text(3),
        system: text(4),
        program: text(5),
        time: text(17),
        author: text(20),
        organization: text(21),
        accuracy: if accuracy.is_finite() && accuracy > 0.0 { accuracy } else { 0.0 },
    };
    Ok((header, unit, size))
}

struct Reader<'a> {
    file: File<'a>,
    /// Millimetres of one unit of the file.
    size: f64,
    /// The smallest distance that counts, in units of the file.
    accuracy: f64,
    left_out: BTreeMap<String, usize>,
    repairs: Vec<Error>,
    /// So many more letters may be read, each as often as its entry is.
    left: usize,
    /// Faces were sewn together.
    sewed: bool,
}

impl Reader<'_> {
    fn record(&mut self, number: i64) -> Result<Record, Error> {
        let size = self.file.size(number);
        if self.left < size {
            return Err(self
                .file
                .error(number, "the file uses its own pieces so often that the shapes would never end"));
        }
        self.left -= size;
        self.file.record(number)
    }

    fn leave_out(&mut self, what: impl Into<String>) {
        *self.left_out.entry(what.into()).or_default() += 1;
    }

    /// From the coordinates of the file to millimetres.
    fn whole(&self) -> Matrix {
        let axis = |v: Vec3| v * self.size;
        Matrix { x: axis(Vec3::X), y: axis(Vec3::Y), z: axis(Vec3::Z), origin: Vec3::ZERO }
    }

    /// Where an entry goes.
    fn place(&mut self, number: i64) -> Result<Matrix, Error> {
        let mut next = self.file.entry(number)?.matrix;
        let mut result = Matrix::IDENTITY;
        for _ in 0..curves::DEEP {
            if next == 0 {
                return Ok(result);
            }
            result = result.then(&self.matrix(next)?);
            next = self.file.entry(next)?.matrix;
        }
        Err(self.file.error(number, "its place is made of too many others"))
    }

    /// The numbers of a place (124), without those that it refers to.
    fn matrix(&mut self, number: i64) -> Result<Matrix, Error> {
        let record = self.record(number)?;
        if record.kind != 124 {
            return Err(self.file.error(number, "this should be a place"));
        }
        let n = (0..12).map(|i| record.number(i)).collect::<Result<Vec<_>, _>>();
        let n = n.map_err(|what| self.file.error(number, what))?;
        let column = |i: usize| Vec3::new(n[i], n[4 + i], n[8 + i]);
        let matrix = Matrix { x: column(0), y: column(1), z: column(2), origin: column(3) };
        if matrix.origin.length() * self.size > FAR {
            return Err(self.file.error(number, "this place is too far away"));
        }
        self.square(matrix).ok_or_else(|| self.file.error(number, "a place that stretches or skews"))
    }

    /// A matrix with ten digits is not quite one that only turns: its axes are made square to each other again. `None`
    /// for one that is far from that.
    fn square(&self, matrix: Matrix) -> Option<Matrix> {
        let Matrix { x, y, z, origin } = matrix;
        let (one, two) = (x.unit()?, y.unit()?);
        let y = (two - one * one.dot(two)).unit()?;
        let up = one.cross(y);
        let up = if up.dot(z) < 0.0 { -up } else { up };
        let ends = [(matrix.x, one), (matrix.y, y), (z, up)];
        ends.iter().all(|(old, new)| (*old - *new).length() < 1e-4).then_some(Matrix { x: one, y, z: up, origin })
    }

    /// Free text: the name that belongs to an entry (406, form 15), or its label.
    fn name(&mut self, number: i64) -> String {
        let named = self.record(number).ok().and_then(|record| {
            let first = record.own_size()?;
            // Behind the parameters come the entries that refer to it, and then its properties
            let links = record.count(first).ok()?;
            let count = record.count(first + 1 + links).ok()?;
            let list = (0..count).map(|i| record.whole(first + 2 + links + i).ok()).collect::<Option<Vec<_>>>()?;
            list.into_iter().find_map(|property| {
                let record = self.record(property).ok().filter(|record| (record.kind, record.form) == (406, 15))?;
                record.text(1)
            })
        });
        named.or_else(|| self.file.entry(number).ok().map(|entry| entry.label.clone())).unwrap_or_default()
    }

    fn color(&mut self, number: i64) -> Result<Option<Color>, Error> {
        let color = self.file.entry(number)?.color;
        let simple = |name: &str, rgb: [f64; 3]| Some(Color { name: name.into(), rgb, opacity: 1.0 });
        Ok(match color {
            1 => simple("black", [0.0, 0.0, 0.0]),
            2 => simple("red", [1.0, 0.0, 0.0]),
            3 => simple("green", [0.0, 1.0, 0.0]),
            4 => simple("blue", [0.0, 0.0, 1.0]),
            5 => simple("yellow", [1.0, 1.0, 0.0]),
            6 => simple("magenta", [1.0, 0.0, 1.0]),
            7 => simple("cyan", [0.0, 1.0, 1.0]),
            8 => simple("white", [1.0, 1.0, 1.0]),
            0.. => None,
            _ => {
                let record = self.record(-color)?;
                if record.kind != 314 {
                    return Err(self.file.error(number, "its color is none"));
                }
                let part = |i: usize| record.number(i).map(|part| (part / 100.0).clamp(0.0, 1.0));
                let rgb = [part(0), part(1), part(2)];
                let [Ok(r), Ok(g), Ok(b)] = rgb else {
                    return Err(self.file.error(-color, "a color without its three numbers"));
                };
                Some(Color { name: record.text(3).unwrap_or_default(), rgb: [r, g, b], opacity: 1.0 })
            }
        })
    }
}
