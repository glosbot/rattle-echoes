// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! GLB files, the binary kind of glTF 2.0: what the viewer shows. Coordinates stay as they are, in millimetres with z
//! up; the file says so, because plain glTF means metres with y up.
//!
//! [`read`] takes any glTF file, and [`write_model`] makes one of plain triangles as other programs expect it.
//!
//! `write` makes the file of a whole scene. Whoever needs to say more about the bodies fills a `Glb` and calls its `write`.
//!
//! glTF keeps `extras` for what a program wants to add. These files tell there what the triangles cannot:
//! - of the file: `units`, `up`, `engine` (the program), `chordMm` (how far a triangle may be from the surface), `note`;
//! - of a node: `component`, `name`, `part`, `role`, `material`, `assembly`, `path`, `visible`;
//! - of a mesh: `topology`, with `basis` ("surface", or "facets" where the faces are not known), `withinMm` (how exact its
//!   numbers are) and the lists `faces` and `edges`. Each face has its `id`, `kind`, `area` and the sizes of its
//!   surface, such as `axis` and `radius`; `exact` names those that are read from the surface itself, not from facets.
//!   Each edge has its `id`, `kind`, `length`, `closed`, the `faces` that meet there and the angle between their normals,
//!   `angleDeg`. Lengths are in millimetres, areas in square millimetres.
//!
//! Which face a point belongs to is in its attribute `_FACE`, and the edge of a point of a line in `_EDGE`.

mod model;
mod read;
mod shape;
mod values;

use crate::json::Json;
use crate::{Error, Look, Scene};
use num::Matrix;
use std::collections::BTreeMap;

pub use model::{Form, write_model};
pub use read::read;
pub use shape::Lighter;

/// What a file holds. The numbers in it say where things are in its lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Glb {
    /// The program that made the file.
    pub program: String,
    /// The `extras` of the whole file.
    pub about: Json,
    /// As glTF has them; `material` makes one.
    pub materials: Vec<Json>,
    /// The triangles and lines; `Mesh::shape` names them.
    pub shapes: Vec<Shape>,
    /// Shapes with their looks; `Node::mesh` names them.
    pub meshes: Vec<Mesh>,
    /// What stands in the scene.
    pub nodes: Vec<Node>,
}

/// The points of a body. Neighbouring faces have points of their own, so an edge stays sharp.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// In millimetres, in the coordinates of the body.
    pub points: Vec<[f32; 3]>,
    /// One for each point, or none at all.
    pub normals: Vec<[f32; 3]>,
    /// The number of the face for each point, or empty.
    pub faces: Vec<f32>,
    /// Three points each, counter-clockwise when seen from outside.
    pub triangles: Vec<u32>,
    /// The edges, two points for each piece.
    pub lines: Vec<[f32; 3]>,
    /// The number of the edge for each point in `lines`.
    pub edges: Vec<f32>,
}

/// A shape with a look. Several can share a shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    /// The name of the part.
    pub name: String,
    /// Its number in `Glb::shapes`.
    pub shape: usize,
    /// Its number in `Glb::materials`.
    pub material: Option<usize>,
    /// The facts about faces and edges for the extras; `Shape::new` makes them.
    pub topology: Option<Json>,
}

/// A mesh at its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// The name of the body at this place.
    pub name: String,
    /// Its number in `Glb::meshes`.
    pub mesh: usize,
    /// Where the mesh goes; `None` where it stays.
    pub place: Option<Matrix>,
    /// What the program says about it, an object or `Json::Null`.
    pub extras: Json,
}

/// The file of a scene, with the extras that the module describes. The same scene gives the same bytes.
///
/// A body whose faces cannot be told apart goes in as mere triangles: its topology then has the basis "facets" and no
/// edges, and the note of the file says why.
pub fn write(scene: &Scene) -> Result<Vec<u8>, Error> {
    scene.check()?;
    let mut notes = Vec::new();
    let mut glb = Glb {
        program: scene.program.to_string(),
        about: Json::Null,
        materials: scene.looks.iter().map(material).collect(),
        shapes: Vec::new(),
        meshes: Vec::new(),
        nodes: Vec::new(),
    };
    for part in &scene.parts {
        let names: BTreeMap<u32, &str> =
            part.faces.iter().map(|&(face, look)| (face, scene.looks[look].color.name.as_str())).collect();
        let (shape, topology) = match Shape::new(scene.shapes, part.body, &names) {
            Ok(both) => both,
            Err(error) if names.is_empty() => {
                notes.push(format!("{} is shown as triangles only. {error}", part.name));
                Shape::facets(part.body)
            }
            Err(error) => return Err(Error::new(part.name, error.to_string())),
        };
        let shape_number = glb.shapes.len();
        glb.shapes.push(shape);
        let name = part.name.to_string();
        glb.meshes.push(Mesh { name, shape: shape_number, material: part.look, topology: Some(topology) });
    }
    for item in &scene.items {
        let part = &scene.parts[item.part];
        let look = part.look.map_or(Json::Null, |look| Json::text(&scene.looks[look].color.name));
        let extras = Json::object([
            ("component", Json::text(item.name)),
            ("part", Json::text(part.name)),
            ("role", Json::Null),
            ("material", look),
            ("assembly", Json::Null),
            ("name", Json::text(item.name)),
            ("path", Json::text("")),
            ("visible", Json::Bool(true)),
        ]);
        glb.nodes.push(Node { name: item.name.to_string(), mesh: item.part, place: item.place, extras });
    }
    let mut about = [("units", "mm"), ("up", "Z"), ("engine", scene.program)].map(|(k, v)| (k, Json::text(v))).to_vec();
    about.extend(["documentHash", "document", "build"].map(|key| (key, Json::Null)));
    about.push(("chordMm", Json::Number(geom::DISTANCE)));
    if !notes.is_empty() {
        about.push(("note", Json::text(notes.join("\n"))));
    }
    glb.about = Json::object(about);
    glb.write()
}

/// A look as a glTF material.
pub fn material(look: &Look) -> Json {
    let round = |x: f64| Json::Number((x * 1e6).round() / 1e6);
    let [r, g, b] = look.color.rgb.map(light);
    let surface = Json::object([
        ("baseColorFactor", Json::List([r, g, b, look.color.opacity].map(round).to_vec())),
        ("metallicFactor", round(look.metalness)),
        ("roughnessFactor", round(look.roughness)),
    ]);
    let mut parts = vec![("name", Json::text(&look.color.name)), ("pbrMetallicRoughness", surface)];
    if look.color.opacity < 1.0 {
        parts.push(("alphaMode", Json::text("BLEND")));
    }
    Json::object(parts)
}

/// glTF wants light, not the numbers of a screen (sRGB).
fn light(part: f64) -> f64 {
    if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
}

const FLOAT: f64 = 5126.0;
const WHOLE: f64 = 5125.0;
const POINTS: f64 = 34962.0;
const CORNERS: f64 = 34963.0;

/// The numbers of the file, and what the JSON part says about them.
#[derive(Default)]
struct Numbers {
    data: Vec<u8>,
    views: Vec<Json>,
    accessors: Vec<Json>,
}

impl Numbers {
    /// Returns the number under which the values can be found.
    fn put<const N: usize>(&mut self, values: &[[u8; 4]], what: [f64; 2], limits: Option<[[f32; N]; 2]>) -> Json {
        let number = |n: usize| Json::Number(n as f64);
        self.views.push(Json::object([
            ("buffer", Json::Number(0.0)),
            ("byteOffset", number(self.data.len())),
            ("byteLength", number(4 * values.len())),
            ("target", Json::Number(what[1])),
        ]));
        self.data.extend(values.iter().flatten());
        let mut accessor = vec![
            ("bufferView", number(self.views.len() - 1)),
            ("componentType", Json::Number(what[0])),
            ("count", number(values.len() / N)),
            ("type", Json::text(["SCALAR", "VEC2", "VEC3", "VEC4"][N - 1])),
        ];
        if let Some([low, high]) = limits {
            let list = |values: [f32; N]| Json::List(values.iter().map(|&v| Json::Number(v as f64)).collect());
            accessor.push(("min", list(low)));
            accessor.push(("max", list(high)));
        }
        self.accessors.push(Json::object(accessor));
        number(self.accessors.len() - 1)
    }

    /// The number of the view with these bytes, which are no list of numbers.
    fn bytes(&mut self, bytes: &[u8]) -> Json {
        let number = |n: usize| Json::Number(n as f64);
        self.views.push(Json::object([
            ("buffer", Json::Number(0.0)),
            ("byteOffset", number(self.data.len())),
            ("byteLength", number(bytes.len())),
        ]));
        self.data.extend_from_slice(bytes);
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        number(self.views.len() - 1)
    }

    fn points(&mut self, points: &[[f32; 3]]) -> Json {
        let first = points.first().copied().unwrap_or_default();
        let (mut low, mut high) = (first, first);
        for p in points {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        self.put(&bytes(points), [FLOAT, POINTS], Some([low, high]))
    }

    fn floats(&mut self, values: &[f32]) -> Json {
        let values: Vec<[u8; 4]> = values.iter().map(|v| v.to_le_bytes()).collect();
        self.put::<1>(&values, [FLOAT, POINTS], None)
    }
}

fn bytes(points: &[[f32; 3]]) -> Vec<[u8; 4]> {
    points.iter().flatten().map(|v| v.to_le_bytes()).collect()
}

impl Shape {
    fn check(&self) -> Result<(), &'static str> {
        let count = self.points.len();
        let fits = |length: usize, count: usize| length == 0 || length == count;
        if self.triangles.is_empty() {
            Err("the shape has no triangles")
        } else if !self.triangles.len().is_multiple_of(3)
            || self.triangles.iter().any(|&corner| corner as usize >= count)
        {
            Err("a triangle names a point that the shape does not have")
        } else if !(fits(self.normals.len(), count) && fits(self.faces.len(), count)) {
            Err("not every point has a normal and a face")
        } else if !self.lines.len().is_multiple_of(2) || self.edges.len() != self.lines.len() {
            Err("not every line has two points and an edge")
        } else if !self.points.iter().chain(&self.normals).chain(&self.lines).flatten().all(|v| v.is_finite()) {
            Err("a point is not a number or too far away")
        } else {
            Ok(())
        }
    }

    /// Its triangles, and its lines where it has some, as glTF calls them.
    fn put(&self, numbers: &mut Numbers) -> Vec<Vec<(&'static str, Json)>> {
        let mut attributes = vec![("POSITION", numbers.points(&self.points))];
        if !self.normals.is_empty() {
            attributes.push(("NORMAL", numbers.put::<3>(&bytes(&self.normals), [FLOAT, POINTS], None)));
        }
        if !self.faces.is_empty() {
            attributes.push(("_FACE", numbers.floats(&self.faces)));
        }
        let corners: Vec<[u8; 4]> = self.triangles.iter().map(|corner| corner.to_le_bytes()).collect();
        let mut parts = vec![vec![
            ("attributes", Json::object(attributes)),
            ("indices", numbers.put::<1>(&corners, [WHOLE, CORNERS], None)),
            ("mode", Json::Number(4.0)),
        ]];
        if !self.lines.is_empty() {
            let attributes = [("POSITION", numbers.points(&self.lines)), ("_EDGE", numbers.floats(&self.edges))];
            parts.push(vec![("attributes", Json::object(attributes)), ("mode", Json::Number(1.0))]);
        }
        parts
    }
}

impl Glb {
    /// The same content gives the same bytes.
    pub fn write(&self) -> Result<Vec<u8>, Error> {
        let number = |n: usize| Json::Number(n as f64);
        let mut numbers = Numbers::default();
        let mut shapes = Vec::with_capacity(self.shapes.len());
        for (i, shape) in self.shapes.iter().enumerate() {
            shape.check().map_err(|what| Error::new(format!("shape {i}"), what))?;
            shapes.push(shape.put(&mut numbers));
        }
        let mut meshes = Vec::with_capacity(self.meshes.len());
        for mesh in &self.meshes {
            let Some(shape) = shapes.get(mesh.shape) else {
                return Err(Error::new(&mesh.name, "the shape of this mesh is not in the file"));
            };
            let part = |part: &Vec<(&'static str, Json)>| {
                let material = mesh.material.map(|material| ("material", number(material)));
                Json::object(part.iter().cloned().chain(material))
            };
            let mut entry =
                vec![("name", Json::text(&mesh.name)), ("primitives", Json::List(shape.iter().map(part).collect()))];
            if let Some(topology) = &mesh.topology {
                entry.push(("extras", Json::object([("topology", topology.clone())])));
            }
            if mesh.material.is_some_and(|material| material >= self.materials.len()) {
                return Err(Error::new(&mesh.name, "the material of this mesh is not in the file"));
            }
            meshes.push(Json::object(entry));
        }
        let mut nodes = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            if node.mesh >= self.meshes.len() {
                return Err(Error::new(&node.name, "the mesh of this body is not in the file"));
            }
            let mut entry = vec![("name", Json::text(&node.name)), ("mesh", number(node.mesh))];
            if let Some(Matrix { x, y, z, origin }) = node.place {
                let columns = [(x, 0.0), (y, 0.0), (z, 0.0), (origin, 1.0)];
                let list = columns.iter().flat_map(|(v, last)| [v.x, v.y, v.z, *last]).map(Json::Number).collect();
                entry.push(("matrix", Json::List(list)));
            }
            entry.push(("extras", node.extras.clone()));
            nodes.push(Json::object(entry));
        }
        let asset = Json::object([
            ("version", Json::text("2.0")),
            ("generator", Json::text(&self.program)),
            ("extras", self.about.clone()),
        ]);
        let all = Json::object([("nodes", Json::List((0..nodes.len()).map(number).collect()))]);
        let mut json = vec![
            ("asset", asset),
            ("scene", Json::Number(0.0)),
            ("scenes", Json::List(vec![all])),
            ("nodes", Json::List(nodes)),
            ("meshes", Json::List(meshes)),
        ];
        if !self.materials.is_empty() {
            json.push(("materials", Json::List(self.materials.clone())));
        }
        json.push(("accessors", Json::List(numbers.accessors)));
        json.push(("bufferViews", Json::List(numbers.views)));
        json.push(("buffers", Json::List(vec![Json::object([("byteLength", number(numbers.data.len()))])])));
        file(&Json::object(json), &numbers.data)
    }
}

/// A GLB file of its two parts.
fn file(json: &Json, numbers: &[u8]) -> Result<Vec<u8>, Error> {
    let mut text = json.write()?.into_bytes();
    // Both parts end at a multiple of four bytes
    text.resize(text.len().next_multiple_of(4), b' ');
    let size =
        |bytes: usize| u32::try_from(bytes).map_err(|_| Error::new("the file", "too large for a GLB file (4 GB)"));
    let mut out: Vec<u8> = b"glTF".to_vec();
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&size(28 + text.len() + numbers.len())?.to_le_bytes());
    for (name, data) in [(b"JSON", text.as_slice()), (b"BIN\0", numbers)] {
        out.extend_from_slice(&size(data.len())?.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);
    }
    Ok(out)
}
