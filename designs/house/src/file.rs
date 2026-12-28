// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The files: a scene for a viewer, and a STEP file for other CAD programs.

use crate::kit::House;
use crate::looks::ALL;
use crate::plan::{Kind, OUTLINE, ROOMS, walls};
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
const PROGRAM: &str = "house";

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

fn point((x, y): (f64, f64)) -> Json {
    Json::list([x, y])
}

/// Walls, openings and rooms, for the drawing of the plan.
fn plan() -> Json {
    let wall = |wall: crate::plan::Wall| {
        let opening = |opening: &crate::plan::Opening| {
            let (kind, facts) = match opening.kind {
                Kind::Window(lights) => ("window", vec![f64::from(lights)]),
                Kind::Frosted => ("window", vec![1.0]),
                Kind::Front => ("front", Vec::new()),
                Kind::Back => ("back", Vec::new()),
                Kind::Slider => ("slider", Vec::new()),
                Kind::Door(end, ahead) => ("door", vec![f64::from(u8::from(end)), f64::from(u8::from(ahead))]),
                Kind::Closet => ("closet", Vec::new()),
                Kind::Passage => ("passage", Vec::new()),
            };
            let sizes = [opening.from, opening.to, opening.sill, opening.head];
            Json::object([("kind", Json::text(kind)), ("facts", Json::list(facts)), ("sizes", Json::list(sizes))])
        };
        Json::object([
            ("name", Json::text(wall.name)),
            ("start", point(wall.start)),
            ("end", point(wall.end)),
            ("depth", Json::Number(wall.depth)),
            ("openings", Json::List(wall.openings.iter().map(opening).collect())),
        ])
    };
    let room = |room: &crate::plan::Room| {
        Json::object([
            ("name", Json::text(room.name)),
            ("corners", Json::List(room.corners.iter().copied().map(point).collect())),
            ("parts", Json::List(room.parts.iter().map(|part| Json::list(*part)).collect())),
            ("label", point(room.label)),
        ])
    };
    Json::object([
        ("outline", Json::List(OUTLINE.iter().copied().map(point).collect())),
        ("walls", Json::List(walls().into_iter().map(wall).collect())),
        ("rooms", Json::List(ROOMS.iter().map(room).collect())),
    ])
}

/// How far the triangles in the scene may be from the exact surfaces: half a millimetre, and what the eye forgives.
const COARSE: Coarse = Coarse { distance: 0.5, angle: 0.35, normals: 0.7 };
/// How many threads work.
const AT_ONCE: usize = 6;

/// All bodies with fewer triangles than they have, in their order.
fn light(house: &House) -> Result<Vec<Shape>, Box<dyn Error>> {
    let one = |body: &Body| -> Result<Shape, Box<dyn Error>> {
        let found = topology(&house.shapes, body)?;
        let lighter = Shape::light(&house.shapes, body, &found, &BTreeMap::new(), &COARSE)?;
        Ok(lighter.ok_or("a topology that is not that of its body")?.shape)
    };
    let next = AtomicUsize::new(0);
    let all: Mutex<Vec<(usize, Result<Shape, String>)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(body) = house.bodies.get(i) else { break };
                    let shape = one(body).map_err(|error| error.to_string());
                    if let Ok(mut all) = all.lock() {
                        all.push((i, shape));
                    }
                }
            });
        }
    });
    let mut all = all.into_inner().map_err(|_| "a thread stopped")?;
    all.sort_by_key(|(i, _)| *i);
    if all.len() != house.bodies.len() {
        return Err("a thread stopped".into());
    }
    Ok(all.into_iter().map(|(_, shape)| shape).collect::<Result<_, _>>()?)
}

/// The scene as GLB, in millimetres with z upward. Every part is a node with its stage and its group.
pub fn scene(house: &House) -> Result<Vec<u8>, Box<dyn Error>> {
    let shapes = light(house)?;
    let mut meshes = Vec::new();
    let mut known = BTreeMap::new();
    let mut nodes = Vec::with_capacity(house.parts.len());
    for part in &house.parts {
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

/// The same parts as STEP.
pub fn step(house: &House) -> Result<(Vec<u8>, Vec<String>), Box<dyn Error>> {
    let mut parts: Vec<Part> = Vec::new();
    let mut known = BTreeMap::new();
    let mut items = Vec::with_capacity(house.parts.len());
    for part in &house.parts {
        let look = part.tag.look as usize;
        let number = *known.entry((part.body, look)).or_insert_with(|| {
            let body = &house.bodies[part.body];
            parts.push(Part { name: part.tag.name, body, look: Some(look), faces: Vec::new() });
            parts.len() - 1
        });
        items.push(Item { name: part.tag.name, part: number, place: place(part.at) });
    }
    let scene = Scene { name: "House", program: PROGRAM, shapes: &house.shapes, looks: looks(), parts, items };
    let made = step::model(&scene)?;
    let notes = made.notes.iter().map(ToString::to_string).collect();
    Ok((step::write(&made.model, &step::Header::default())?, notes))
}
