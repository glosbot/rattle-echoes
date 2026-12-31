// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One model file of a 3MF package, element by element.

use super::package::{
    Ball, Beam, Blend, Cap, Clip, Content, Group, Kind, Lattice, Package, Pick, Placed, Set, Slice, Stack, Thing, Tile,
    Use, Wrap,
};
use super::read::{Links, Named, plain};
use crate::text::{number, whole};
use crate::xml::{Event, Tag, Xml, inside};
use crate::{Error, Look, Unit};
use num::{Matrix, Vec2, Vec3};

pub(super) const CORE: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";
pub(super) const SETS: &str = "http://schemas.microsoft.com/3dmanufacturing/trianglesets/2021/07";
pub(super) const MATERIALS: &str = "http://schemas.microsoft.com/3dmanufacturing/material/2015/02";
pub(super) const PRODUCTION: &str = "http://schemas.microsoft.com/3dmanufacturing/production/2015/06";
pub(super) const SLICES: &str = "http://schemas.microsoft.com/3dmanufacturing/slice/2015/07";
pub(super) const BEAMS: &str = "http://schemas.microsoft.com/3dmanufacturing/beamlattice/2017/02";
pub(super) const BALLS: &str = "http://schemas.microsoft.com/3dmanufacturing/beamlattice/balls/2020/07";
const KNOWN: [&str; 7] = [CORE, SETS, MATERIALS, PRODUCTION, SLICES, BEAMS, BALLS];

/// Reads a model file with the number `file` into the package. Numbers that name other things are those of `links`.
pub(super) fn file(text: &str, file: usize, package: &mut Package, links: &mut Links) -> Result<(), Error> {
    let mut xml = Xml::new(text);
    let tag = loop {
        match xml.next()? {
            Event::Start(tag) => break tag,
            Event::Done => return Err(Error::new("the text", "it is empty")),
            _ => {}
        }
    };
    if tag.name != "model" {
        return Err(xml.error(tag.at, format!("<{}> stands where <model> should be", tag.name)));
    }
    if let Some(needed) = xml.get(&tag, "requiredextensions")? {
        for short in needed.split_whitespace() {
            let space = xml.space(short).unwrap_or(short);
            if !KNOWN.contains(&space) {
                return Err(xml.error(tag.at, format!("the file needs an extension that is not read: {space}")));
            }
        }
    }
    let unit = match xml.get(&tag, "unit")?.as_deref() {
        None => Unit::Millimeter,
        Some(name) => {
            Unit::named(name).ok_or_else(|| xml.error(tag.at, format!("the unit \"{name}\" is not known")))?
        }
    };
    if file == 0 {
        package.unit = unit;
    }
    let path = (file > 0).then(|| links.files[file].clone());
    let mut reader = Reader { size: unit.size(), file, path, package, links };
    inside(&mut xml, |xml, tag| match tag.name {
        "metadata" if file == 0 => {
            let name = reader.text(xml, &tag, "name")?;
            let text = xml.text_inside()?.trim().to_string();
            reader.package.facts.push((name, text));
            Ok(())
        }
        "resources" => inside(xml, |xml, tag| reader.resource(xml, &tag)),
        // What a further file wants to make by itself does not count
        "build" if file == 0 => inside(xml, |xml, tag| match tag.name {
            "item" => reader.item(xml, &tag),
            _ => reader.other(xml, &tag),
        }),
        "metadata" | "build" => xml.skip(),
        _ => reader.other(xml, &tag),
    })?;
    while xml.next()? != Event::Done {}
    Ok(())
}

struct Reader<'a> {
    /// The unit of this file in millimetres.
    size: f64,
    file: usize,
    path: Option<String>,
    package: &'a mut Package,
    links: &'a mut Links,
}

/// The values that a tag has to have, and those that it can have.
fn real(xml: &Xml, tag: &Tag, name: &str) -> Result<Option<f64>, Error> {
    let Some(text) = xml.get(tag, name)? else { return Ok(None) };
    let wrong = || xml.error(tag.at, format!("{name} of <{}> is no number", tag.name));
    number(text.trim().as_bytes()).map(Some).ok_or_else(wrong)
}

fn must<T>(xml: &Xml, tag: &Tag, name: &str, value: Option<T>) -> Result<T, Error> {
    value.ok_or_else(|| xml.error(tag.at, format!("<{}> without {name}", tag.name)))
}

/// A whole number that is below 2^31, as the format has them.
fn index(xml: &Xml, tag: &Tag, name: &str, value: &str) -> Result<u32, Error> {
    let value = whole(value.trim().as_bytes()).and_then(|value| u32::try_from(value).ok());
    value
        .filter(|&value| value < 1 << 31)
        .ok_or_else(|| xml.error(tag.at, format!("{name} of <{}> is no whole number", tag.name)))
}

fn may(xml: &Xml, tag: &Tag, name: &str) -> Result<Option<u32>, Error> {
    xml.get(tag, name)?.map(|value| index(xml, tag, name, &value)).transpose()
}

fn id(xml: &Xml, tag: &Tag, name: &str) -> Result<u32, Error> {
    let value = may(xml, tag, name)?;
    must(xml, tag, name, value)
}

fn list<T>(xml: &Xml, tag: &Tag, name: &str, each: impl Fn(&[u8]) -> Option<T>) -> Result<Vec<T>, Error> {
    let text = xml.get(tag, name)?;
    let text = must(xml, tag, name, text)?;
    let wrong = || xml.error(tag.at, format!("{name} of <{}> is no list of numbers", tag.name));
    text.split_whitespace().map(|word| each(word.as_bytes()).ok_or_else(wrong)).collect()
}

/// "#RRGGBB" or "#RRGGBBAA".
fn colour(xml: &Xml, tag: &Tag, name: &str) -> Result<[u8; 4], Error> {
    let text = xml.get(tag, name)?;
    let text = must(xml, tag, name, text)?;
    let digits = text.trim().strip_prefix('#').filter(|digits| digits.is_ascii() && [6, 8].contains(&digits.len()));
    let value = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok().map(|value| (value, digits.len())));
    match value {
        Some((value, 6)) => Ok((value << 8 | 255).to_be_bytes()),
        Some((value, _)) => Ok(value.to_be_bytes()),
        None => Err(xml.error(tag.at, format!("\"{text}\" is no colour"))),
    }
}

impl Reader<'_> {
    fn text(&self, xml: &Xml, tag: &Tag, name: &str) -> Result<String, Error> {
        Ok(xml.get(tag, name)?.unwrap_or_default().into_owned())
    }

    /// An element that is not read.
    fn other(&mut self, xml: &mut Xml, tag: &Tag) -> Result<(), Error> {
        let what = format!("<{}>", tag.name);
        if !self.package.left_out.contains(&what) {
            self.package.left_out.push(what);
        }
        xml.skip()
    }

    fn name(&mut self, xml: &Xml, tag: &Tag, what: Named) -> Result<(), Error> {
        let id = id(xml, tag, "id")?;
        if self.links.name(self.file, id, what) {
            return Ok(());
        }
        Err(xml.error(tag.at, format!("the number {id} is there twice")))
    }

    fn uuid(&self, xml: &Xml, tag: &Tag) -> Result<Option<String>, Error> {
        Ok(xml.get_in(tag, PRODUCTION, "UUID")?.map(|id| id.into_owned()))
    }

    /// The object that a tag names, which can be in another file.
    fn object_in(&mut self, xml: &Xml, tag: &Tag, name: &str) -> Result<usize, Error> {
        let id = id(xml, tag, name)?;
        let mut file = self.file;
        if let Some(path) = xml.get_in(tag, PRODUCTION, "path")? {
            if self.file > 0 {
                return Err(xml.error(tag.at, "only the main file can name objects of other files"));
            }
            file = self.links.file(&plain(&path));
        }
        Ok(self.links.to(file, id))
    }

    fn place(&self, xml: &Xml, tag: &Tag) -> Result<Option<Matrix>, Error> {
        if xml.get(tag, "transform")?.is_none() {
            return Ok(None);
        }
        let numbers = list(xml, tag, "transform", number)?;
        let [a, b, c, d, e, f, g, h, i, x, y, z] = numbers[..] else {
            return Err(xml.error(tag.at, "a place has twelve numbers"));
        };
        let origin = Vec3::new(x, y, z) * self.size;
        let place = Matrix { x: Vec3::new(a, b, c), y: Vec3::new(d, e, f), z: Vec3::new(g, h, i), origin };
        if place.determinant() == 0.0 {
            return Err(xml.error(tag.at, "a place that makes the object flat"));
        }
        Ok(Some(place))
    }

    fn item(&mut self, xml: &mut Xml, tag: &Tag) -> Result<(), Error> {
        let object = self.object_in(xml, tag, "objectid")?;
        let number = self.text(xml, tag, "partnumber")?;
        let item = Placed { object, place: self.place(xml, tag)?, number, id: self.uuid(xml, tag)? };
        self.package.items.push(item);
        xml.skip()
    }

    fn resource(&mut self, xml: &mut Xml, tag: &Tag) -> Result<(), Error> {
        let group = Named::Group(self.package.groups.len());
        match tag.name {
            "object" => return self.object(xml, tag),
            "slicestack" => return self.stack(xml, tag),
            "basematerials" => {
                self.name(xml, tag, group)?;
                if let Some(list) = may(xml, tag, "displaypropertiesid")? {
                    self.links.shiny.push((self.package.groups.len(), (self.file, list)));
                }
                let mut looks = Vec::new();
                inside(xml, |xml, tag| {
                    if tag.name == "base" {
                        let name = xml.get(&tag, "name")?.unwrap_or_default();
                        looks.push(Look::plain(&name, colour(xml, &tag, "displaycolor")?));
                    }
                    xml.skip()
                })?;
                self.package.groups.push(Group::Base(looks));
            }
            "colorgroup" => {
                self.name(xml, tag, group)?;
                let mut colours = Vec::new();
                inside(xml, |xml, tag| {
                    if tag.name == "color" {
                        colours.push(colour(xml, &tag, "color")?);
                    }
                    xml.skip()
                })?;
                self.package.groups.push(Group::Colours(colours));
            }
            "texture2dgroup" => {
                self.name(xml, tag, group)?;
                let picture = self.links.to(self.file, id(xml, tag, "texid")?);
                let mut places = Vec::new();
                inside(xml, |xml, tag| {
                    if tag.name == "tex2coord" {
                        let (u, v) = (real(xml, &tag, "u")?, real(xml, &tag, "v")?);
                        places.push([must(xml, &tag, "u", u)?, must(xml, &tag, "v", v)?]);
                    }
                    xml.skip()
                })?;
                self.package.groups.push(Group::Places { picture, places });
            }
            "compositematerials" => {
                self.name(xml, tag, group)?;
                let base = self.links.to(self.file, id(xml, tag, "matid")?);
                let materials = list(xml, tag, "matindices", whole)?;
                let mut parts = Vec::new();
                inside(xml, |xml, tag| {
                    if tag.name == "composite" {
                        parts.push(list(xml, &tag, "values", number)?);
                    }
                    xml.skip()
                })?;
                self.package.groups.push(Group::Mixed { base, materials, parts });
            }
            "multiproperties" => {
                self.name(xml, tag, group)?;
                let ids = list(xml, tag, "pids", |word| whole(word).and_then(|id| u32::try_from(id).ok()))?;
                let layers: Vec<usize> = ids.into_iter().map(|id| self.links.to(self.file, id)).collect();
                let methods = self.text(xml, tag, "blendmethods")?;
                let mut blends: Vec<Blend> = methods
                    .split_whitespace()
                    .map(|name| if name == "multiply" { Blend::Multiply } else { Blend::Mix })
                    .collect();
                blends.resize(layers.len().saturating_sub(1), Blend::Mix);
                let mut picks = Vec::new();
                inside(xml, |xml, tag| {
                    if tag.name == "multi" {
                        picks.push(list(xml, &tag, "pindices", whole)?);
                    }
                    xml.skip()
                })?;
                self.package.groups.push(Group::Several { layers, blends, picks });
            }
            "texture2d" => {
                self.name(xml, tag, Named::Picture(self.package.pictures.len()))?;
                let path = xml.get(tag, "path")?;
                let name = plain(&must(xml, tag, "path", path)?);
                let tile = |name: &str| -> Result<Tile, Error> {
                    Ok(match xml.get(tag, name)?.as_deref() {
                        Some("mirror") => Tile::Mirror,
                        Some("clamp") => Tile::Clamp,
                        Some("none") => Tile::None,
                        _ => Tile::Wrap,
                    })
                };
                let tiles = [tile("tilestyleu")?, tile("tilestylev")?];
                self.package.pictures.push(Wrap { name, data: Vec::new(), tiles });
                return xml.skip();
            }
            "pbmetallicdisplayproperties" => {
                let list = id(xml, tag, "id")?;
                let mut shine = Vec::new();
                inside(xml, |xml, tag| {
                    if tag.name == "pbmetallic" {
                        let metalness = real(xml, &tag, "metallicness")?.unwrap_or(0.0);
                        shine.push((metalness, real(xml, &tag, "roughness")?.unwrap_or(1.0)));
                    }
                    xml.skip()
                })?;
                self.links.shine.insert((self.file, list), shine);
            }
            _ => return self.other(xml, tag),
        }
        Ok(())
    }

    fn object(&mut self, xml: &mut Xml, tag: &Tag) -> Result<(), Error> {
        let kind = match xml.get(tag, "type")?.as_deref() {
            None | Some("model") => Kind::Model,
            Some("support") => Kind::Support,
            Some("solidsupport") => Kind::SolidSupport,
            Some("surface") => Kind::Surface,
            Some("other") => Kind::Other,
            Some(kind) => return Err(xml.error(tag.at, format!("the type \"{kind}\" of an object is not known"))),
        };
        let own = id(xml, tag, "id")?;
        let name = match self.text(xml, tag, "name")? {
            name if name.is_empty() => format!("object {own}"),
            name => name,
        };
        let pick = match (may(xml, tag, "pid")?, may(xml, tag, "pindex")?) {
            (Some(list), entry) => Some(self.pick(list, [entry.unwrap_or(0); 3])),
            _ => None,
        };
        let stack = xml.get_in(tag, SLICES, "slicestackid")?;
        let stack = stack.map(|stack| index(xml, tag, "slicestackid", &stack)).transpose()?;
        let stack = stack.map(|stack| self.links.to(self.file, stack));
        let mut thing = Thing {
            name,
            number: self.text(xml, tag, "partnumber")?,
            kind,
            pick,
            content: Content::Parts(Vec::new()),
            id: self.uuid(xml, tag)?,
            file: self.path.clone(),
            stack,
            rough: xml.get_in(tag, SLICES, "meshresolution")?.as_deref() == Some("lowres"),
        };
        let mut found = false;
        inside(xml, |xml, tag| {
            match tag.name {
                "mesh" | "components" if found => {
                    return Err(xml.error(tag.at, "an object has one <mesh> or <components>, not both"));
                }
                "mesh" => thing.content = self.mesh(xml)?,
                "components" => {
                    let mut parts = Vec::new();
                    inside(xml, |xml, tag| {
                        if tag.name != "component" {
                            return self.other(xml, &tag);
                        }
                        let object = self.object_in(xml, &tag, "objectid")?;
                        parts.push(Use { object, place: self.place(xml, &tag)?, id: self.uuid(xml, &tag)? });
                        xml.skip()
                    })?;
                    thing.content = Content::Parts(parts);
                }
                "metadatagroup" => return xml.skip(),
                _ => return self.other(xml, &tag),
            }
            found = true;
            Ok(())
        })?;
        if !found {
            return Err(xml.error(tag.at, "an object without <mesh> and <components>"));
        }
        self.name(xml, tag, Named::Object(self.package.objects.len()))?;
        self.package.objects.push(thing);
        Ok(())
    }

    fn pick(&mut self, list: u32, entries: [u32; 3]) -> Pick {
        Pick { group: self.links.to(self.file, list), entries: entries.map(|entry| entry as usize) }
    }

    fn mesh(&mut self, xml: &mut Xml) -> Result<Content, Error> {
        let (mut points, mut triangles, mut picks) = (Vec::new(), Vec::new(), Vec::new());
        let (mut sets, mut lattice) = (Vec::new(), None);
        // The link to the last list, because most triangles have the same one as their neighbour
        let mut last = (u32::MAX, 0);
        inside(xml, |xml, tag| match tag.name {
            "vertices" => inside(xml, |xml, tag| {
                if tag.name != "vertex" {
                    return self.other(xml, &tag);
                }
                let mut place = [None; 3];
                for pair in xml.pairs(&tag) {
                    let (name, value) = pair?;
                    let Some(axis) = ["x", "y", "z"].iter().position(|axis| *axis == name) else { continue };
                    let value = number(value.trim().as_bytes());
                    place[axis] = Some(value.ok_or_else(|| xml.error(tag.at, format!("{name} is no number")))?);
                }
                let [Some(x), Some(y), Some(z)] = place else {
                    return Err(xml.error(tag.at, "a point without x, y and z"));
                };
                points.push(Vec3::new(x, y, z) * self.size);
                xml.skip()
            }),
            "triangles" => inside(xml, |xml, tag| {
                if tag.name != "triangle" {
                    return self.other(xml, &tag);
                }
                let mut corners = [None; 3];
                let mut entries = [None; 3];
                let mut list = None;
                for pair in xml.pairs(&tag) {
                    let (name, value) = pair?;
                    let field = match name {
                        "v1" => &mut corners[0],
                        "v2" => &mut corners[1],
                        "v3" => &mut corners[2],
                        "p1" => &mut entries[0],
                        "p2" => &mut entries[1],
                        "p3" => &mut entries[2],
                        "pid" => &mut list,
                        _ => continue,
                    };
                    *field = Some(index(xml, &tag, name, value)?);
                }
                let [Some(a), Some(b), Some(c)] = corners else {
                    return Err(xml.error(tag.at, "a triangle without v1, v2 and v3"));
                };
                if let Some(corner) = [a, b, c].into_iter().find(|&corner| corner as usize >= points.len()) {
                    return Err(xml.error(tag.at, format!("there is no point {corner}")));
                }
                // Entries without a list mean nothing: the object says what the triangle looks like
                let pick = entries[0].map(|first| {
                    let entries = [first, entries[1].unwrap_or(first), entries[2].unwrap_or(first)];
                    (list, entries.map(|entry| entry as usize))
                });
                if let (Some((Some(list), _)), true) = (pick, list != Some(last.0)) {
                    last = (list, self.links.to(self.file, list));
                }
                let pick = pick.and_then(|(list, entries)| list.map(|_| Pick { group: last.1, entries }));
                if pick.is_some() && picks.is_empty() {
                    picks.resize(triangles.len(), None);
                }
                if pick.is_some() || !picks.is_empty() {
                    picks.push(pick);
                }
                triangles.push([a, b, c]);
                xml.skip()
            }),
            "trianglesets" => inside(xml, |xml, tag| {
                if tag.name != "triangleset" {
                    return self.other(xml, &tag);
                }
                sets.push(self.set(xml, &tag, triangles.len())?);
                Ok(())
            }),
            "beamlattice" => {
                lattice = Some(Box::new(self.lattice(xml, &tag)?));
                Ok(())
            }
            _ => self.other(xml, &tag),
        })?;
        Ok(Content::Mesh { points, triangles, picks, sets, lattice })
    }

    /// A set of triangles or beams; `most` is how many there are, so that a range cannot fill the memory.
    fn set(&mut self, xml: &mut Xml, tag: &Tag, most: usize) -> Result<Set, Error> {
        let mut set =
            Set { name: self.text(xml, tag, "name")?, key: self.text(xml, tag, "identifier")?, ..Set::default() };
        inside(xml, |xml, tag| {
            match tag.name {
                "ref" => set.members.push(id(xml, &tag, "index")? as usize),
                "ballref" => set.balls.push(id(xml, &tag, "index")? as usize),
                "refrange" => {
                    let (first, last) = (id(xml, &tag, "startindex")? as usize, id(xml, &tag, "endindex")? as usize);
                    if last >= most || set.members.len() > 2 * most {
                        return Err(xml.error(tag.at, "a set names a triangle that is not there"));
                    }
                    set.members.extend(first..=last);
                }
                _ => return self.other(xml, &tag),
            }
            xml.skip()
        })?;
        Ok(set)
    }

    fn cap(&self, xml: &Xml, tag: &Tag, name: &str, otherwise: Cap) -> Result<Cap, Error> {
        match xml.get(tag, name)?.as_deref() {
            None => Ok(otherwise),
            Some("sphere") => Ok(Cap::Ball),
            Some("hemisphere") => Ok(Cap::Half),
            Some("butt") => Ok(Cap::Flat),
            Some(cap) => Err(xml.error(tag.at, format!("the end \"{cap}\" of a beam is not known"))),
        }
    }

    fn lattice(&mut self, xml: &mut Xml, tag: &Tag) -> Result<Lattice, Error> {
        let radius = real(xml, tag, "radius")?;
        let cap = self.cap(xml, tag, "cap", Cap::Ball)?;
        let mode = |name: &str| xml.get(tag, name).map(|mode| mode.filter(|mode| mode != "none"));
        let clip = match (mode("clippingmode")?.as_deref(), may(xml, tag, "clippingmesh")?) {
            (Some("inside"), Some(other)) => Some(Clip::Inside(self.links.to(self.file, other))),
            (Some("outside"), Some(other)) => Some(Clip::Outside(self.links.to(self.file, other))),
            (Some(mode), _) => {
                return Err(xml.error(tag.at, format!("the cut \"{mode}\" of a lattice without its object")));
            }
            (None, _) => None,
        };
        let ball_mode = xml.get_in(tag, BALLS, "ballmode")?.or(xml.get(tag, "ballmode")?).unwrap_or_default();
        let ball = xml.get_in(tag, BALLS, "ballradius")?.or(xml.get(tag, "ballradius")?);
        let ball = ball.map(|text| {
            number(text.trim().as_bytes()).ok_or_else(|| xml.error(tag.at, "ballradius of <beamlattice> is no number"))
        });
        let ball = ball.transpose()?;
        let shown = may(xml, tag, "representationmesh")?;
        let list = may(xml, tag, "pid")?;
        let mut lattice = Lattice {
            shortest: real(xml, tag, "minlength")?.unwrap_or(0.0) * self.size,
            clip,
            shown: shown.map(|shown| self.links.to(self.file, shown)),
            pick: match (list, may(xml, tag, "pindex")?) {
                (Some(list), entry) => Some(self.pick(list, [entry.unwrap_or(0); 3])),
                _ => None,
            },
            ..Lattice::default()
        };
        inside(xml, |xml, tag| match tag.name {
            "beams" => inside(xml, |xml, tag| {
                if tag.name != "beam" {
                    return self.other(xml, &tag);
                }
                let first = real(xml, &tag, "r1")?.or(radius);
                let first = must(xml, &tag, "a radius", first)?;
                let second = real(xml, &tag, "r2")?.unwrap_or(first);
                let own = may(xml, &tag, "p1")?;
                let last = may(xml, &tag, "p2")?;
                let pick = match (may(xml, &tag, "pid")?.or(list), own) {
                    (Some(list), Some(first)) => Some(self.pick(list, [first, last.unwrap_or(first), first])),
                    _ => None,
                };
                lattice.beams.push(Beam {
                    ends: [id(xml, &tag, "v1")?, id(xml, &tag, "v2")?],
                    radii: [first * self.size, second * self.size],
                    caps: [self.cap(xml, &tag, "cap1", cap)?, self.cap(xml, &tag, "cap2", cap)?],
                    pick,
                });
                xml.skip()
            }),
            "balls" => inside(xml, |xml, tag| {
                if tag.name != "ball" {
                    return self.other(xml, &tag);
                }
                let radius = real(xml, &tag, "r")?.or(ball);
                let radius = must(xml, &tag, "a radius", radius)? * self.size;
                let pick = match (may(xml, &tag, "pid")?.or(list), may(xml, &tag, "p")?) {
                    (Some(list), Some(entry)) => Some(self.pick(list, [entry; 3])),
                    _ => None,
                };
                lattice.balls.push(Ball { point: id(xml, &tag, "vindex")?, radius, pick });
                xml.skip()
            }),
            "beamsets" => inside(xml, |xml, tag| {
                if tag.name != "beamset" {
                    return self.other(xml, &tag);
                }
                lattice.sets.push(self.set(xml, &tag, lattice.beams.len())?);
                Ok(())
            }),
            _ => self.other(xml, &tag),
        })?;
        if ball_mode == "all" {
            // Every end of a beam without a ball of its own gets one
            let radius = must(xml, tag, "ballradius", ball)? * self.size;
            let mut has: Vec<u32> = lattice.balls.iter().map(|ball| ball.point).collect();
            has.sort_unstable();
            let mut ends: Vec<u32> = lattice.beams.iter().flat_map(|beam| beam.ends).collect();
            ends.sort_unstable();
            ends.dedup();
            let more = ends.into_iter().filter(|end| has.binary_search(end).is_err());
            lattice.balls.extend(more.map(|point| Ball { point, radius, pick: None }));
        }
        Ok(lattice)
    }

    fn stack(&mut self, xml: &mut Xml, tag: &Tag) -> Result<(), Error> {
        let bottom = real(xml, tag, "zbottom")?.unwrap_or(0.0) * self.size;
        let mut stack = Stack { bottom, file: self.path.clone(), ..Stack::default() };
        inside(xml, |xml, tag| match tag.name {
            "slice" => {
                let top = real(xml, &tag, "ztop")?;
                let top = must(xml, &tag, "ztop", top)? * self.size;
                stack.slices.push(Slice { top, outlines: self.outlines(xml)? });
                Ok(())
            }
            "sliceref" => {
                let other = id(xml, &tag, "slicestackid")?;
                let path = xml.get(&tag, "slicepath")?;
                let file = path.map_or(self.file, |path| self.links.file(&plain(&path)));
                stack.others.push(self.links.to(file, other));
                xml.skip()
            }
            _ => self.other(xml, &tag),
        })?;
        self.name(xml, tag, Named::Stack(self.package.stacks.len()))?;
        self.package.stacks.push(stack);
        Ok(())
    }

    fn outlines(&mut self, xml: &mut Xml) -> Result<Vec<Vec<Vec2>>, Error> {
        let mut points: Vec<Vec2> = Vec::new();
        let mut outlines = Vec::new();
        inside(xml, |xml, tag| match tag.name {
            "vertices" => inside(xml, |xml, tag| {
                if tag.name == "vertex" {
                    let (x, y) = (real(xml, &tag, "x")?, real(xml, &tag, "y")?);
                    points.push(Vec2::new(must(xml, &tag, "x", x)?, must(xml, &tag, "y", y)?) * self.size);
                }
                xml.skip()
            }),
            "polygon" => {
                let point = |xml: &Xml, tag: &Tag, name: &str| {
                    let number = id(xml, tag, name)?;
                    let missing = || xml.error(tag.at, format!("there is no point {number}"));
                    points.get(number as usize).copied().ok_or_else(missing)
                };
                let mut outline = vec![point(xml, &tag, "startv")?];
                inside(xml, |xml, tag| {
                    if tag.name == "segment" {
                        outline.push(point(xml, &tag, "v2")?);
                    }
                    xml.skip()
                })?;
                outlines.push(outline);
                Ok(())
            }
            _ => self.other(xml, &tag),
        })?;
        Ok(outlines)
    }
}
