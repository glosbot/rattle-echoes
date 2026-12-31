// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! STL files, the binary kind and the text kind: triangles without looks, and in a text with names. The format has no unit.
//! The first line says which one a file of ours is in, and the programs that slice for printing take millimetres.

use crate::model::{Fineness, Placed, Unit, Welder};
use crate::text::{self, Words, decimal, one_line};
use crate::{Error, Model, Scene, Triangles};
use geom::DISTANCE;
use num::{Matrix, Vec3};

/// Bytes before the first triangle, and for each of them.
const HEAD: usize = 84;
const RECORD: usize = 50;

/// How an STL file is written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Options {
    /// As text, five times as large, instead of numbers of 32 bits.
    pub text: bool,
    /// The lengths in the file.
    pub unit: Unit,
    /// How closely the triangles follow the exact surfaces; `None` for all that the bodies have.
    pub fineness: Option<Fineness>,
}

/// An STL file in millimetres with all bodies in their places, as one heap of triangles. The same scene gives the same
/// bytes.
///
/// An error when the scene does not hold together, when there are more than 2^32 triangles, and when a body is so far from
/// the origin that it loses its shape. The numbers of the format have 32 bits, some seven digits: at 100 m a point moves by
/// up to 0.004 mm. That is an error from 0.002 mm on, unless it is less than a 100,000th of the size of the body.
pub fn write(scene: &Scene) -> Result<Vec<u8>, Error> {
    write_in(scene, "mm", 1.0)
}

/// The same in another unit, with its name for the header and its size in millimetres: `write_in(scene, "in", 25.4)`.
pub fn write_in(scene: &Scene, unit: &str, size: f64) -> Result<Vec<u8>, Error> {
    if !(size.is_finite() && size > 0.0) {
        return Err(Error::new(scene.name, format!("the unit {unit} of an STL file has no size")));
    }
    binary(&scene.model()?, unit, size)
}

/// The same as text or binary, in a known unit, and with as many triangles as it needs.
pub fn write_with(scene: &Scene, options: &Options) -> Result<Vec<u8>, Error> {
    let model = options.fineness.as_ref().map_or_else(|| scene.model(), |fineness| scene.model_as(fineness))?;
    write_model(&model, options)
}

/// A file for each body at each of its places, with the name of the body there, as programs for printing like it.
pub fn write_each(scene: &Scene, options: &Options) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let mut model = options.fineness.as_ref().map_or_else(|| scene.model(), |fineness| scene.model_as(fineness))?;
    let items = std::mem::take(&mut model.items);
    let mut files = Vec::with_capacity(items.len());
    for item in items {
        let name = item.name.clone();
        model.name.clone_from(&name);
        model.items = vec![item];
        files.push((name, write_model(&model, options)?));
    }
    Ok(files)
}

/// The triangles of a model that is there already, such as one that was read from another file. `fineness` says nothing
/// here, because the exact surfaces are not known. Looks and lines are left out, which the format cannot hold.
///
/// A text has a `solid` with a name for each place, and its points to a millionth of a millimetre.
pub fn write_model(model: &Model, options: &Options) -> Result<Vec<u8>, Error> {
    if options.text { as_text(model, options.unit) } else { binary(model, options.unit.short(), options.unit.size()) }
}

fn binary(model: &Model, unit: &str, size: f64) -> Result<Vec<u8>, Error> {
    model.check()?;
    let Ok(count) = u32::try_from(model.count()) else {
        return Err(Error::new(&model.name, "too many triangles for an STL file"));
    };
    let title = format!("{} {} units={unit}", model.program, model.name);
    let mut out: Vec<u8> = Vec::with_capacity(HEAD + RECORD * count as usize);
    out.extend(title.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' }));
    out.resize(80, 0);
    out.extend_from_slice(&count.to_le_bytes());
    for item in &model.items {
        // How far a point moves at most, and the box of all points
        let (mut off, mut low, mut high) = (0f64, [f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for points in placed(model, item) {
            for p in points {
                for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    off = off.max((v - f64::from((v / size) as f32) * size).abs());
                    (low[i], high[i]) = (low[i].min(v), high[i].max(v));
                }
            }
            let [a, b, c] = points;
            for v in [normal(points), a / size, b / size, c / size] {
                for value in [v.x, v.y, v.z] {
                    let value = value as f32;
                    if !value.is_finite() {
                        return Err(Error::new(&item.name, "a point is too far away for an STL file"));
                    }
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0; 2]);
        }
        let widest = (0..3).map(|i| high[i] - low[i]).fold(0.0, f64::max);
        if off > DISTANCE && off > 1e-5 * widest {
            let text = format!("it is so far away that its points move by {off:.4} mm in the 32 bits of an STL file");
            return Err(Error::new(&item.name, text));
        }
    }
    Ok(out)
}

fn as_text(model: &Model, unit: Unit) -> Result<Vec<u8>, Error> {
    model.check()?;
    let mut out = Vec::new();
    for item in &model.items {
        let title = one_line(&format!("{} units={}", item.name, unit.short()));
        out.extend_from_slice(format!("solid {title}\n").as_bytes());
        for points in placed(model, item) {
            let mut line = |start: &str, v: Vec3, decimals: usize| {
                out.extend_from_slice(start.as_bytes());
                for value in [v.x, v.y, v.z] {
                    out.push(b' ');
                    decimal(&mut out, value, decimals);
                }
                out.push(b'\n');
            };
            line("facet normal", normal(points), 6);
            line("outer loop\nvertex", points[0] / unit.size(), unit.decimals());
            line("vertex", points[1] / unit.size(), unit.decimals());
            line("vertex", points[2] / unit.size(), unit.decimals());
            out.extend_from_slice(b"endloop\nendfacet\n");
        }
        out.extend_from_slice(format!("endsolid {title}\n").as_bytes());
    }
    Ok(out)
}

/// The triangles of a part where it stands, with their outside kept when the place mirrors them.
fn placed<'a>(model: &'a Model, item: &Placed) -> impl Iterator<Item = [Vec3; 3]> + use<'a> {
    let place = item.place.unwrap_or(Matrix::IDENTITY);
    let mirrored = place.determinant() < 0.0;
    model.parts[item.part].corners().map(move |points| {
        let [a, b, c] = points.map(|p| place.point(p));
        if mirrored { [a, c, b] } else { [a, b, c] }
    })
}

fn normal([a, b, c]: [Vec3; 3]) -> Vec3 {
    let normal = (b - a).cross(c - a);
    normal.unit().unwrap_or(normal)
}

/// The triangles in a file, binary or text. Corners with the same digits become one point.
///
/// Lengths become millimetres when the first line says `units=` as ours do; other files are taken for millimetres, because
/// the format does not say: [`read_in`] takes another unit. A binary file has one part, a text one for each `solid`. The
/// colours that some programs keep in the two spare bytes of a triangle become looks. The normals in the file do not
/// count: the order of the corners says where outside is.
///
/// `Model::left_out` says when there are triangles without three different corners, or bytes behind the last one.
pub fn read(data: &[u8]) -> Result<Model, Error> {
    read_as(data, None)
}

/// The same with lengths in this unit, whatever the first line says.
pub fn read_in(data: &[u8], unit: Unit) -> Result<Model, Error> {
    read_as(data, Some(unit))
}

fn read_as(data: &[u8], unit: Option<Unit>) -> Result<Model, Error> {
    let count = data.get(80..HEAD).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let size = count.map(|count| HEAD + RECORD * count);
    // Binary files that begin with "solid" are common, so their length decides first
    let is_text = data.trim_ascii_start().get(..5).is_some_and(|word| word.eq_ignore_ascii_case(b"solid"));
    if size != Some(data.len()) && (is_text || data.trim_ascii().is_empty()) {
        return from_text(data, unit);
    }
    let Some((count, size)) = count.zip(size) else {
        return Err(Error::new("the STL file", "it is too short for one, and no text"));
    };
    if size > data.len() {
        let there = (data.len() - HEAD) / RECORD;
        return Err(Error::new("the STL file", format!("it says {count} triangles and ends after {there}")));
    }
    if count == 0 {
        return Err(Error::new("the STL file", "it has no triangles"));
    }
    let mut model = from_binary(data, count, unit)?;
    if size < data.len() {
        model.leave_out(format!("{} bytes behind the last triangle", data.len() - size));
    }
    Ok(model)
}

fn unit_in(line: &str) -> Option<Unit> {
    let word = line.split("units=").nth(1)?;
    Unit::named(word.split_whitespace().next()?)
}

fn from_binary(data: &[u8], count: usize, unit: Option<Unit>) -> Result<Model, Error> {
    let head = &data[..80];
    let title = text::text(head.split(|&b| b == 0).next().unwrap_or_default()).trim().to_string();
    let size = unit.or_else(|| unit_in(&title)).unwrap_or_default().size();
    // One program says the colour of the whole in the header, and marks the triangles that have it
    let whole =
        head.windows(10).find(|part| part.starts_with(b"COLOR=")).map(|part| [part[6], part[7], part[8], part[9]]);
    let mut looks = Looks { whole, ..Looks::default() };
    let mut welder = Welder::default();
    let mut part = Triangles { triangles: Vec::with_capacity(count), ..Triangles::default() };
    let mut empty = 0;
    for (number, record) in data[HEAD..HEAD + RECORD * count].chunks_exact(RECORD).enumerate() {
        let value = |i: usize| f64::from(f32::from_le_bytes([record[i], record[i + 1], record[i + 2], record[i + 3]]));
        let points = [12, 24, 36].map(|i| Vec3::new(value(i), value(i + 4), value(i + 8)) * size);
        if !points.iter().all(|p| p.is_finite()) {
            return Err(Error::new(format!("triangle {number}"), "a corner is not a number"));
        }
        let corners = points.map(|p| welder.add(p));
        if corners[0] == corners[1] || corners[1] == corners[2] || corners[2] == corners[0] {
            empty += 1;
            continue;
        }
        looks.add(u16::from_le_bytes([record[48], record[49]]), &mut part, number - empty);
        part.triangles.push(corners);
    }
    part.points = welder.points;
    part.name.clone_from(&title);
    if !part.looks.is_empty() {
        part.looks.resize(part.triangles.len(), None);
    }
    part.look = looks.whole.map(|colour| looks.number([colour[0], colour[1], colour[2]], colour[3]) as usize);
    let mut model = Model { looks: looks.model.looks, ..Model::one(part) };
    model.left_out_empty(empty);
    Ok(model)
}

/// The colours in the spare bytes: 5 bits for each part.
#[derive(Default)]
struct Looks {
    whole: Option<[u8; 4]>,
    model: Model,
}

impl Looks {
    /// The look of the triangle with this number, which comes next.
    fn add(&mut self, bits: u16, part: &mut Triangles, number: usize) {
        let [low, middle, high] = [0, 5, 10].map(|shift| {
            let five = bits >> shift & 31;
            (five << 3 | five >> 2) as u8
        });
        // With a colour in the header the highest bit says that the triangle has that one, and red is the lowest part.
        // Without one it says that there is a colour, and blue is the lowest part.
        let rgb = match self.whole {
            Some(_) if bits >> 15 == 0 && bits != 0 => [low, middle, high],
            None if bits >> 15 == 1 => [high, middle, low],
            _ => return,
        };
        let look = self.number(rgb, 255);
        part.looks.resize(number, None);
        part.looks.push(Some(look));
    }

    fn number(&mut self, [r, g, b]: [u8; 3], cover: u8) -> u32 {
        self.model.look_of([r, g, b, cover]) as u32
    }
}

fn from_text(data: &[u8], unit: Option<Unit>) -> Result<Model, Error> {
    let mut words = Words::new(data);
    let mut model = Model::default();
    let mut empty = 0;
    loop {
        let start = words.clone();
        let Some(word) = words.next() else { break };
        if !word.eq_ignore_ascii_case(b"solid") {
            // Some programs write a line of their own behind the end
            if model.parts.is_empty() {
                return Err(start.error("a file as text begins with \"solid\""));
            }
            return Err(start.error("something follows that is no \"solid\""));
        }
        let title = text::text(words.line());
        let size = unit.or_else(|| unit_in(&title)).unwrap_or_default().size();
        let name = title.split("units=").next().unwrap_or_default().trim().to_string();
        let mut welder = Welder::default();
        let mut triangles = Vec::new();
        loop {
            let word = words.next().ok_or_else(|| words.error("the file ends within a solid"))?;
            if word.eq_ignore_ascii_case(b"endsolid") {
                words.line();
                break;
            }
            expect(&words, word, b"facet")?;
            next(&mut words, b"normal")?;
            for _ in 0..3 {
                // Some programs write "nan" for the normal of a thin triangle, and nobody needs it
                words.next().ok_or_else(|| words.error("the file ends within a triangle"))?;
            }
            next(&mut words, b"outer")?;
            next(&mut words, b"loop")?;
            let mut corners = [0; 3];
            for corner in &mut corners {
                next(&mut words, b"vertex")?;
                let (mut place, line) = ([0.0; 3], words.clone());
                for value in &mut place {
                    *value = words.number().ok_or_else(|| line.error("a corner without three numbers"))? * size;
                }
                *corner = welder.add(Vec3::new(place[0], place[1], place[2]));
            }
            next(&mut words, b"endloop")?;
            next(&mut words, b"endfacet")?;
            if corners[0] == corners[1] || corners[1] == corners[2] || corners[2] == corners[0] {
                empty += 1;
            } else {
                triangles.push(corners);
            }
        }
        if !welder.points.iter().all(|p| p.is_finite()) {
            return Err(words.error("a corner is too far away"));
        }
        if !triangles.is_empty() {
            model.items.push(Placed { name: name.clone(), part: model.parts.len(), place: None });
            model.parts.push(Triangles { name, points: welder.points, triangles, ..Triangles::default() });
        }
    }
    if model.parts.is_empty() {
        return Err(Error::new("the STL file", "it has no triangles"));
    }
    model.name.clone_from(&model.parts[0].name);
    model.left_out_empty(empty);
    Ok(model)
}

fn next(words: &mut Words, wanted: &[u8]) -> Result<(), Error> {
    let word = words.next().ok_or_else(|| words.error("the file ends within a triangle"))?;
    expect(words, word, wanted)
}

fn expect(words: &Words, word: &[u8], wanted: &[u8]) -> Result<(), Error> {
    if word.eq_ignore_ascii_case(wanted) {
        return Ok(());
    }
    let short: String = text::text(word).chars().take(20).collect();
    Err(words.error(format!("{short:?} stands where \"{}\" should be", text::text(wanted))))
}
