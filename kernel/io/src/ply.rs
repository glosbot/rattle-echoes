// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! PLY files (Polygon File Format, Greg Turk, The PLY Polygon File Format, 1994): a header that says what follows, then
//! the points and faces as text or as binary numbers in either order of bytes.

use crate::model::{Corners, Unit};
use crate::text::{self, Words, count, decimal, number, one_line};
use crate::{Error, Model, Triangles};
use num::Vec3;

/// How the numbers behind the header are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// Binary, the lowest byte first, with 64 bits for each part of a place: nothing is rounded.
    #[default]
    Binary,
    /// The same with the highest byte first.
    BinaryHighest,
    /// Text, to a millionth of a millimetre.
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Whole { bytes: usize, signed: bool },
    Real { bytes: usize },
}

impl Kind {
    fn named(name: &[u8]) -> Option<Kind> {
        let whole = |bytes, signed| Some(Kind::Whole { bytes, signed });
        match name {
            b"char" | b"int8" => whole(1, true),
            b"uchar" | b"uint8" => whole(1, false),
            b"short" | b"int16" => whole(2, true),
            b"ushort" | b"uint16" => whole(2, false),
            b"int" | b"int32" => whole(4, true),
            b"uint" | b"uint32" => whole(4, false),
            b"float" | b"float32" => Some(Kind::Real { bytes: 4 }),
            b"double" | b"float64" => Some(Kind::Real { bytes: 8 }),
            _ => None,
        }
    }

    fn bytes(self) -> usize {
        match self {
            Kind::Whole { bytes, .. } | Kind::Real { bytes } => bytes,
        }
    }

    /// What stands for all of a colour: 1 for a number with a point, and the largest one otherwise.
    fn full(self) -> f64 {
        match self {
            Kind::Whole { bytes, signed } => (1u64 << (8 * bytes - usize::from(signed))) as f64 - 1.0,
            Kind::Real { .. } => 1.0,
        }
    }
}

struct Property {
    name: String,
    /// The kind of the number of entries, for a list.
    list: Option<Kind>,
    kind: Kind,
}

struct Element {
    name: String,
    count: usize,
    properties: Vec<Property>,
    /// Where it stands in the header.
    at: usize,
}

/// Numbers one after the other.
struct Numbers<'a> {
    words: Words<'a>,
    form: Form,
}

impl Numbers<'_> {
    fn next(&mut self, kind: Kind) -> Result<f64, Error> {
        if self.form == Form::Text {
            let word = self.words.next().ok_or_else(|| self.words.error("the file ends too early"))?;
            // Some programs write "nan" for the normal of a point that has none
            let is_none = word.to_ascii_lowercase().ends_with(b"nan");
            return number(word).or(is_none.then_some(f64::NAN)).ok_or_else(|| self.words.error("this is no number"));
        }
        let at = self.words.at;
        let bytes = self.words.data.get(at..at + kind.bytes());
        let bytes = bytes.ok_or_else(|| Error::new(format!("byte {at}"), "the file ends too early"))?;
        self.words.at += kind.bytes();
        let mut lowest = [0u8; 8];
        lowest[..bytes.len()].copy_from_slice(bytes);
        if self.form == Form::BinaryHighest {
            lowest[..bytes.len()].reverse();
        }
        let bits = u64::from_le_bytes(lowest);
        Ok(match kind {
            Kind::Real { bytes: 4 } => f64::from(f32::from_bits(bits as u32)),
            Kind::Real { .. } => f64::from_bits(bits),
            Kind::Whole { signed: false, .. } => bits as f64,
            Kind::Whole { bytes, .. } => {
                let unused = 64 - 8 * bytes as u32;
                ((bits << unused) as i64 >> unused) as f64
            }
        })
    }

    /// The length of a list. It cannot be longer than what is left of the file.
    fn length(&mut self, kind: Kind) -> Result<usize, Error> {
        let length = self.next(kind)?;
        if length < 0.0 || length.fract() != 0.0 || length > (self.words.data.len() - self.words.at) as f64 {
            return Err(self.error("a list with a length that cannot be"));
        }
        Ok(length as usize)
    }

    fn error(&self, message: impl Into<String>) -> Error {
        if self.form == Form::Text {
            self.words.error(message)
        } else {
            Error::new(format!("byte {}", self.words.at), message)
        }
    }
}

/// The mesh in a file, in millimetres where its numbers are in `unit`: the format does not say which one it is.
///
/// Read are the elements `vertex` with places, normals, colours and places on a picture, `face` with its list of points
/// and a colour of its own, `tristrips`, and `edge`. Other elements and values are passed, and `Model::left_out` names the
/// elements. Faces with more than three corners become triangles.
pub fn read(data: &[u8], unit: Unit) -> Result<Model, Error> {
    let (form, elements, title, at) = header(data)?;
    let mut numbers = Numbers { words: Words { data, at }, form };
    let mut model = Model::default();
    let mut part = Triangles { name: title, ..Triangles::default() };
    let mut points = Points::default();
    let mut corners = Corners::default();
    let (mut ring, mut around) = (Vec::new(), Vec::new());
    for element in &elements {
        // Every entry has a byte at least, so a small file cannot ask for much work
        let least: usize = element
            .properties
            .iter()
            .map(|p| if form == Form::Text { 2 } else { p.list.unwrap_or(p.kind).bytes() })
            .sum();
        if element.count.saturating_mul(least) > data.len() - numbers.words.at.min(data.len()) + 1
            || (least == 0 && element.count > 0)
        {
            let text =
                format!("it says {} times \"{}\", which is more than the file can have", element.count, element.name);
            return Err(text::error_at(data, element.at, text));
        }
        match element.name.as_str() {
            "vertex" => points = read_points(&mut numbers, element, unit, &mut part)?,
            "face" => {
                let wanted = Face::new(element);
                for face in 0..element.count {
                    let colour = wanted.read(&mut numbers, element, part.points.len(), &mut ring)?;
                    if ring.len() < 3 {
                        model.leave_out("faces with fewer than three corners");
                        continue;
                    }
                    around.clear();
                    around.extend(ring.iter().map(|&corner| part.points[corner as usize]));
                    corners.cut(&around).map_err(|what| numbers.error(format!("face {face}: {what}")))?;
                    let look = colour.map(|rgba| model.look_of(rgba) as u32);
                    for triangle in &corners.triangles {
                        part.triangles.push(triangle.map(|i| ring[i as usize]));
                        if look.is_some() {
                            part.looks.push(look);
                        }
                    }
                }
            }
            "tristrips" => {
                let wanted = Face::new(element);
                for _ in 0..element.count {
                    wanted.read(&mut numbers, element, usize::MAX, &mut ring)?;
                    // -1 ends a strip; every second triangle runs the other way
                    for strip in ring.split(|&corner| corner == u32::MAX) {
                        for (i, three) in strip.windows(3).enumerate() {
                            let [a, b, c] = if i % 2 == 0 {
                                [three[0], three[1], three[2]]
                            } else {
                                [three[1], three[0], three[2]]
                            };
                            if [a, b, c].iter().any(|&corner| corner as usize >= part.points.len()) {
                                return Err(numbers.error("a strip names a point that is not there"));
                            }
                            part.triangles.push([a, b, c]);
                        }
                    }
                }
            }
            "edge" => {
                for _ in 0..element.count {
                    let mut ends = [None; 2];
                    for property in &element.properties {
                        let value = one(&mut numbers, property)?;
                        match property.name.as_str() {
                            "vertex1" => ends[0] = value,
                            "vertex2" => ends[1] = value,
                            _ => {}
                        }
                    }
                    let line: Vec<u32> =
                        ends.iter().flatten().filter_map(|&end| index(end, part.points.len())).collect();
                    if line.len() < 2 {
                        return Err(numbers.error("an edge without two points of the file"));
                    }
                    part.lines.push(line);
                }
            }
            name => {
                for _ in 0..element.count {
                    for property in &element.properties {
                        one(&mut numbers, property)?;
                    }
                }
                if element.count > 0 {
                    model.leave_out(format!("elements of the kind \"{name}\""));
                }
            }
        }
    }
    let given = |list: &[[f32; 3]]| part.triangles.iter().map(|t| t.map(|corner| list[corner as usize])).collect();
    if !points.normals.is_empty() {
        part.normals = given(&points.normals);
    }
    if !points.colours.is_empty() {
        part.colours = part.triangles.iter().map(|t| t.map(|corner| points.colours[corner as usize])).collect();
    }
    if !points.places.is_empty() {
        part.places = part.triangles.iter().map(|t| t.map(|corner| points.places[corner as usize])).collect();
    }
    if !part.looks.is_empty() {
        part.looks.resize(part.triangles.len(), None);
    }
    model.name.clone_from(&part.name);
    model.add(part, None);
    if model.items.is_empty() { Err(Error::new("the PLY file", "it has no faces")) } else { Ok(model) }
}

/// What the points have beside their places.
#[derive(Default)]
struct Points {
    normals: Vec<[f32; 3]>,
    colours: Vec<[u8; 4]>,
    places: Vec<[f32; 2]>,
}

fn read_points(numbers: &mut Numbers, element: &Element, unit: Unit, part: &mut Triangles) -> Result<Points, Error> {
    let find =
        |names: &[&str]| element.properties.iter().position(|p| p.list.is_none() && names.contains(&p.name.as_str()));
    let all = |list: &[Option<usize>]| list.iter().all(Option::is_some);
    let place = [find(&["x"]), find(&["y"]), find(&["z"])];
    if !all(&place) {
        return Err(text::error_at(numbers.words.data, element.at, "its points have no x, y and z"));
    }
    let normal = [find(&["nx", "normal_x"]), find(&["ny", "normal_y"]), find(&["nz", "normal_z"])];
    let colour = [
        find(&["red", "r", "diffuse_red"]),
        find(&["green", "g", "diffuse_green"]),
        find(&["blue", "b", "diffuse_blue"]),
    ];
    let cover = find(&["alpha", "a", "opacity"]);
    let picture = [find(&["s", "u", "texture_u"]), find(&["t", "v", "texture_v"])];
    let mut found = Points::default();
    let mut values = vec![0.0; element.properties.len()];
    for _ in 0..element.count {
        for (value, property) in values.iter_mut().zip(&element.properties) {
            *value = one(numbers, property)?.unwrap_or(0.0);
        }
        let value = |i: Option<usize>| i.map_or(0.0, |i| values[i]);
        let point = Vec3::new(value(place[0]), value(place[1]), value(place[2])) * unit.size();
        if !point.is_finite() {
            return Err(numbers.error("a point that is not a number"));
        }
        part.points.push(point);
        if all(&normal) {
            let normal = normal.map(|i| value(i) as f32);
            found.normals.push(if normal.iter().all(|v| v.is_finite()) { normal } else { [0.0; 3] });
        }
        if all(&colour) {
            let byte = |i: Option<usize>| {
                i.map_or(255, |i| {
                    (values[i] / element.properties[i].kind.full() * 255.0).round().clamp(0.0, 255.0) as u8
                })
            };
            found.colours.push([byte(colour[0]), byte(colour[1]), byte(colour[2]), byte(cover)]);
        }
        if all(&picture) {
            let picture = picture.map(|i| value(i) as f32);
            found.places.push(if picture.iter().all(|v| v.is_finite()) { picture } else { [0.0; 2] });
        }
    }
    Ok(found)
}

/// A single value; `None` for a list, which is passed.
fn one(numbers: &mut Numbers, property: &Property) -> Result<Option<f64>, Error> {
    let Some(kind) = property.list else { return numbers.next(property.kind).map(Some) };
    for _ in 0..numbers.length(kind)? {
        numbers.next(property.kind)?;
    }
    Ok(None)
}

/// The number of a point, if there is one with it.
fn index(value: f64, count: usize) -> Option<u32> {
    (value >= 0.0 && value.fract() == 0.0 && value < count as f64 && value < f64::from(u32::MAX))
        .then_some(value as u32)
}

/// Which values of a face count.
struct Face {
    corners: Option<usize>,
    colour: [Option<usize>; 4],
}

impl Face {
    fn new(element: &Element) -> Face {
        let find = |list: bool, names: &[&str]| {
            element.properties.iter().position(|p| p.list.is_some() == list && names.contains(&p.name.as_str()))
        };
        let colour = [["red", "r"], ["green", "g"], ["blue", "b"], ["alpha", "a"]].map(|names| find(false, &names));
        Face { corners: find(true, &["vertex_indices", "vertex_index"]), colour }
    }

    /// Fills `ring` with the points of the next face, `u32::MAX` for -1 where `points` has no limit, and gives its colour.
    fn read(
        &self,
        numbers: &mut Numbers,
        element: &Element,
        points: usize,
        ring: &mut Vec<u32>,
    ) -> Result<Option<[u8; 4]>, Error> {
        ring.clear();
        let mut colour = [None; 4];
        for (i, property) in element.properties.iter().enumerate() {
            if Some(i) == self.corners
                && let Some(kind) = property.list
            {
                for _ in 0..numbers.length(kind)? {
                    let value = numbers.next(property.kind)?;
                    if points == usize::MAX && value == -1.0 {
                        ring.push(u32::MAX);
                        continue;
                    }
                    ring.push(
                        index(value, points).ok_or_else(|| numbers.error("a face names a point that is not there"))?,
                    );
                }
                continue;
            }
            let value = one(numbers, property)?;
            for (part, at) in colour.iter_mut().zip(self.colour) {
                if at == Some(i) {
                    *part = value.map(|v| (v / property.kind.full() * 255.0).round().clamp(0.0, 255.0) as u8);
                }
            }
        }
        Ok(match colour {
            [Some(r), Some(g), Some(b), cover] => Some([r, g, b, cover.unwrap_or(255)]),
            _ => None,
        })
    }
}

/// The form, the elements, the title in the first remark, and where the numbers begin.
fn header(data: &[u8]) -> Result<(Form, Vec<Element>, String, usize), Error> {
    let mut words = Words::new(data);
    if words.line() != b"ply" {
        return Err(Error::new("the PLY file", "it does not begin with \"ply\""));
    }
    let (mut form, mut elements, mut title) = (None, Vec::<Element>::new(), String::new());
    loop {
        let at = words.at;
        if at >= data.len() {
            return Err(words.error("the header has no end"));
        }
        let line = words.line();
        let wrong = |what: &str| text::error_at(data, at, what);
        let mut parts = line.split(|b| b.is_ascii_whitespace()).filter(|word| !word.is_empty());
        let mut next = || parts.next().unwrap_or_default();
        match next() {
            b"format" => {
                form = Some(match next() {
                    b"ascii" => Form::Text,
                    b"binary_little_endian" => Form::Binary,
                    b"binary_big_endian" => Form::BinaryHighest,
                    _ => return Err(wrong("a form that is not known")),
                });
            }
            b"comment" => {
                if title.is_empty() && elements.is_empty() {
                    title = text::text(line[7..].trim_ascii());
                }
            }
            b"obj_info" | b"" => {}
            b"element" => {
                let name = text::text(next());
                let count = text::whole(next()).ok_or_else(|| wrong("an element without its number"))?;
                if elements.len() >= 1000 {
                    return Err(wrong("more than 1000 elements"));
                }
                elements.push(Element { name, count, properties: Vec::new(), at });
            }
            b"property" => {
                let first = next();
                let unknown = || wrong("a kind of number that is not known");
                let (list, kind) = if first == b"list" {
                    let list = Kind::named(next()).ok_or_else(unknown)?;
                    if matches!(list, Kind::Real { .. }) {
                        return Err(wrong("the length of a list is a whole number"));
                    }
                    (Some(list), Kind::named(next()).ok_or_else(unknown)?)
                } else {
                    (None, Kind::named(first).ok_or_else(unknown)?)
                };
                let name = text::text(next());
                let element = elements.last_mut().ok_or_else(|| wrong("a property without an element"))?;
                element.properties.push(Property { name, list, kind });
            }
            b"end_header" => {
                let form = form.ok_or_else(|| wrong("the header does not say the form"))?;
                return Ok((form, elements, title, words.at));
            }
            _ => return Err(wrong("a line that no header has")),
        }
    }
}

/// A model at its places as one mesh, with lengths in `unit`: the points with their colours, where the model has one for
/// each of them, and otherwise the faces with the colours of their looks. Names other than the title, normals, places on
/// pictures and lines are left out.
pub fn write(model: &Model, unit: Unit, form: Form) -> Result<Vec<u8>, Error> {
    let all = model.joined()?;
    // Colours at points only when every part has them; those of looks otherwise
    let parts: Option<Vec<Vec<[u8; 4]>>> = model.parts.iter().map(Triangles::point_colours).collect();
    let coloured = parts.is_none()
        && model.items.iter().any(|item| {
            let part = &model.parts[item.part];
            part.look.is_some() || !part.looks.is_empty()
        });
    let form_name = match form {
        Form::Text => "ascii",
        Form::Binary => "binary_little_endian",
        Form::BinaryHighest => "binary_big_endian",
    };
    let mut head = format!("ply\nformat {form_name} 1.0\n");
    let title = one_line(&model.name);
    if !title.is_empty() {
        head += &format!("comment {title}\n");
    }
    const COLOUR: &str = "property uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar alpha\n";
    head += &format!("element vertex {}\nproperty double x\nproperty double y\nproperty double z\n", all.points.len());
    head += if parts.is_some() { COLOUR } else { "" };
    head += &format!("element face {}\nproperty list uchar int vertex_indices\n", all.triangles.len());
    head += if coloured { COLOUR } else { "" };
    head += "end_header\n";
    if all.points.len() > i32::MAX as usize {
        return Err(Error::new(&model.name, "too many points for a PLY file"));
    }
    let mut out = head.into_bytes();
    let point_colours = parts.iter().flat_map(|parts| model.items.iter().flat_map(|item| &parts[item.part]));
    let mut point_colours = point_colours.copied();
    let put = |out: &mut Vec<u8>, bytes: [u8; 4]| match form {
        Form::Text => bytes.iter().for_each(|&byte| {
            out.push(b' ');
            count(out, usize::from(byte));
        }),
        _ => out.extend_from_slice(&bytes),
    };
    for p in &all.points {
        let p = *p / unit.size();
        for (i, value) in [p.x, p.y, p.z].into_iter().enumerate() {
            match form {
                Form::Text => {
                    if i > 0 {
                        out.push(b' ');
                    }
                    decimal(&mut out, value, unit.decimals());
                }
                Form::Binary => out.extend_from_slice(&value.to_le_bytes()),
                Form::BinaryHighest => out.extend_from_slice(&value.to_be_bytes()),
            }
        }
        if let Some(colour) = point_colours.next() {
            put(&mut out, colour);
        }
        if form == Form::Text {
            out.push(b'\n');
        }
    }
    let colours: Vec<[u8; 4]> = model.looks.iter().map(crate::Look::bytes).collect();
    let looks = model.items.iter().flat_map(|item| {
        let part = &model.parts[item.part];
        (0..part.triangles.len()).map(|triangle| part.look_at(triangle))
    });
    for (corners, look) in all.triangles.iter().zip(looks) {
        out.push(if form == Form::Text { b'3' } else { 3 });
        for corner in corners {
            match form {
                Form::Text => {
                    out.push(b' ');
                    count(&mut out, *corner as usize);
                }
                Form::Binary => out.extend_from_slice(&corner.to_le_bytes()),
                Form::BinaryHighest => out.extend_from_slice(&corner.to_be_bytes()),
            }
        }
        if coloured {
            // Where only some triangles have a look, the others are grey
            put(&mut out, look.map_or([200, 200, 200, 255], |look| colours[look]));
        }
        if form == Form::Text {
            out.push(b'\n');
        }
    }
    Ok(out)
}
