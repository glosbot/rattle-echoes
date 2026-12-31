// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads a 3MF package and holds it against the published 3MF Core Specification 1.x and the Materials and Properties
//! Extension, written from memory of their text (the network here does not reach 3mf.io). The section numbers in the
//! comments are those that I remember and may be off; the names of the sections are right.

use crate::xml::{self, Element};
use crate::zip_reader;
use std::collections::{BTreeMap, BTreeSet};

const CORE: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";
const MATERIAL: &str = "http://schemas.microsoft.com/3dmanufacturing/material/2015/02";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const MODEL_TYPE: &str = "application/vnd.ms-package.3dmanufacturing-3dmodel+xml";
const RELS_TYPE: &str = "application/vnd.openxmlformats-package.relationships+xml";
const MODEL_LINK: &str = "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel";
/// The metadata names of the core specification that need no namespace (section on Metadata, 3.4).
const WELL_KNOWN: [&str; 9] = [
    "Title",
    "Designer",
    "Description",
    "Copyright",
    "LicenseTerms",
    "Rating",
    "CreationDate",
    "ModificationDate",
    "Application",
];

/// A property: a base material or a colour of a colour group.
#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub name: String,
    /// Red, green, blue and alpha, 0 to 255.
    pub color: [u8; 4],
}

#[derive(Clone, Debug)]
pub struct Triangle {
    pub corners: [usize; 3],
    /// Its own look, where the triangle says one (group, index).
    pub own: Option<(u32, usize)>,
}

#[derive(Debug)]
pub struct Object {
    pub id: u32,
    pub kind: String,
    pub name: String,
    pub default: Option<(u32, usize)>,
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<Triangle>,
    pub components: Vec<(u32, [f64; 12])>,
}

#[derive(Debug)]
pub struct Package {
    pub metadata: BTreeMap<String, String>,
    pub groups: BTreeMap<u32, Vec<Property>>,
    pub objects: Vec<Object>,
    pub build: Vec<(u32, [f64; 12])>,
}

/// A triangle where the build puts it, with the look that it has there.
pub struct Placed {
    pub corners: [[f64; 3]; 3],
    pub look: Option<Property>,
}

const IDENTITY: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];

type Result<T> = std::result::Result<T, String>;

/// Whether the element has this namespace and name, and only these attributes (the schema allows no other).
fn expect(e: &Element, space: &str, name: &str, allowed: &[&str]) -> Result<()> {
    if e.space != space || e.name != name {
        return Err(format!("schema: {} where {name} should be", e.name));
    }
    if let Some(key) = e.attributes.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("schema: {name} has the attribute {key}"));
    }
    Ok(())
}

fn want<'a>(e: &'a Element, key: &str) -> Result<&'a str> {
    e.attributes.get(key).map(String::as_str).ok_or_else(|| format!("schema: {} has no {key}", e.name))
}

/// ST_Number: a decimal number, no inf, no nan, no blanks.
fn number(text: &str) -> Result<f64> {
    let allowed = text.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c));
    match text.parse::<f64>() {
        Ok(x) if allowed && x.is_finite() && !text.ends_with('.') => Ok(x),
        _ => Err(format!("number: {text} is not a number")),
    }
}

/// ST_ResourceID and ST_ResourceIndex.
fn whole(text: &str) -> Result<u32> {
    let digits = !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    match text.parse::<u32>() {
        Ok(x) if digits && x < 1 << 31 => Ok(x),
        _ => Err(format!("number: {text} is not a whole number")),
    }
}

/// ST_Matrix3D: twelve numbers; the first three rows are the images of the axes, the last one is the move. The
/// determinant has to be positive (section on 3D Matrices, 3.3).
fn matrix(e: &Element) -> Result<[f64; 12]> {
    let Some(text) = e.attributes.get("transform") else { return Ok(IDENTITY) };
    let values: Vec<f64> = text.split(' ').map(number).collect::<Result<_>>()?;
    let m: [f64; 12] = values.try_into().map_err(|_| "transform: not 12 numbers".to_string())?;
    let det =
        m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) + m[2] * (m[3] * m[7] - m[4] * m[6]);
    if det > 0.0 { Ok(m) } else { Err("transform: the determinant is not positive".into()) }
}

fn color(text: &str) -> Result<[u8; 4]> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6 || h.len() == 8);
    let hex = hex.filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()));
    let hex = hex.ok_or_else(|| format!("color: {text} is not #RRGGBB or #RRGGBBAA"))?;
    let mut out = [255; 4];
    for (i, part) in out.iter_mut().enumerate().take(hex.len() / 2) {
        *part = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// The package: the content types (OPC, section on Parts and Relationships, 2), the root relationship that names the
/// model part, and the model.
pub fn read(data: &[u8]) -> Result<Package> {
    let files: BTreeMap<String, Vec<u8>> = zip_reader::read(data)?.into_iter().collect();
    let part = |name: &str| files.get(name).ok_or_else(|| format!("package: {name} is missing"));
    let types = xml::read(part("[Content_Types].xml")?)?;
    expect(&types, TYPES, "Types", &[])?;
    let mut extensions = BTreeMap::new();
    for e in &types.children {
        expect(e, TYPES, "Default", &["Extension", "ContentType"])?;
        if extensions.insert(want(e, "Extension")?.to_string(), want(e, "ContentType")?.to_string()).is_some() {
            return Err("package: an extension twice".into());
        }
    }
    let links = xml::read(part("_rels/.rels")?)?;
    expect(&links, RELATIONSHIPS, "Relationships", &[])?;
    if extensions.get("rels").map(String::as_str) != Some(RELS_TYPE) {
        return Err("package: no content type for relationships".into());
    }
    let mut target = None;
    let mut ids = BTreeSet::new();
    for e in &links.children {
        expect(e, RELATIONSHIPS, "Relationship", &["Target", "Id", "Type"])?;
        if !ids.insert(want(e, "Id")?) {
            return Err("package: a relationship id twice".into());
        }
        if want(e, "Type")? == MODEL_LINK && target.replace(want(e, "Target")?).is_some() {
            return Err("package: two model parts".into());
        }
    }
    let target = target.and_then(|t| t.strip_prefix('/')).ok_or("package: no model part named from the root")?;
    if target.rsplit('.').next().and_then(|x| extensions.get(x)).map(String::as_str) != Some(MODEL_TYPE) {
        return Err("package: the model part has not the content type of a model".into());
    }
    model(&xml::read(part(target)?)?)
}

/// The model element (section on the 3D Model, 3).
fn model(root: &Element) -> Result<Package> {
    expect(root, CORE, "model", &["unit", "xml:lang", "requiredextensions"])?;
    if want(root, "unit")? != "millimeter" {
        return Err("unit: the lengths of the kernel are millimetres".into());
    }
    if root.attributes.get("requiredextensions").is_some() {
        return Err("model: an extension is required".into());
    }
    let mut package =
        Package { metadata: BTreeMap::new(), groups: BTreeMap::new(), objects: Vec::new(), build: Vec::new() };
    // metadata*, then resources, then build (the order of the schema).
    let mut stage = 0;
    for e in &root.children {
        match (e.name.as_str(), stage) {
            ("metadata", 0) => {
                expect(e, CORE, "metadata", &["name", "preserve", "type"])?;
                let name = want(e, "name")?;
                if !WELL_KNOWN.contains(&name) && !name.contains(':') {
                    return Err(format!("metadata: {name} is not a well known name and has no namespace"));
                }
                if package.metadata.insert(name.to_string(), e.text.clone()).is_some() {
                    return Err(format!("metadata: {name} twice"));
                }
            }
            ("resources", 0) => {
                expect(e, CORE, "resources", &[])?;
                resources(e, &mut package)?;
                stage = 1;
            }
            ("build", 1) => {
                expect(e, CORE, "build", &[])?;
                for item in &e.children {
                    expect(item, CORE, "item", &["objectid", "transform", "partnumber"])?;
                    let id = whole(want(item, "objectid")?)?;
                    let object = package.objects.iter().find(|o| o.id == id).ok_or("build: an unknown object")?;
                    if object.kind == "other" {
                        return Err("build: an object of the type other".into());
                    }
                    package.build.push((id, matrix(item)?));
                }
                stage = 2;
            }
            _ => return Err(format!("model: {} is not expected here", e.name)),
        }
    }
    if stage == 2 { Ok(package) } else { Err("model: resources and build are required".into()) }
}

/// Property groups and objects; every id is there once, and is used only after it is defined (section on Resources).
fn resources(e: &Element, package: &mut Package) -> Result<()> {
    let mut ids = BTreeSet::new();
    for r in &e.children {
        let id = whole(want(r, "id")?)?;
        if id == 0 || !ids.insert(id) {
            return Err(format!("resources: the id {id} is zero or there twice"));
        }
        match r.name.as_str() {
            "basematerials" => {
                expect(r, CORE, "basematerials", &["id"])?;
                let mut list = Vec::new();
                for base in &r.children {
                    expect(base, CORE, "base", &["name", "displaycolor"])?;
                    let color = color(want(base, "displaycolor")?)?;
                    list.push(Property { name: want(base, "name")?.into(), color });
                }
                group(package, id, list)?;
            }
            // Materials and Properties Extension, section on Color Groups.
            "colorgroup" => {
                expect(r, MATERIAL, "colorgroup", &["id", "displaypropertiesid"])?;
                let mut list = Vec::new();
                for c in &r.children {
                    expect(c, MATERIAL, "color", &["color"])?;
                    list.push(Property { name: String::new(), color: color(want(c, "color")?)? });
                }
                group(package, id, list)?;
            }
            "object" => object(r, id, package)?,
            other => return Err(format!("resources: {other} is not known")),
        }
    }
    Ok(())
}

fn group(package: &mut Package, id: u32, list: Vec<Property>) -> Result<()> {
    if list.is_empty() {
        return Err("materials: an empty group".into());
    }
    package.groups.insert(id, list);
    Ok(())
}

/// (pid, index) in the range of a group that is defined before.
fn property(package: &Package, pid: u32, index: u32) -> Result<(u32, usize)> {
    let group = package.groups.get(&pid).ok_or_else(|| format!("property: there is no group {pid}"))?;
    let index = index as usize;
    if index < group.len() { Ok((pid, index)) } else { Err(format!("property: index {index} out of range")) }
}

/// An object (section on Object Resources, 4): a mesh (4.1) or components (4.2).
fn object(r: &Element, id: u32, package: &mut Package) -> Result<()> {
    expect(r, CORE, "object", &["id", "type", "name", "partnumber", "pid", "pindex", "thumbnail"])?;
    let kind = r.attributes.get("type").map_or("model", String::as_str);
    if !["model", "solidsupport", "support", "surface", "other"].contains(&kind) {
        return Err(format!("object: the type {kind} is not known"));
    }
    let default = match (r.attributes.get("pid"), r.attributes.get("pindex")) {
        (Some(pid), Some(index)) => Some(property(package, whole(pid)?, whole(index)?)?),
        (None, None) => None,
        _ => return Err("object: pid and pindex come together".into()),
    };
    let mut object = Object {
        id,
        kind: kind.into(),
        name: r.attributes.get("name").cloned().unwrap_or_default(),
        default,
        vertices: Vec::new(),
        triangles: Vec::new(),
        components: Vec::new(),
    };
    let [content] = &r.children[..] else { return Err("object: a mesh or components, once".into()) };
    if content.name == "components" {
        expect(content, CORE, "components", &[])?;
        if default.is_some() || content.children.is_empty() {
            return Err("object: components have no property and are not empty".into());
        }
        for c in &content.children {
            expect(c, CORE, "component", &["objectid", "transform"])?;
            let other = whole(want(c, "objectid")?)?;
            if !package.objects.iter().any(|o| o.id == other) {
                return Err("component: it names no object that is defined before".into());
            }
            object.components.push((other, matrix(c)?));
        }
    } else {
        mesh(content, package, &mut object)?;
    }
    package.objects.push(object);
    Ok(())
}

fn mesh(content: &Element, package: &Package, object: &mut Object) -> Result<()> {
    expect(content, CORE, "mesh", &[])?;
    let [vertices, triangles] = &content.children[..] else { return Err("mesh: vertices, then triangles".into()) };
    expect(vertices, CORE, "vertices", &[])?;
    expect(triangles, CORE, "triangles", &[])?;
    for v in &vertices.children {
        expect(v, CORE, "vertex", &["x", "y", "z"])?;
        object.vertices.push([number(want(v, "x")?)?, number(want(v, "y")?)?, number(want(v, "z")?)?]);
    }
    for t in &triangles.children {
        expect(t, CORE, "triangle", &["v1", "v2", "v3", "pid", "p1", "p2", "p3"])?;
        let mut corners = [0; 3];
        for (corner, key) in corners.iter_mut().zip(["v1", "v2", "v3"]) {
            *corner = whole(want(t, key)?)? as usize;
            if *corner >= object.vertices.len() {
                return Err("mesh: a vertex index is out of range".into());
            }
        }
        let [a, b, c] = corners;
        if a == b || b == c || a == c {
            return Err("mesh: the vertex indices of a triangle are not distinct".into());
        }
        let pid = t.attributes.get("pid").map(|p| whole(p)).transpose()?;
        let mut own = None;
        if let Some(first) = t.attributes.get("p1") {
            let pid = pid.or(object.default.map(|d| d.0)).ok_or("mesh: p1 without a group")?;
            own = Some(property(package, pid, whole(first)?)?);
            for key in ["p2", "p3"] {
                if let Some(value) = t.attributes.get(key) {
                    property(package, pid, whole(value)?)?;
                }
            }
        } else if pid.is_some() || t.attributes.contains_key("p2") || t.attributes.contains_key("p3") {
            return Err("mesh: pid, p2 and p3 need p1".into());
        }
        // Whoever gives a triangle a property gives the object a default one (section on Triangles, 4.1).
        if own.is_some() && object.default.is_none() {
            return Err("mesh: a triangle has a property, the object none".into());
        }
        object.triangles.push(Triangle { corners, own });
    }
    if object.triangles.is_empty() {
        return Err("mesh: no triangles".into());
    }
    if object.kind == "model" || object.kind == "solidsupport" {
        closed(object)?;
    }
    Ok(())
}

/// Manifold, oriented: every edge twice, once each way; four triangles at least; the normals point out, so that the
/// volume is positive (section on Mesh manifoldness and orientation).
fn closed(object: &Object) -> Result<()> {
    let mut sides = BTreeSet::new();
    for t in &object.triangles {
        for k in 0..3 {
            if !sides.insert((t.corners[k], t.corners[(k + 1) % 3])) {
                return Err("mesh: an edge is used twice the same way".into());
            }
        }
    }
    if sides.iter().any(|&(a, b)| !sides.contains(&(b, a))) || object.triangles.len() < 4 {
        return Err("mesh: it is not closed".into());
    }
    let volume: f64 = object.triangles.iter().map(|t| signed(t.corners.map(|i| object.vertices[i]))).sum();
    if volume > 0.0 { Ok(()) } else { Err("mesh: the triangles face inwards".into()) }
}

pub fn signed([a, b, c]: [[f64; 3]; 3]) -> f64 {
    let cross = [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]];
    (a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2]) / 6.0
}

fn place(m: &[f64; 12], p: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| p[0] * m[i] + p[1] * m[3 + i] + p[2] * m[6 + i] + m[9 + i])
}

impl Package {
    pub fn object(&self, id: u32) -> &Object {
        self.objects.iter().find(|o| o.id == id).expect("build and components name known objects")
    }

    /// All triangles of the build where they stand, with their looks. Each item counts alone.
    pub fn placed(&self) -> Vec<Placed> {
        let mut out = Vec::new();
        for (id, m) in &self.build {
            self.walk(*id, &[*m], &mut out);
        }
        out
    }

    fn walk(&self, id: u32, places: &[[f64; 12]], out: &mut Vec<Placed>) {
        let object = self.object(id);
        for t in &object.triangles {
            let mut corners = t.corners.map(|i| object.vertices[i]);
            for m in places.iter().rev() {
                corners = corners.map(|p| place(m, p));
            }
            let look = t.own.or(object.default).map(|(pid, index)| self.groups[&pid][index].clone());
            out.push(Placed { corners, look });
        }
        for (other, m) in &object.components {
            let mut inner = places.to_vec();
            inner.push(*m);
            self.walk(*other, &inner, out);
        }
    }
}
