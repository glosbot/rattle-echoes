// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The files: a scene for a viewer, and a STEP file for other CAD programs.

use crate::kit::{Car, Stage, Tag};
use crate::looks::ALL;
use crate::plan;
use echoes_kernel::{
    Body, Matrix, Vec3,
    file::{
        Item, Look, Part, Scene,
        exact::Color,
        glb::{self, Glb, Mesh, Node, Shape},
        json::Json,
        step,
    },
    topology,
    view::Coarse,
};
use std::collections::BTreeMap;
use std::error::Error;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The name of the program in the files.
const PROGRAM: &str = "electric_suv";

fn looks() -> Vec<Look> {
    let light = |rgb: u32, shift: u32| f64::from((rgb >> shift) & 255) / 255.0;
    ALL.iter()
        .map(|look| {
            let (name, rgb, opacity, metalness, roughness) = look.facts();
            let rgb = [light(rgb, 16), light(rgb, 8), light(rgb, 0)];
            Look { color: Color { name: name.to_string(), rgb, opacity }, metalness, roughness }
        })
        .collect()
}

fn place(at: Vec3) -> Option<Matrix> {
    Some(Matrix { origin: at, ..Matrix::IDENTITY })
}

/// The outline of the car on the ground, for the drawing. A car has no walls and no rooms.
fn plan() -> Json {
    let half = plan::SIZE.1 / 2.0;
    let corners = [(plan::NOSE, -half), (plan::TAIL, -half), (plan::TAIL, half), (plan::NOSE, half)];
    let point = |(x, y): (f64, f64)| Json::list([x, y]);
    Json::object([
        ("outline", Json::List(corners.into_iter().map(point).collect())),
        ("walls", Json::List(Vec::new())),
        ("rooms", Json::List(Vec::new())),
    ])
}

/// How far the triangles in the scene may be from the exact surfaces: half a millimetre, and what the eye forgives.
pub const COARSE: Coarse = Coarse { distance: 0.5, angle: 0.35, normals: 0.7 };
/// The same for pictures of reflections from near.
pub const FINE: Coarse = Coarse { distance: 0.03, angle: 0.08, normals: 0.03 };
/// Parts of which only a face or an edge is seen in the finished car, so that they are as coarse as those below the skin.
const HALF_HIDDEN: [&str; 6] =
    ["plate carrier", "end pillar cover", "glass border", "roof bead", "charging cable", "quarter lining"];
/// How many threads work.
const AT_ONCE: usize = 6;

/// All bodies with fewer triangles than they have, in their order.
fn light(car: &Car, coarse: &Coarse) -> Result<Vec<Shape>, Box<dyn Error>> {
    // What lies below the panels, inside the battery and inside the drive units is seen only from afar, and nobody looks at
    // the blocks of a tyre from near
    let times = |distance: f64, turn: f64| Coarse {
        distance: distance * coarse.distance,
        angle: turn * coarse.angle,
        normals: turn * coarse.normals,
    };
    let (rough, rougher) = (times(2.0, 1.8), times(3.5, 2.8));
    let level = |tag: &Tag| match tag.stage {
        Stage::Tray | Stage::Cells | Stage::Lid | Stage::Drive | Stage::Cooling | Stage::Harness | Stage::Shell => 2,
        Stage::Suspension | Stage::Brakes => 1,
        _ => u32::from(tag.look == crate::looks::Look::Tyre || HALF_HIDDEN.contains(&tag.name)),
    };
    let mut levels: BTreeMap<usize, u32> = BTreeMap::new();
    for part in &car.parts {
        // Equal parts share a body; the one that is seen best decides
        let level = level(&part.tag);
        levels.entry(part.body).and_modify(|known| *known = (*known).min(level)).or_insert(level);
    }
    let of = |body: usize| match levels.get(&body) {
        Some(2) => &rougher,
        Some(1) => &rough,
        _ => coarse,
    };
    let one = |body: &Body, coarse: &Coarse| -> Result<Shape, Box<dyn Error>> {
        let found = topology(&car.shapes, body)?;
        let lighter = Shape::light(&car.shapes, body, &found, &BTreeMap::new(), coarse)?;
        // A closed edge can be found again with another start; then the topology does not count as that of the body, and
        // the body keeps all of its triangles
        match lighter {
            Some(lighter) => Ok(lighter.shape),
            None => Ok(Shape::new(&car.shapes, body, &BTreeMap::new())?.0),
        }
    };
    let next = AtomicUsize::new(0);
    let all: Mutex<Vec<(usize, Result<Shape, String>)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(body) = car.bodies.get(i) else { break };
                    let shape = one(body, of(i)).map_err(|error| {
                        let part = car.parts.iter().find(|part| part.body == i);
                        format!("{}: {error}", part.map_or("no part", |part| part.tag.name))
                    });
                    if let Ok(mut all) = all.lock() {
                        all.push((i, shape));
                    }
                }
            });
        }
    });
    let mut all = all.into_inner().map_err(|_| "a thread stopped")?;
    all.sort_by_key(|(i, _)| *i);
    if all.len() != car.bodies.len() {
        return Err("a thread stopped".into());
    }
    Ok(all.into_iter().map(|(_, shape)| shape).collect::<Result<_, _>>()?)
}

/// The scene as GLB, in millimetres with z upward. Every part is a node with its stage and its group. `coarse` says how
/// far the triangles may be from the surfaces.
pub fn scene(car: &Car, coarse: &Coarse) -> Result<Vec<u8>, Box<dyn Error>> {
    let shapes = light(car, coarse)?;
    let mut meshes = Vec::new();
    let mut known = BTreeMap::new();
    let mut nodes = Vec::with_capacity(car.parts.len());
    for part in &car.parts {
        let material = part.tag.look as usize;
        let mesh = *known.entry((part.body, material)).or_insert_with(|| {
            let name = part.tag.name.to_string();
            meshes.push(Mesh { name, shape: part.body, material: Some(material), topology: None });
            meshes.len() - 1
        });
        let extras = Json::object([
            ("stage", Json::Number(f64::from(part.tag.stage as u32))),
            ("name", Json::text(format!("{:?}", part.tag.stage))),
            ("group", Json::Number(f64::from(part.tag.group))),
        ]);
        nodes.push(Node { name: part.tag.name.to_string(), mesh, place: place(part.at), extras });
    }
    let materials = looks().iter().map(glb::material).collect();
    let about = Json::object([("plan", plan())]);
    Ok(Glb { program: PROGRAM.to_string(), about, materials, shapes, meshes, nodes }.write()?)
}

/// What the kernel says about a shape in the STEP file.
#[derive(Clone, Debug)]
pub struct StepNote {
    /// The name of the part, and what is unusual.
    pub text: String,
    /// Whether the file is wrong there. Otherwise it is right, but another program may read it differently.
    pub wrong: bool,
}

/// An edge may end or lie so far beside its corner or its face, in millimetres. It is half of the hundredth of a
/// millimetre that is usual between two surfaces of a car body, and the file states the accuracy of each solid.
pub const BESIDE: f64 = 0.005;

impl StepNote {
    /// A note of the kernel. Two kinds are no faults: an edge that ends or lies beside its place by no more than `BESIDE`,
    /// and a face without a place for a seam, which other programs can take. Everything else is one, also a note that nobody
    /// has thought of here, and one whose size is not where it is expected.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let behind = |what: &str, words: &str| -> Option<f64> {
            what.split_once(words)?.1.split_whitespace().next()?.parse().ok()
        };
        let wrong = |what: &str| {
            let close = |words: &str| behind(what, words).is_some_and(|size| size.abs() <= BESIDE);
            let known = (what.contains("mm beside its corner") && close("an edge ended "))
                || (what.contains("mm beside a face") && close("an edge lies "))
                || what.contains("no place for a seam on ")
                || what.starts_with("other programs can take them ");
            !known
        };
        Self { text: text.to_string(), wrong: text.split("; ").any(wrong) }
    }
}

impl std::fmt::Display for StepNote {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}{}", if self.wrong { "WRONG " } else { "" }, self.text)
    }
}

/// The same parts as STEP.
pub fn step(car: &Car) -> Result<(Vec<u8>, Vec<StepNote>), Box<dyn Error>> {
    let mut parts: Vec<Part> = Vec::new();
    let mut known = BTreeMap::new();
    let mut items = Vec::with_capacity(car.parts.len());
    for part in &car.parts {
        let look = part.tag.look as usize;
        let number = *known.entry((part.body, look)).or_insert_with(|| {
            let body = &car.bodies[part.body];
            parts.push(Part { name: part.tag.name, body, look: Some(look), faces: Vec::new() });
            parts.len() - 1
        });
        items.push(Item { name: part.tag.name, part: number, place: place(part.at) });
    }
    let scene = Scene { name: "Electric SUV", program: PROGRAM, shapes: &car.shapes, looks: looks(), parts, items };
    let made = step::model(&scene)?;
    let notes = made.notes.iter().map(|text| StepNote::new(text)).collect();
    Ok((step::write(&made.model, &step::Header::default())?, notes))
}
