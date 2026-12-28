// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A jug on the bed of a printer: which faces hang over too much, and where do they need supports?

use super::paint;
use crate::draw::{at, block, level, line, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, join,
    mould::slopes,
    moved,
    solid::{PathCorners, Pipe, PipeSection, pipe},
    surface::sew,
    topology, turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "printed_jug",
    name: "Jug on the bed of a printer",
    about: "A printer builds a jug layer by layer. A wall that leans outwards too much has nothing below it and would sag. \
            The operation gives the slope of every flat face, seen from below upwards: green faces carry themselves, \
            yellow ones are just possible, red ones hang over too much. Supports stand only below the red faces. A second jug \
            with the same colours lies beside the bed and shows its underside.",
    look_at: "Tilt the jug: other faces turn red and the supports move with them. Allow more overhang and the \
              supports vanish.",
    variants: &["slope of every face for a direction"],
    settings: &[
        Setting::angle("allowed", "Overhang that still holds", 42.0, 25.0, 70.0),
        Setting::angle("tilt", "Jug tilted by", 0.0, 0.0, 30.0),
        Setting::count("sides", "Sides of the jug", 9, 6, 14),
        Setting::length("apart", "Distance between two supports", 8.0, 5.0, 12.0),
    ],
    build,
};

/// The outer wall of the jug from its foot to its rim: radius and height of each ring of corners.
const RINGS: [(f64, f64); 7] =
    [(20.0, 0.0), (42.0, 20.0), (50.0, 42.0), (40.0, 68.0), (24.0, 88.0), (24.0, 98.0), (34.0, 112.0)];
/// The wall is so thick, measured level.
const WALL: f64 = 4.0;
/// How thick a support is, and the gap above it, so that it breaks off.
const POST: f64 = 2.0;
const GAP: f64 = 0.3;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sides, tilt) = (values.count("sides")?, values.angle("tilt")?);
    stage.step("Jug", format!("{sides} sides, all of them flat, a room inside and a handle with a square section."));
    let jug = jug(&mut stage.shapes, sides)?;
    let tilted = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Y }, -tilt)?;
    let low = jug.mesh.points.iter().map(|p| tilted.point(*p).z).fold(f64::MAX, f64::min);
    let lift = if tilt > 0.0 { 3.0 - low } else { 0.0 };
    let jug = moved(&mut stage.shapes, &jug, &Matrix { origin: Vec3::Z * lift, ..tilted })?;

    stage.step("Ask for the slopes", "The question names the jug and the direction in which the printer builds: up.");
    let faces = topology(&stage.shapes, &jug)?;
    let found = slopes(&stage.shapes, &jug, &faces, Vec3::Z)?;
    let allowed = values.angle("allowed")?;
    let on_bed = |face: usize| faces.faces[face].centre.z < 1e-6;
    let hangs = |face: usize| found[face].least < -allowed - 1e-9 && !on_bed(face);
    let nearly = |face: usize| !hangs(face) && found[face].least < 0.15 - allowed && !on_bed(face);
    // The triangles of a flat face lie in it, so their own directions are a second way to the same answer.
    let mut area = 0.0;
    let mut roofs = Vec::new();
    for corners in &jug.mesh.triangles {
        let [a, b, c] = corners.map(|number| jug.mesh.points[number as usize]);
        let across = (b - a).cross(c - a);
        if across.z < 0.0 {
            roofs.push([a, b, c]);
        }
        let is_low = a.z.max(b.z).max(c.z) < 1e-6;
        if !is_low && across.z < -(allowed + 1e-9).sin() * across.length() {
            area += across.length() / 2.0;
        }
    }
    let red = (0..found.len()).filter(|face| hangs(*face)).map(|face| faces.faces[face].area).sum();
    stage.proof("Area that hangs over too much", red, "mm²", area);

    stage.step("Colours", "Red hangs over more than allowed, yellow is less than 9 degrees away from that.");
    paint(stage, (&jug, &faces), "Carries itself", Look::Green, |face| !hangs(face) && !nearly(face))?;
    paint(stage, (&jug, &faces), "Just possible", Look::Yellow, nearly)?;
    paint(stage, (&jug, &faces), "Hangs over too much", Look::Red, hangs)?;
    // The same jug with the same colours lies beside the bed, its underside to the viewer
    let lying = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, -1.9)?;
    let lying = Matrix { origin: Vec3::new(175.0, 45.0, 40.0), ..lying };
    let twin = moved(&mut stage.shapes, &jug, &lying)?;
    let own = topology(&stage.shapes, &twin)?;
    // Each face is found again by its middle
    let same = |face: usize| {
        let middle = own.faces[face].centre;
        let away = |number: &usize| (lying.point(faces.faces[*number].centre) - middle).length();
        (0..found.len()).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(face)
    };
    let red = |face: usize| hangs(same(face));
    let yellow = |face: usize| nearly(same(face));
    paint(stage, (&twin, &own), "Jug from below: carries itself", Look::Green, |face| !red(face) && !yellow(face))?;
    paint(stage, (&twin, &own), "Jug from below: just possible", Look::Yellow, yellow)?;
    paint(stage, (&twin, &own), "Jug from below: hangs over", Look::Red, red)?;

    stage.step("Supports", "Thin posts grow from the bed to every red face that they reach from below.");
    let apart = values.number("apart")?;
    let mut posts = Vec::new();
    let steps = (120.0 / apart) as i32;
    for (column, row) in (-steps..=steps).flat_map(|x| (-steps..=steps).map(move |y| (x, y))) {
        let place = at(f64::from(column), f64::from(row)) * apart;
        // What is above the middle and the four corners of the post
        let ways = [(0.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
        let above = ways.map(|(x, y)| first_above(&roofs, place + at(x, y) * (POST / 2.0)));
        let Some((_, way)) = above[0] else { continue };
        let top = above.iter().flatten().map(|(height, _)| *height).fold(f64::MAX, f64::min) - GAP;
        if way < -(allowed + 1e-9).sin() && top > 1.0 {
            let half = at(POST, POST) / 2.0;
            posts.push(block(&mut stage.shapes, place - half, place + half + Vec3::Z * top)?);
        }
    }
    stage.note("Supports", posts.len() as f64, "");
    if !posts.is_empty() {
        stage.show("Supports", Look::White, together(&posts)?)?;
    }
    let bed =
        raise(&mut stage.shapes, &level(-6.0), &[rounded_rectangle(at(-85.0, -70.0), at(95.0, 70.0), 8.0)?], 5.9)?;
    stage.show("Bed of the printer", Look::Black, bed)
}

/// The lowest of the triangles above a place of the bed: its height there, and how far it looks up, from -1 to 1.
fn first_above(roofs: &[[Vec3; 3]], place: Vec3) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for [a, b, c] in roofs {
        let across = (*b - *a).cross(*c - *a);
        let side = |p: Vec3, q: Vec3| (q.x - p.x) * (place.y - p.y) - (q.y - p.y) * (place.x - p.x);
        if side(*a, *b) <= 0.0 && side(*b, *c) <= 0.0 && side(*c, *a) <= 0.0 {
            let height = a.z - (across.x * (place.x - a.x) + across.y * (place.y - a.y)) / across.z;
            if best.is_none_or(|(lowest, _)| height < lowest) {
                best = Some((height, across.z / across.length()));
            }
        }
    }
    best
}

fn jug(shapes: &mut Shapes, sides: u32) -> Result<Body> {
    let outer = facets(shapes, sides, &RINGS)?;
    let mut inner: Vec<(f64, f64)> = RINGS.iter().map(|(radius, height)| (radius - WALL, *height)).collect();
    inner[0].1 = WALL;
    inner[6] = (inner[6].0 + 1.0, RINGS[6].1 + 1.5);
    let inner = facets(shapes, sides, &inner)?;
    // The handle runs into the wall at both ends. Its first piece leaves the belly, its last one goes to the neck.
    let way = [(-45.0, 48.0), (-70.0, 58.0), (-72.0, 84.0), (-58.0, 104.0), (-27.0, 104.0)];
    let way = way.map(|(x, z)| Vec3::new(x, 0.0, z));
    let path = way.windows(2).map(|ends| line(ends[0], ends[1])).collect::<Result<Vec<_>>>()?;
    let handle =
        Pipe { path: &path, section: PipeSection::Square, size: 9.0, wall: None, corners: PathCorners::Cut, part: 1.0 };
    let handle = pipe(shapes, &handle)?;
    let whole = join(shapes, &[&outer, &handle])?;
    cut(shapes, &whole, &[&inner])
}

/// A solid with flat sides around the z axis, from its rings of corners.
fn facets(shapes: &mut Shapes, sides: u32, rings: &[(f64, f64)]) -> Result<Body> {
    // One side looks back to the handle
    let corner = |(radius, height): (f64, f64), number: u32| {
        let angle = PI + TAU * (f64::from(number) + 0.5) / f64::from(sides);
        Vec3::new(radius * angle.cos(), radius * angle.sin(), height)
    };
    let mut faces: Vec<Vec<Vec<Vec3>>> = Vec::new();
    for pair in rings.windows(2) {
        for number in 0..sides {
            let [low, next] = [number, number + 1].map(|number| corner(pair[0], number));
            let [high, last] = [number, number + 1].map(|number| corner(pair[1], number));
            faces.push(vec![vec![low, next, last, high]]);
        }
    }
    faces.push(vec![(0..sides).rev().map(|number| corner(rings[0], number)).collect()]);
    faces.push(vec![(0..sides).map(|number| corner(rings[rings.len() - 1], number)).collect()]);
    sew(shapes, &faces)
}
