// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! AMF files (Additive Manufacturing File Format, ISO/ASTM 52915): objects with their materials and colours, and the places
//! where they stand, as XML, alone or packed into a zip archive.

use crate::exact::Color;
use crate::model::{MOST_PLACES, Placed, Unit};
use crate::text::{self, decimal, number};
use crate::xml::{Event, Tag, Xml, decoded, inside, xml};
use crate::zip::{self, Archive, File};
use crate::{Error, Look, Model, Triangles};
use num::{Matrix, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The most bytes that the packed text of a file may have when nobody says more: 1 GB.
const MOST: usize = 1 << 30;

/// The bodies in a file, in millimetres whatever unit it has. A volume of an object is a part of its own, because each has
/// its own material. An object that no constellation names stands where it is.
///
/// Refused are materials and colours that are formulas. Curved triangles count as flat, and `Model::left_out` says so.
pub fn read(data: &[u8]) -> Result<Model, Error> {
    read_up_to(data, MOST)
}

/// The same with an error for a packed file with more than `most` bytes of text.
pub fn read_up_to(data: &[u8], most: usize) -> Result<Model, Error> {
    let unpacked;
    let mut data = data;
    if data.starts_with(b"PK") {
        let archive = Archive::open(data)?;
        let mut names = archive.names().filter(|name| name.to_ascii_lowercase().ends_with(".amf"));
        let name = names.next().or_else(|| archive.names().next());
        unpacked = archive.read(name.ok_or_else(|| Error::new("the archive", "it is empty"))?, most)?;
        data = &unpacked;
    }
    let text = decoded(data)?;
    let mut xml = Xml::new(&text);
    let mut reader = Reader::default();
    let mut found = false;
    loop {
        match xml.next()? {
            Event::Start(tag) if tag.name == "amf" && !found => {
                found = true;
                let unit = xml.get(&tag, "unit")?;
                reader.unit = match unit.as_deref() {
                    None | Some("") => Unit::Millimeter,
                    Some(name) => Unit::named(name)
                        .ok_or_else(|| xml.error(tag.at, format!("the unit \"{name}\" is not known")))?,
                };
                reader.file(&mut xml)?;
            }
            Event::Start(tag) => return Err(xml.error(tag.at, format!("<{}> stands where <amf> should be", tag.name))),
            Event::Done if found => return reader.finish(),
            Event::Done => return Err(Error::new("the AMF file", "it is empty")),
            _ => {}
        }
    }
}

#[derive(Default)]
struct Reader {
    unit: Unit,
    model: Model,
    /// The looks of the materials by the numbers that the file gives them, also those that come later in it.
    materials: BTreeMap<String, usize>,
    /// The parts of each object.
    objects: BTreeMap<String, Vec<usize>>,
    groups: BTreeMap<String, Vec<(String, Matrix)>>,
    order: Vec<String>,
}

/// Values between tags, `<x>1.5</x>`, in millimetres or whatever they are.
fn value(xml: &mut Xml, tag: &Tag) -> Result<f64, Error> {
    let text = xml.text_inside()?;
    number(text.trim().as_bytes()).ok_or_else(|| xml.error(tag.at, format!("<{}> is no number", tag.name)))
}

/// `<metadata type="name">text</metadata>`
fn fact(xml: &mut Xml, tag: &Tag) -> Result<(String, String), Error> {
    let kind = xml.get(tag, "type")?.unwrap_or_default().into_owned();
    Ok((kind, xml.text_inside()?.trim().to_string()))
}

fn colour(xml: &mut Xml) -> Result<[f64; 4], Error> {
    let mut rgba = [0.0, 0.0, 0.0, 1.0];
    inside(xml, |xml, tag| {
        let Some(i) = ["r", "g", "b", "a"].iter().position(|name| *name == tag.name) else { return xml.skip() };
        let text = xml.text_inside()?;
        let formula = || xml.error(tag.at, "a colour that is a formula of the place is not read");
        rgba[i] = number(text.trim().as_bytes()).ok_or_else(formula)?.clamp(0.0, 1.0);
        Ok(())
    })?;
    Ok(rgba)
}

fn bytes(rgba: [f64; 4]) -> [u8; 4] {
    rgba.map(|part| (part * 255.0).round() as u8)
}

impl Reader {
    fn file(&mut self, xml: &mut Xml) -> Result<(), Error> {
        inside(xml, |xml, tag| match tag.name {
            "metadata" => {
                let (kind, text) = fact(xml, &tag)?;
                match kind.to_ascii_lowercase().as_str() {
                    "name" => self.model.name = text,
                    "cad" | "producer" => self.model.program = text,
                    _ => self.model.facts.push((kind, text)),
                }
                Ok(())
            }
            "material" => self.material(xml, &tag),
            "object" => self.object(xml, &tag),
            "constellation" => self.constellation(xml, &tag),
            "texture" => {
                self.model.leave_out("pictures on surfaces");
                xml.skip()
            }
            _ => xml.skip(),
        })
    }

    /// The number of the look for a material, which can be named before it comes.
    fn look(&mut self, id: String) -> usize {
        *self.materials.entry(id).or_insert_with_key(|id| {
            self.model.looks.push(Look::plain(&format!("material {id}"), [200, 200, 200, 255]));
            self.model.looks.len() - 1
        })
    }

    fn material(&mut self, xml: &mut Xml, tag: &Tag) -> Result<(), Error> {
        let id = xml.get(tag, "id")?.ok_or_else(|| xml.error(tag.at, "a material without a number"))?.into_owned();
        let number = self.look(id);
        inside(xml, |xml, tag| match tag.name {
            "metadata" => {
                let (kind, text) = fact(xml, &tag)?;
                if kind.eq_ignore_ascii_case("name") {
                    self.model.looks[number].color.name = text;
                }
                Ok(())
            }
            "color" => {
                let [r, g, b, a] = colour(xml)?;
                let color = &mut self.model.looks[number].color;
                (color.rgb, color.opacity) = ([r, g, b], a);
                Ok(())
            }
            "composite" => {
                self.model.leave_out("materials mixed from others");
                xml.skip()
            }
            _ => xml.skip(),
        })
    }

    fn object(&mut self, xml: &mut Xml, tag: &Tag) -> Result<(), Error> {
        let id = xml.get(tag, "id")?.ok_or_else(|| xml.error(tag.at, "an object without a number"))?.into_owned();
        if self.objects.contains_key(&id) {
            return Err(xml.error(tag.at, format!("two objects have the number {id}")));
        }
        let (at, mut name, mut whole) = (tag.at, String::new(), None);
        let mut points: Vec<Vec3> = Vec::new();
        let mut colours: Vec<Option<[u8; 4]>> = Vec::new();
        let mut volumes: Vec<Triangles> = Vec::new();
        inside(xml, |xml, tag| match tag.name {
            "metadata" => {
                let (kind, text) = fact(xml, &tag)?;
                if kind.eq_ignore_ascii_case("name") {
                    name = text;
                }
                Ok(())
            }
            "color" => {
                whole = Some(bytes(colour(xml)?));
                Ok(())
            }
            "mesh" => {
                if !volumes.is_empty() {
                    return Err(xml.error(tag.at, "an object with two meshes"));
                }
                inside(xml, |xml, tag| match tag.name {
                    "vertices" => inside(xml, |xml, tag| {
                        if tag.name != "vertex" {
                            // An edge between two points says how a triangle bends
                            self.model.leave_out("curved triangles, which count as flat");
                            return xml.skip();
                        }
                        self.vertex(xml, &tag, &mut points, &mut colours)
                    }),
                    "volume" => {
                        volumes.push(self.volume(xml, &tag)?);
                        Ok(())
                    }
                    _ => xml.skip(),
                })
            }
            _ => xml.skip(),
        })?;
        let mut parts = Vec::new();
        let several = volumes.len() > 1;
        for (i, mut part) in volumes.into_iter().enumerate() {
            if part.triangles.iter().flatten().any(|&corner| corner as usize >= points.len()) {
                return Err(xml.error(at, format!("a triangle of the object {id} names a point that is not there")));
            }
            if part.name.is_empty() {
                part.name = if several { format!("{name} {}", i + 1).trim().to_string() } else { name.clone() };
            }
            if part.look.is_none() {
                part.look = whole.map(|rgba| self.model.look_of(rgba));
            }
            if part.triangles.iter().flatten().any(|&corner| colours.get(corner as usize).is_some_and(Option::is_some))
            {
                let colour = |corner: u32| colours.get(corner as usize).copied().flatten().unwrap_or([255; 4]);
                part.colours = part.triangles.iter().map(|corners| corners.map(colour)).collect();
            }
            // Only the points that this volume names
            let mut numbers = vec![u32::MAX; points.len()];
            for corner in part.triangles.iter_mut().flatten() {
                let number = &mut numbers[*corner as usize];
                if *number == u32::MAX {
                    *number = part.points.len() as u32;
                    part.points.push(points[*corner as usize]);
                }
                *corner = *number;
            }
            let empty = crate::model::settled(&mut part);
            self.model.left_out_empty(empty);
            if !part.triangles.is_empty() {
                parts.push(self.model.parts.len());
                self.model.parts.push(part);
            }
        }
        self.objects.insert(id.clone(), parts);
        self.order.push(id);
        Ok(())
    }

    fn vertex(
        &mut self,
        xml: &mut Xml,
        tag: &Tag,
        points: &mut Vec<Vec3>,
        colours: &mut Vec<Option<[u8; 4]>>,
    ) -> Result<(), Error> {
        let (mut place, size) = ([None; 3], self.unit.size());
        inside(xml, |xml, tag| match tag.name {
            "coordinates" => inside(xml, |xml, tag| {
                let Some(i) = ["x", "y", "z"].iter().position(|name| *name == tag.name) else { return xml.skip() };
                place[i] = Some(value(xml, &tag)? * size);
                Ok(())
            }),
            "color" => {
                colours.resize(points.len(), None);
                colours.push(Some(bytes(colour(xml)?)));
                Ok(())
            }
            "normal" => {
                self.model.leave_out("curved triangles, which count as flat");
                xml.skip()
            }
            _ => xml.skip(),
        })?;
        let [Some(x), Some(y), Some(z)] = place else { return Err(xml.error(tag.at, "a point without x, y and z")) };
        let point = Vec3::new(x, y, z);
        if !point.is_finite() {
            return Err(xml.error(tag.at, "a point that is too far away"));
        }
        points.push(point);
        Ok(())
    }

    fn volume(&mut self, xml: &mut Xml, tag: &Tag) -> Result<Triangles, Error> {
        let mut part = Triangles::default();
        if let Some(id) = xml.get(tag, "materialid")? {
            part.look = Some(self.look(id.into_owned()));
        }
        inside(xml, |xml, tag| match tag.name {
            "metadata" => {
                let (kind, text) = fact(xml, &tag)?;
                if kind.eq_ignore_ascii_case("name") {
                    part.name = text;
                }
                Ok(())
            }
            "color" => {
                let rgba = bytes(colour(xml)?);
                part.look = Some(self.model.look_of(rgba));
                Ok(())
            }
            "triangle" => {
                let mut corners = [None; 3];
                let mut look = None;
                inside(xml, |xml, tag| match tag.name {
                    "v1" | "v2" | "v3" => {
                        let text = xml.text_inside()?;
                        let number = text::whole(text.trim().as_bytes()).and_then(|corner| u32::try_from(corner).ok());
                        let number =
                            number.ok_or_else(|| xml.error(tag.at, "a corner that is no number of a point"))?;
                        corners[usize::from(tag.name.as_bytes()[1] - b'1')] = Some(number);
                        Ok(())
                    }
                    "color" => {
                        let rgba = bytes(colour(xml)?);
                        look = Some(self.model.look_of(rgba) as u32);
                        Ok(())
                    }
                    "texmap" | "map" => {
                        self.model.leave_out("pictures on surfaces");
                        xml.skip()
                    }
                    _ => xml.skip(),
                })?;
                let [Some(a), Some(b), Some(c)] = corners else {
                    return Err(xml.error(tag.at, "a triangle without v1, v2 and v3"));
                };
                if look.is_some() {
                    part.looks.resize(part.triangles.len(), None);
                }
                part.triangles.push([a, b, c]);
                if look.is_some() || !part.looks.is_empty() {
                    part.looks.push(look);
                }
                Ok(())
            }
            _ => xml.skip(),
        })?;
        Ok(part)
    }

    fn constellation(&mut self, xml: &mut Xml, tag: &Tag) -> Result<(), Error> {
        let id = xml.get(tag, "id")?.ok_or_else(|| xml.error(tag.at, "a constellation without a number"))?.into_owned();
        let mut group = Vec::new();
        let size = self.unit.size();
        inside(xml, |xml, tag| {
            if tag.name != "instance" {
                return xml.skip();
            }
            let object = xml.get(&tag, "objectid")?;
            let object =
                object.ok_or_else(|| xml.error(tag.at, "a place without the number of its object"))?.into_owned();
            let (mut shift, mut turn) = ([0.0; 3], [0.0; 3]);
            inside(xml, |xml, tag| {
                let of = |names: [&str; 3]| names.iter().position(|name| *name == tag.name);
                if let Some(i) = of(["deltax", "deltay", "deltaz"]) {
                    shift[i] = value(xml, &tag)? * size;
                } else if let Some(i) = of(["rx", "ry", "rz"]) {
                    turn[i] = value(xml, &tag)?;
                } else {
                    xml.skip()?;
                }
                Ok(())
            })?;
            group.push((object, turned(turn, Vec3::new(shift[0], shift[1], shift[2]))));
            Ok(())
        })?;
        if self.groups.insert(id.clone(), group).is_some() || self.objects.contains_key(&id) {
            return Err(xml.error(tag.at, format!("two constellations have the number {id}")));
        }
        self.order.push(id);
        Ok(())
    }

    /// Puts everything in its place: first what no constellation names.
    fn finish(mut self) -> Result<Model, Error> {
        let named: BTreeSet<&String> = self.groups.values().flatten().map(|(id, _)| id).collect();
        let first: Vec<&String> = self.order.iter().filter(|id| !named.contains(id)).collect();
        // The last one is worked on first, so they lie the other way round
        let mut left: Vec<(&String, Matrix, usize)> = first.iter().rev().map(|id| (*id, Matrix::IDENTITY, 0)).collect();
        while let Some((id, place, depth)) = left.pop() {
            if let Some(parts) = self.objects.get(id) {
                for &part in parts {
                    let place = (place != Matrix::IDENTITY).then_some(place);
                    self.model.items.push(Placed { name: self.model.parts[part].name.clone(), part, place });
                }
            } else if let Some(group) = self.groups.get(id) {
                if depth > 100 {
                    return Err(Error::new(format!("constellation {id}"), "too many constellations in each other"));
                }
                left.extend(group.iter().rev().map(|(id, own)| (id, own.then(&place), depth + 1)));
            } else {
                return Err(Error::new(format!("object {id}"), "a constellation names it, and it is not there"));
            }
            if self.model.items.len() + left.len() > MOST_PLACES {
                return Err(Error::new("the AMF file", "its objects stand at more than a million places"));
            }
        }
        if self.model.items.is_empty() {
            return Err(Error::new("the AMF file", "it has no triangles"));
        }
        // Large numbers can make places without an end
        if !self.model.items.is_empty() {
            self.model.check()?;
        }
        Ok(self.model)
    }
}

/// The place for angles around x, then y, then z, in degrees.
fn turned(angles: [f64; 3], origin: Vec3) -> Matrix {
    let [(sx, cx), (sy, cy), (sz, cz)] = angles.map(|angle| {
        // Whole quarters without crumbs
        let quarters = angle / 90.0;
        match quarters.rem_euclid(4.0) {
            0.0 => (0.0, 1.0),
            1.0 => (1.0, 0.0),
            2.0 => (0.0, -1.0),
            3.0 => (-1.0, 0.0),
            _ => angle.to_radians().sin_cos(),
        }
    });
    let of = |x: Vec3, y: Vec3, z: Vec3| Matrix { x, y, z, origin: Vec3::ZERO };
    let around_x = of(Vec3::X, Vec3::new(0.0, cx, sx), Vec3::new(0.0, -sx, cx));
    let around_y = of(Vec3::new(cy, 0.0, -sy), Vec3::Y, Vec3::new(sy, 0.0, cy));
    let around_z = of(Vec3::new(cz, sz, 0.0), Vec3::new(-sz, cz, 0.0), Vec3::Z);
    Matrix { origin, ..around_x.then(&around_y).then(&around_z) }
}

/// The angles of `turned` for a place that only turns and moves; `None` for one that scales or mirrors.
fn angles(place: &Matrix) -> Option<[f64; 3]> {
    let Matrix { x, y, z, .. } = *place;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
    let is_turn = [x, y, z].iter().all(|axis| near(axis.length(), 1.0))
        && [x.dot(y), y.dot(z), z.dot(x)].iter().all(|&product| near(product, 0.0))
        && place.determinant() > 0.0;
    if !is_turn {
        return None;
    }
    // The first axis has -sin y as its height. Where it stands upright, x and z turn around the same line, so z rests
    let flat = x.x.hypot(x.y);
    let around_y = (-x.z).atan2(flat);
    let (around_x, around_z) = if flat > 1e-9 { (y.z.atan2(z.z), x.y.atan2(x.x)) } else { ((-z.y).atan2(y.y), 0.0) };
    Some([around_x, around_y, around_z].map(f64::to_degrees))
}

/// A file of a model, its lengths in `unit`: an object for each part, with a material for each look, and a constellation
/// with the places where some part does not stand once where it is. The format knows turns and moves only, so a part whose
/// place scales or mirrors it gets an object of its own.
///
/// `packed` makes a zip archive of it with one file, `NAME.amf`; the format allows both. Normals, pictures and lines are
/// left out. Points are written to a millionth of a millimetre.
pub fn write(model: &Model, unit: Unit, packed: bool) -> Result<Vec<u8>, Error> {
    model.check()?;
    let mut out = Vec::new();
    let mut line = |text: String| out.extend_from_slice(format!("{text}\n").as_bytes());
    line("<?xml version=\"1.0\" encoding=\"UTF-8\"?>".into());
    line(format!("<amf unit=\"{}\" version=\"1.1\">", unit.name()));
    let facts = [("name", model.name.as_str()), ("cad", &model.program)];
    let facts = facts.into_iter().chain(model.facts.iter().map(|(name, text)| (name.as_str(), text.as_str())));
    for (name, text) in facts.filter(|fact| !fact.1.is_empty()) {
        line(format!(" <metadata type=\"{}\">{}</metadata>", xml(name), xml(text)));
    }
    // 0 is the number of nothing in the format
    for (i, look) in model.looks.iter().enumerate() {
        let name = xml(&look.color.name);
        let Color { rgb: [r, g, b], opacity, .. } = &look.color;
        line(format!(" <material id=\"{}\"><metadata type=\"name\">{name}</metadata>", i + 1));
        line(format!("  <color><r>{r}</r><g>{g}</g><b>{b}</b><a>{opacity}</a></color></material>"));
    }
    // Every object with the place that its points go to at once
    let mut objects: Vec<(usize, &str, Matrix)> = Vec::new();
    let mut numbers: Vec<Option<usize>> = vec![None; model.parts.len()];
    let mut places: Vec<(usize, [f64; 3], Vec3)> = Vec::new();
    for item in &model.items {
        let place = item.place.unwrap_or(Matrix::IDENTITY);
        if let Some(angles) = angles(&place) {
            let number = *numbers[item.part].get_or_insert_with(|| {
                objects.push((item.part, &model.parts[item.part].name, Matrix::IDENTITY));
                objects.len()
            });
            places.push((number, angles, place.origin));
        } else {
            objects.push((item.part, &item.name, place));
            places.push((objects.len(), [0.0; 3], Vec3::ZERO));
        }
    }
    let colours: Vec<[u8; 4]> = model.looks.iter().map(Look::bytes).collect();
    for (i, (part, name, place)) in objects.iter().enumerate() {
        object(&mut out, i + 1, name, &model.parts[*part], place, unit, &colours);
    }
    let stand_still = |(i, place): (usize, &(usize, [f64; 3], Vec3))| *place == (i + 1, [0.0; 3], Vec3::ZERO);
    if !(places.len() == objects.len() && places.iter().enumerate().all(stand_still)) {
        out.extend_from_slice(format!(" <constellation id=\"{}\">\n", objects.len() + 1).as_bytes());
        for (number, angles, origin) in places {
            out.extend_from_slice(format!("  <instance objectid=\"{number}\">").as_bytes());
            let origin = origin / unit.size();
            for (name, value) in [("deltax", origin.x), ("deltay", origin.y), ("deltaz", origin.z)] {
                element(&mut out, name, value, unit.decimals());
            }
            for (name, value) in ["rx", "ry", "rz"].into_iter().zip(angles) {
                out.extend_from_slice(format!("<{name}>{}</{name}>", crate::json::number_text(value)).as_bytes());
            }
            out.extend_from_slice(b"</instance>\n");
        }
        out.extend_from_slice(b" </constellation>\n");
    }
    out.extend_from_slice(b"</amf>\n");
    if !packed {
        return Ok(out);
    }
    let name: String =
        model.name.chars().map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '_' }).collect();
    let name = if name.trim().is_empty() { "model".to_string() } else { name };
    zip::write(&[File { name: &format!("{}.amf", name.trim()), data: &out, compressed: true }])
}

fn element(out: &mut Vec<u8>, name: &str, value: f64, decimals: usize) {
    out.push(b'<');
    out.extend_from_slice(name.as_bytes());
    out.push(b'>');
    decimal(out, value, decimals);
    out.extend_from_slice(b"</");
    out.extend_from_slice(name.as_bytes());
    out.push(b'>');
}

fn colour_text([r, g, b, a]: [u8; 4]) -> String {
    let part = |byte: u8| f64::from(byte) / 255.0;
    format!("<color><r>{}</r><g>{}</g><b>{}</b><a>{}</a></color>", part(r), part(g), part(b), part(a))
}

fn object(
    out: &mut Vec<u8>,
    number: usize,
    name: &str,
    part: &Triangles,
    place: &Matrix,
    unit: Unit,
    colours: &[[u8; 4]],
) {
    out.extend_from_slice(
        format!(" <object id=\"{number}\"><metadata type=\"name\">{}</metadata>\n", xml(name)).as_bytes(),
    );
    out.extend_from_slice(b"  <mesh>\n   <vertices>\n");
    let own = part.point_colours();
    for (i, p) in part.points.iter().enumerate() {
        let p = place.point(*p) / unit.size();
        out.extend_from_slice(b"    <vertex><coordinates>");
        for (name, value) in [("x", p.x), ("y", p.y), ("z", p.z)] {
            element(out, name, value, unit.decimals());
        }
        out.extend_from_slice(b"</coordinates>");
        if let Some(own) = &own {
            out.extend_from_slice(colour_text(own[i]).as_bytes());
        }
        out.extend_from_slice(b"</vertex>\n");
    }
    out.extend_from_slice(b"   </vertices>\n");
    let material = part.look.map_or(String::new(), |look| format!(" materialid=\"{}\"", look + 1));
    out.extend_from_slice(format!("   <volume{material}>\n").as_bytes());
    let mirrored = place.determinant() < 0.0;
    for (i, corners) in part.triangles.iter().enumerate() {
        let [a, b, c] = *corners;
        out.extend_from_slice(b"    <triangle>");
        if let Some(Some(look)) = part.looks.get(i) {
            out.extend_from_slice(colour_text(colours[*look as usize]).as_bytes());
        }
        for (name, corner) in ["v1", "v2", "v3"].into_iter().zip(if mirrored { [a, c, b] } else { [a, b, c] }) {
            element(out, name, f64::from(corner), 0);
        }
        out.extend_from_slice(b"</triangle>\n");
    }
    out.extend_from_slice(b"   </volume>\n  </mesh>\n </object>\n");
}
