// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A garden lantern with glazed lines around and up its wall: each line is one of the wall, through a chosen place.

use crate::draw::{at, circle, level, polygon, raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Topology, Vec3,
    curve::{Segment, face_lines, face_lines_at, face_place},
    cut,
    sketch::Border,
    solid::{Revolve, revolve},
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "banded_lantern",
    name: "Lantern with glazed lines",
    about: "A stoneware lantern with round windows. Its coloured lines are lines of the round wall itself: circles \
            around it and straight lines up it, each through a chosen place. A window that lies in the way divides a \
            line into pieces. The places are chosen on the plain pot and kept, so the lines are found again after the \
            windows are cut.",
    look_at: "The ring at the height of the windows is broken at every window, the ones above and below run all \
              around. Every second line up the wall is broken by a window. Switch on the lines of the plain pot: they \
              are whole.",
    variants: &["line of constant parameter through a point of a face, linked to it"],
    settings: &[
        Setting::count("windows", "Windows", 4, 3, 6),
        Setting::length("window", "Size of a window", 16.0, 10.0, 20.0),
        Setting::length("round", "Radius of the lantern", 30.0, 26.0, 38.0),
        Setting::length("height", "Height of the lantern", 60.0, 50.0, 80.0),
        Setting::length("line", "Width of a line", 2.0, 1.4, 2.4),
    ],
    build,
};

/// The thickness of the wall and of the floor, and how far a ring stands out.
const WALL: f64 = 3.0;
const THICK: f64 = 1.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let windows = values.count("windows")?;
    let (window, width) = (values.number("window")? / 2.0, values.number("line")?);
    let (radius, height) = (values.number("round")?, values.number("height")?);

    stage.step("Pot", "A round pot with a floor, turned in one piece.");
    let pot = turned(&mut stage.shapes, radius, height)?;

    stage.step("Places", "Places on the plain wall, each kept as its two numbers: around the pot and up.");
    let parts = topology(&stage.shapes, &pot)?;
    let turn = TAU / f64::from(windows);
    let along = |angle: f64, z: f64| Vec3::new(radius * angle.cos(), radius * angle.sin(), z);
    let [low, middle, high] = [0.14, 0.5, 0.86].map(|share| share * height);
    let wall = face_at(&stage.shapes, &pot, &parts, along(turn / 2.0, low))?;
    // One place for each line up the wall. Three of them also lie at the heights of the rings.
    let heights = [low, middle, high];
    let mut places = Vec::new();
    for number in 0..2 * windows {
        let z = heights.get(number as usize).copied().unwrap_or(low);
        let p = along(turn * f64::from(number) / 2.0, z);
        places.push(face_place(&stage.shapes, &pot, &parts, wall, p)?);
    }
    let [up, around] = face_lines(&stage.shapes, &pot, &parts, wall, along(turn / 2.0, middle))?;
    let plain = wires(&mut stage.shapes, up.iter().chain(&around), 1.0)?;
    stage.before("Two lines of the plain pot", plain)?;

    stage.step("Windows", format!("{windows} round windows of {} mm are bored through the wall.", 2.0 * window));
    let mut drills = Vec::new();
    for number in 0..windows {
        let angle = turn * f64::from(number);
        let way = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let from = Vec3::Z * middle;
        drills.push(rod(&mut stage.shapes, from, from + way * (radius + 6.0), window)?);
    }
    let holed = cut(&stage.shapes, &pot, &drills.iter().collect::<Vec<_>>())?;

    stage.step("Lines", "The kept places give the lines of the wall again, now cut to what the windows have left.");
    let parts = topology(&stage.shapes, &holed)?;
    let wall = face_at(&stage.shapes, &holed, &parts, along(turn / 2.0, low))?;
    let mut up: Vec<Segment> = Vec::new();
    let mut rings = Vec::new();
    let mut through = Vec::new();
    for (number, place) in places.iter().enumerate() {
        let [upwards, ring] = face_lines_at(&stage.shapes, &holed, &parts, wall, *place)?;
        if number == 0 {
            through = upwards.clone();
        }
        if number < heights.len() {
            rings.push(ring);
        }
        up.extend(upwards);
    }
    let [below, between, above] = <[Vec<Segment>; 3]>::try_from(rings).map_err(|_| Error::broken("three rings"))?;
    let long = |pieces: &[Segment]| pieces.iter().map(Segment::length).sum::<f64>();
    let open = radius * (TAU - f64::from(windows) * 2.0 * (window / radius).asin());
    stage.proof("Pieces of the ring through the windows", between.len() as f64, "", f64::from(windows));
    stage.proof("Its length, the circle without the windows", long(&between), "mm", open);
    stage.proof("Lower ring, a whole circle", long(&below), "mm", TAU * radius);
    stage.proof("Upper ring, a whole circle", long(&above), "mm", TAU * radius);
    stage.proof("Line up through a window, without the window", long(&through), "mm", height - 2.0 * window);
    stage.proof("Pieces of all lines up the wall", up.len() as f64, "", 3.0 * f64::from(windows));

    stage
        .step("Glaze", format!("Every piece becomes a raised band of {width} mm on the wall, exactly along its line."));
    let shapes = &mut stage.shapes;
    let mut around = Vec::new();
    for piece in [below, between, above].concat() {
        let (from, z) = (piece.start_point(), piece.start_point().z);
        let turned_by = from.y.atan2(from.x);
        let sweep = [turned_by, turned_by + (piece.length() / radius).min(TAU)];
        around.push(band(shapes, radius, THICK, [z - width / 2.0, z + width / 2.0], sweep)?);
    }
    let mut upright = Vec::new();
    for piece in &up {
        let (from, to) = (piece.start_point(), piece.end_point());
        let angle = from.y.atan2(from.x);
        let sweep = [angle - 0.4 * width / radius, angle + 0.4 * width / radius];
        upright.push(band(shapes, radius, THICK - 0.2, [from.z, to.z], sweep)?);
    }
    // The bands have a width: at a window their corners would stand into it, and where two cross, one gives way.
    let drills: Vec<&Body> = drills.iter().collect();
    let around = cut(shapes, &together(&around)?, &drills)?;
    let upright = cut(shapes, &together(&upright)?, &drills)?;
    let upright = cut(shapes, &upright, &[&around])?;
    stage.show("Lantern", Look::White, holed)?;
    stage.show("Rings around", Look::Copper, around)?;
    stage.show("Lines up", Look::Blue, upright)?;

    stage.step("Candle", "A tea light stands on the floor.");
    let cup = raise(&mut stage.shapes, &level(WALL), &[circle(Vec3::ZERO, 19.0), round_hole(Vec3::ZERO, 17.5)], 14.0)?;
    let wax = raise(&mut stage.shapes, &level(WALL), &[circle(Vec3::ZERO, 17.5)], 11.0)?;
    stage.show("Cup of the tea light", Look::Aluminium, cup)?;
    stage.show("Wax", Look::Yellow, wax)
}

/// A band that lies on the wall: between two heights and two angles.
fn band(shapes: &mut Shapes, radius: f64, thick: f64, [low, high]: [f64; 2], [start, end]: [f64; 2]) -> Result<Body> {
    let out = radius + thick;
    let border = polygon(&[at(radius, low), at(out, low), at(out, high), at(radius, high)])?;
    turn(shapes, border, start, end)
}

/// An outline in (radius, height), turned around the z axis.
fn turn(shapes: &mut Shapes, border: Border, start: f64, end: f64) -> Result<Body> {
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place: upright, borders: &[border], axis, start, end, solid: true })
}

/// The wall with its floor, turned around the z axis.
fn turned(shapes: &mut Shapes, radius: f64, height: f64) -> Result<Body> {
    let inside = radius - WALL;
    let border = polygon(&[
        at(0.0, 0.0),
        at(radius, 0.0),
        at(radius, height),
        at(inside, height),
        at(inside, WALL),
        at(0.0, WALL),
    ])?;
    turn(shapes, border, 0.0, TAU)
}

/// The face of the body that holds a point.
fn face_at(shapes: &Shapes, body: &Body, parts: &Topology, p: Vec3) -> Result<u32> {
    let on = |&face: &u32| face_place(shapes, body, parts, face, p).is_ok();
    (0..parts.faces.len() as u32).find(on).ok_or_else(|| Error::broken("a place beside the pot"))
}
