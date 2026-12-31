// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An arched greenhouse whose hoops and bars are lines of its roof, kept as places and found again on a larger house.

use crate::draw::{at, border, line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Topology, Vec3,
    curve::{Curve, Segment, Spline, face_lines_at, face_place},
    cut, moved,
    solid::{Extrude, extrude},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "grow_tunnel",
    name: "Greenhouse with hoops and bars",
    about: "A small model and a larger house with the same arched roof. Its hoops and bars are lines of the roof. \
            Their places were chosen on the model and kept as two numbers each, over the arch and along the house.",
    look_at: "Change width, height or length of the house: every hoop and bar follows. The round vents in the ridge \
              divide the ridge bar and two hoops into pieces.",
    variants: &["line of constant parameter through a point of a face, linked to it"],
    settings: &[
        Setting::length("width", "Width of the house", 76.0, 62.0, 90.0),
        Setting::length("height", "Height of the house", 40.0, 30.0, 50.0),
        Setting::length("long", "Length of the house", 110.0, 90.0, 140.0),
        Setting::length("vent", "Size of a vent", 14.0, 8.0, 18.0),
        Setting::length("bar", "Thickness of a bar", 2.0, 1.4, 2.4),
    ],
    build,
};

/// The thickness of the roof.
const ROOF: f64 = 2.0;
const BAND: f64 = 1.6; // how far the hoops stand out of the roof
// Where the hoops stand along the house, and where the bars run over the arch.
const HOOPS: [f64; 5] = [0.04, 0.27, 0.5, 0.73, 0.96];
const BARS: [f64; 3] = [0.2, 0.5, 0.8];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, height) = (values.number("width")?, values.number("height")?);
    let (long, vent, bar) = (values.number("long")?, values.number("vent")? / 2.0, values.number("bar")?);

    stage.step("Model", "A small arched roof of 50 x 26 x 70 mm, the model on which the places are chosen.");
    let small = [50.0, 26.0, 70.0];
    let model = vault(&mut stage.shapes, [small[0], small[1]], [0.0, ROOF], [0.0, 1.0], [0.0, small[2]])?;
    let arch = arc_of(small[0], small[1], 0.0);
    let parts = topology(&stage.shapes, &model)?;
    let face = face_at(&stage.shapes, &model, &parts, on(&arch, 0.5, 0.5 * small[2]))?;
    let keep = |p: Vec3| face_place(&stage.shapes, &model, &parts, face, p);
    let hoops = HOOPS.iter().map(|&along| keep(on(&arch, 0.4, along * small[2]))).collect::<Result<Vec<_>>>()?;
    let bars = BARS.iter().map(|&over| keep(on(&arch, over, 0.4 * small[2]))).collect::<Result<Vec<_>>>()?;
    let lines = found(&stage.shapes, &model, &parts, face, [&hoops, &bars])?;
    let aside = Matrix { origin: Vec3::X * -(small[0] / 2.0 + width / 2.0 + 15.0), ..Matrix::IDENTITY };
    let [around, over] = frame(&mut stage.shapes, small, &lines, 1.2)?;
    for (name, look, body) in [
        ("Model", Look::Clear, model),
        ("Hoops of the model", Look::Red, around),
        ("Bars of the model", Look::Red, over),
    ] {
        let body = moved(&mut stage.shapes, &body, &aside)?;
        stage.show(name, look, body)?;
    }

    stage.step("House", format!("The same arch, {width} mm wide, {height} mm high and {long} mm long."));
    let house = vault(&mut stage.shapes, [width, height], [0.0, ROOF], [0.0, 1.0], [0.0, long])?;
    stage.before("House without vents", house.clone())?;

    stage.step("Vents", format!("Two round vents of {} mm are bored through the ridge.", 2.0 * vent));
    let arch = arc_of(width, height, 0.0);
    let top = arch.point(0.5).y;
    let mut drills = Vec::new();
    for share in [HOOPS[1], HOOPS[3]] {
        let from = Vec3::new(0.0, -share * long, top - 8.0);
        drills.push(rod(&mut stage.shapes, from, from + Vec3::Z * 16.0, vent)?);
    }
    let house = cut(&stage.shapes, &house, &drills.iter().collect::<Vec<_>>())?;

    stage.step("Hoops and bars", "The kept numbers of the model give the lines of the larger roof, cut at the vents.");
    let parts = topology(&stage.shapes, &house)?;
    let face = face_at(&stage.shapes, &house, &parts, on(&arch, 0.3, 0.5 * long))?;
    let [hoops, bars] = found(&stage.shapes, &house, &parts, face, [&hoops, &bars])?;
    let length = |pieces: &[Segment]| pieces.iter().map(Segment::length).sum::<f64>();
    let whole = arch.length(0.0, 1.0);
    let gap = arch.length(across(&arch, -vent), across(&arch, vent));
    let ridge: Vec<Segment> = bars.iter().filter(|piece| (piece.start_point().z - top).abs() < 1e-6).cloned().collect();
    stage.proof("Pieces of the ridge bar", ridge.len() as f64, "", 3.0);
    stage.proof("Ridge bar, the length without the vents", length(&ridge), "mm", long - 4.0 * vent);
    stage.proof("Pieces of all hoops", hoops.len() as f64, "", 7.0);
    stage.proof("All hoops, five arches without the two vents", length(&hoops), "mm", 5.0 * whole - 2.0 * gap);
    stage.proof("All bars, three lengths without the two vents", length(&bars), "mm", 3.0 * long - 4.0 * vent);

    let [around, over] = frame(&mut stage.shapes, [width, height, long], &[hoops, bars], bar)?;
    stage.show("House", Look::Clear, house)?;
    stage.show("Hoops", Look::Green, around)?;
    stage.show("Bars", Look::Wood, over)
}

/// The hoops as flat bands on the roof and the bars as rods resting on them, each as far as its line goes.
fn frame(
    shapes: &mut Shapes,
    [width, height, long]: [f64; 3],
    [hoops, bars]: &[Vec<Segment>; 2],
    bar: f64,
) -> Result<[Body; 2]> {
    let (wide, mut over) = (1.6 * bar, Vec::new());
    let mut around = Vec::new();
    for piece in hoops {
        // The parameter of a hoop is the one of the arch: the band runs over the same part of it.
        let along = -piece.start_point().y;
        let part = [piece.start.min(piece.end), piece.start.max(piece.end)];
        let place = [along - wide / 2.0, along + wide / 2.0];
        around.push(vault(shapes, [width, height], [-BAND, 0.0], part, place)?);
    }
    let outside = arc_of(width, height, -BAND);
    for piece in bars {
        // Which way over the arch the bar runs, and from there square to the band.
        let u = across(&arc_of(width, height, 0.0), piece.start_point().x);
        let [p, way, _] = outside.derivatives(u);
        let normal = Vec3::new(-way.y, 0.0, way.x) * (1.0 / way.x.hypot(way.y));
        let centre = Vec3::new(p.x, 0.0, p.y) + normal * (bar / 2.0);
        let [from, to] = [piece.start_point().y, piece.end_point().y];
        let [from, to] = [from.max(to).min(0.0), from.min(to).max(-long)];
        over.push(rod(shapes, centre + Vec3::Y * from, centre + Vec3::Y * to, bar / 2.0)?);
    }
    Ok([together(&around)?, together(&over)?])
}

/// The arch from foot to foot, this much inside. Its parameter runs from 0 to 1 whatever the sizes of the house.
fn arc_of(width: f64, height: f64, inside: f64) -> Spline {
    let (x, z) = (width / 2.0 - inside, height - inside);
    let points = [(-1.0, 0.0), (-1.0, 0.7), (0.0, 1.25), (1.0, 0.7), (1.0, 0.0)];
    let points = points.iter().map(|&(a, b)| at(a * x, b * z)).collect();
    Spline { degree: 3, knots: vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0], points, weights: Vec::new() }
}

/// The point of the outer arch at this parameter, so far along the house.
fn on(arch: &Spline, t: f64, along: f64) -> Vec3 {
    let p = arch.point(t);
    Vec3::new(p.x, -along, p.y)
}

/// The parameter of the arch above this x.
fn across(arch: &Spline, x: f64) -> f64 {
    let (mut low, mut high) = arch.domain();
    for _ in 0..60 {
        let half = (low + high) / 2.0;
        if arch.point(half).x < x { low = half } else { high = half }
    }
    low
}

/// A part of an arched roof over its two feet, from y = 0 towards -y: between two depths inside the arch, over a part of
/// the arch, and along a part of the house.
fn vault(
    shapes: &mut Shapes,
    [width, height]: [f64; 2],
    [shallow, deep]: [f64; 2],
    [from, to]: [f64; 2],
    [near, far]: [f64; 2],
) -> Result<Body> {
    let piece = |inside: f64| {
        let curve = Curve::Spline(std::sync::Arc::new(arc_of(width, height, inside)));
        Segment { curve, start: from, end: to }
    };
    let (out, within) = (piece(shallow), piece(deep));
    let back = Segment { start: to, end: from, ..out.clone() };
    let border = border([
        line(out.start_point(), within.start_point())?,
        within.clone(),
        line(within.end_point(), back.start_point())?,
        back,
    ]);
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let borders = [border];
    let step = Extrude { place: upright, borders: &borders, start: near, end: far, taper: [0.0; 2], solid: true };
    extrude(shapes, &step)
}

/// The outer face of the roof: the one that holds this point.
fn face_at(shapes: &Shapes, body: &Body, parts: &Topology, p: Vec3) -> Result<u32> {
    let on = |&face: &u32| face_place(shapes, body, parts, face, p).is_ok();
    (0..parts.faces.len() as u32).find(on).ok_or_else(|| Error::broken("a place beside the roof"))
}

/// The hoops through the first places and the bars through the second ones, cut to the face.
fn found(
    shapes: &Shapes,
    body: &Body,
    parts: &Topology,
    face: u32,
    [hoops, bars]: [&[[f64; 2]]; 2],
) -> Result<[Vec<Segment>; 2]> {
    let mut lines: [Vec<Segment>; 2] = Default::default();
    for (places, way) in [(hoops, 1), (bars, 0)] {
        for place in places {
            let pieces = face_lines_at(shapes, body, parts, face, *place)?.into_iter().nth(way);
            lines[1 - way].extend(pieces.ok_or_else(|| Error::broken("a face has two lines"))?);
        }
    }
    Ok(lines)
}
