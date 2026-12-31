// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pump cover gasket drawn with mistakes: overshooting corners, holes over each other and over the edge.

use super::damage::{borders, repaired, shifted, volume};
use crate::draw::{at, dots, level, polygon, raise, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    curve::Segment,
    file::exact,
    repair::{Kind, Limits, heal, look},
    sketch::Border,
    surface::Surface,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "gasket",
    name: "Gasket whose outlines cross themselves",
    about: "The outline of a pump cover gasket was drawn carelessly: its sides shoot past the corners, two screw holes \
            lie over each other and one reaches over the edge. No part can be cut from \
            that. The repair takes the outlines apart where they cross and makes a sound face of them.",
    look_at: "Left: the lines as they were drawn, with a red dot at every place where they cross. Right: the gasket, \
              2 mm thick, made of the repaired outlines. Move the settings and watch the two holes become one slot.",
    variants: &["outlines that cross themselves"],
    settings: &[
        Setting::length("overshoot", "How far the sides shoot past the corners", 5.0, 2.0, 6.0),
        Setting::length("gap", "Distance of the two holes over each other", 6.0, 4.0, 8.0),
        Setting::switch("edge", "A hole reaches over the upper edge", true),
        Setting::switch("window", "The sides of the window shoot past, too", true),
    ],
    build,
};

/// The outline of the gasket, against the clock.
const OUTLINE: [[f64; 2]; 8] = [
    [-44.0, -30.0],
    [44.0, -30.0],
    [58.0, -16.0],
    [58.0, 16.0],
    [44.0, 30.0],
    [-44.0, 30.0],
    [-58.0, 16.0],
    [-58.0, -16.0],
];
/// The corners where the sides shoot past.
const PAST: [usize; 4] = [0, 1, 4, 5];
/// Radius of the bore, of the screw holes, and the thickness.
const BORE: f64 = 17.0;
const SCREW: f64 = 5.0;
const THICK: f64 = 2.0;
/// The window: half its width and height, and its middle.
const WINDOW: [f64; 3] = [8.0, 13.0, -36.0];

/// A closed outline whose sides shoot past the chosen corners and come back: a small loop beside each of them.
fn overshot(corners: &[Vec3], which: &[usize], by: f64) -> Result<Vec<Segment>> {
    let count = corners.len();
    let mut points = Vec::new();
    for (i, &v) in corners.iter().enumerate() {
        let back = (corners[(i + count - 1) % count] - v).unit();
        let on = (corners[(i + 1) % count] - v).unit();
        match back.zip(on) {
            Some((back, on)) if which.contains(&i) && by > 0.0 => points.extend([v - back * by, v - on * by]),
            _ => points.push(v),
        }
    }
    Ok(pieces(polygon(&points)?))
}

fn pieces(ring: Border) -> Vec<Segment> {
    ring.into_iter().map(|(_, piece)| piece).collect()
}

/// The lines as they were drawn: the outline, then the holes, which run with the clock.
fn drawn(past: f64, apart: f64, edge: bool, window: bool) -> Result<Vec<Vec<Segment>>> {
    let [w, h, x] = WINDOW;
    let square = [at(x - w, -h), at(x - w, h), at(x + w, h), at(x + w, -h)];
    let shoot = if window { past } else { 0.0 };
    let outline = overshot(&OUTLINE.map(|[x, y]| at(x, y)), &PAST, past)?;
    let mut rings = vec![outline, pieces(round_hole(Vec3::ZERO, BORE)), overshot(&square, &[0, 1, 2, 3], shoot)?];
    rings.extend([-apart / 2.0, apart / 2.0].map(|d| pieces(round_hole(at(36.0 + d, 0.0), SCREW))));
    rings.extend([(36.0, -20.0), (-36.0, -20.0)].map(|(x, y)| pieces(round_hole(at(x, y), SCREW))));
    let top = if edge { 29.0 } else { 23.5 };
    rings.push(pieces(round_hole(at(0.0, top), SCREW)));
    Ok(rings)
}

/// The drawing as the file holds it: one flat face whose loops cross.
fn file(rings: &[Vec<Segment>]) -> exact::Body {
    let mut body = exact::Body { shells: vec![exact::Shell { closed: false, faces: vec![0] }], ..Default::default() };
    let mut loops = Vec::new();
    for ring in rings {
        let first = body.corners.len() as u32;
        body.corners.extend(ring.iter().map(Segment::start_point));
        let mut sides = Vec::new();
        for (i, curve) in ring.iter().enumerate() {
            let next = first + ((i + 1) % ring.len()) as u32;
            body.edges.push(exact::Edge { curve: curve.clone(), start: first + i as u32, end: next });
            sides.push(exact::Side { edge: body.edges.len() as u32 - 1, forward: true });
        }
        loops.push(exact::Loop::Edges(sides));
    }
    let surface = Surface::Plane { frame: Frame::WORLD };
    body.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: false, loops });
    body
}

/// The area of the gasket that was meant, in closed form.
fn area(apart: f64, edge: bool) -> f64 {
    // The octagon: a rectangle of 116 x 60 without four corners of 14 x 14
    let outline = 116.0 * 60.0 - 4.0 * 14.0 * 14.0 / 2.0;
    let [w, h, _] = WINDOW;
    let disc = PI * SCREW * SCREW;
    // Two holes over each other: both discs without the lens that they share
    let half = (apart / 2.0 / SCREW).acos();
    let lens = 2.0 * SCREW * SCREW * half - apart * SCREW * half.sin();
    // Over the edge 1 mm from it only the part below counts
    let cap = SCREW * SCREW * (1.0f64 / SCREW).acos() - (SCREW * SCREW - 1.0).sqrt();
    let top = if edge { disc - cap } else { disc };
    outline - PI * BORE * BORE - 4.0 * w * h - (2.0 * disc - lens) - 2.0 * disc - top
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (past, apart) = (values.number("overshoot")?, values.number("gap")?);
    let (edge, window) = (values.is_on("edge")?, values.is_on("window")?);
    let (left, right) = (Vec3::new(-66.0, 0.0, 0.0), Vec3::new(66.0, 0.0, 0.0));

    stage.step("Drawing", "The lines of a gasket, 116 x 60 mm, as they come from the file: they cross each other.");
    let rings = drawn(past, apart, edge, window)?;
    let file = file(&rings);
    let lines: Vec<&Segment> = rings.iter().flatten().collect();
    let lines = wires(&mut stage.shapes, lines, 1.0)?;
    let lines = shifted(&mut stage.shapes, &lines, left)?;
    stage.show("Lines as they were drawn", Look::Black, lines)?;
    let limits = Limits::car_industry(2.0);
    let found = look(&file, &limits)?;
    let crossings: Vec<Vec3> =
        found.iter().filter(|fault| fault.kind == Kind::Crossing).map(|fault| fault.place + left).collect();
    let marks = dots(&mut stage.shapes, &crossings, 3.4)?;
    stage.show("Where they cross", Look::Red, marks)?;
    stage.note("Crossings found", crossings.len() as f64, "");

    stage.step(
        "Repair",
        "Heal cuts off the loops past the corners and makes one border of holes over each other or the edge.",
    );
    let healed = heal(&mut stage.shapes, &file, &limits)?;
    stage.note("Repairs of crossing outlines", repaired(&healed, Kind::Crossing), "");
    stage.note("Farthest that an edge was moved", healed.moved(), "mm");
    let flat = healed.parts.into_iter().next().ok_or_else(|| echoes_kernel::Error::broken("nothing is left"))?;

    stage.step("Gasket", "The repaired outlines, pushed up by 2 mm, are a part that can be cut.");
    let sides = borders(&flat.faces, 0);
    let body = raise(&mut stage.shapes, &level(0.0), &sides, THICK)?;
    let own = volume(&stage.shapes, &body)?;
    stage.proof("Volume of the gasket", own, "mm³", area(apart, edge) * THICK);
    stage.proof("Faces of the repaired drawing", flat.faces.faces.len() as f64, "", 1.0);
    let shown = shifted(&mut stage.shapes, &body, right)?;
    stage.show("Gasket", Look::Green, shown)
}
