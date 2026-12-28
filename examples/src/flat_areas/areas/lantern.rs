// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lantern drawn as a frame of lines in space: the kernel finds the planes and the areas in them.

use crate::draw::{circle, level, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3, join,
    sketch::{Corners, Drawing, areas, offset_areas, shapes},
    solid::{sphere, torus},
};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "lantern",
    name: "Lantern drawn in space",
    about: "The sketch is only a cage of straight lines in space, as one would bend it from wire. The operation finds \
            each plane that holds a closed loop of these lines and gives the areas in it, with their place. So every \
            leaning side becomes a pane of glass and every slope of the roof a sheet of copper.",
    look_at: "No side is parallel to the plane of the sketch, but for the floor. Change the number of sides or how far \
              they lean, and new panes appear in the new planes.",
    variants: &["curves beside the plane of the sketch", "lines"],
    settings: &[
        Setting::count("sides", "Sides", 6, 4, 9),
        Setting::length("foot", "Radius at the foot", 34.0, 24.0, 50.0),
        Setting::length("shoulder", "Radius below the roof", 52.0, 34.0, 64.0),
        Setting::length("roof", "Height of the roof", 38.0, 16.0, 60.0),
        Setting::length("float", "Panes off the frame", 0.0, 0.0, 30.0),
    ],
    build,
};

/// The heights of the bars across the sides: foot, upper bar and shoulder.
const HEIGHTS: [f64; 3] = [0.0, 84.0, 110.0];
/// The radius of the frame bars, and the gap between their middle and a pane.
const BAR: f64 = 2.4;
const GAP: f64 = 2.8;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let sides = values.count("sides")?;
    let (foot, shoulder, roof) = (values.number("foot")?, values.number("shoulder")?, values.number("roof")?);

    stage.step("Lines in space", "Posts that lean outwards, three rings around them, and rafters up to one point.");
    let mut cage = Drawing::default();
    let place = |side: u32, height: f64| {
        let radius = foot + (shoulder - foot) * height / HEIGHTS[2];
        let angle = TAU * (f64::from(side) + 0.5) / f64::from(sides) - TAU / 4.0;
        Vec3::new(radius * angle.cos(), radius * angle.sin(), height)
    };
    let top = Vec3::Z * (HEIGHTS[2] + roof);
    for side in 0..sides {
        shapes::line(&mut cage, place(side, HEIGHTS[0]), place(side, HEIGHTS[2]))?;
        shapes::line(&mut cage, place(side, HEIGHTS[2]), top)?;
        for height in HEIGHTS {
            shapes::line(&mut cage, place(side, height), place((side + 1) % sides, height))?;
        }
    }

    stage.step(
        "Areas in space",
        "Each side gives two areas, each slope of the roof one. Level rings enclose areas as well.",
    );
    let found = areas(&cage)?;
    // A side is a trapezoid between two edges of the rings; its height leans with it.
    let edge = |radius: f64| 2.0 * radius * (TAU / 2.0 / f64::from(sides)).sin();
    let flat = |radius: f64| radius * (TAU / 2.0 / f64::from(sides)).cos();
    let side = (edge(foot) + edge(shoulder)) / 2.0 * HEIGHTS[2].hypot(flat(shoulder) - flat(foot));
    let slope = edge(shoulder) / 2.0 * roof.hypot(flat(shoulder));
    let upright = found.iter().filter(|area| !is_level(&area.place));
    stage.proof("Glass and roof", upright.map(|area| area.size).sum(), "mm²", (side + slope) * f64::from(sides));

    stage.step("Panes", "Each area, a little smaller, becomes a sheet of 1.6 mm in its own plane.");
    let float = values.number("float")?;
    let mut number = 0;
    for area in found.iter().filter(|area| !is_level(&area.place)) {
        let height = area.place.point(area.centre).z;
        let (what, look) = match height {
            z if z > HEIGHTS[2] => ("Roof", Look::Copper),
            z if z > HEIGHTS[1] => ("Coloured pane", Look::Red),
            _ => ("Pane", Look::Clear),
        };
        for small in offset_areas(std::slice::from_ref(area), -GAP, Corners::Sharp)? {
            // The plane may look inwards or outwards.
            let middle = small.place.point(small.centre);
            let out = if small.place.z.dot(middle - Vec3::Z * 70.0) > 0.0 { 1.0 } else { -1.0 };
            let place = Frame { origin: small.place.point(Vec3::Z * (out * float - 0.8)), ..small.place };
            let sheet = raise(&mut stage.shapes, &place, &small.borders, 1.6)?;
            number += 1;
            stage.show(format!("{what} {number}"), look, sheet)?;
        }
    }

    stage.step("Frame", "Round bars along the lines, with balls where they meet and a ring to hang it up.");
    let mut bars = Vec::new();
    let mut knots = BTreeSet::new();
    for number in 0..cage.curves.len() as u32 {
        let bar = cage.segment(number)?;
        bars.push(rod(&mut stage.shapes, bar.start_point(), bar.end_point(), BAR)?);
        for end in [bar.start_point(), bar.end_point()] {
            // Lines that meet have points of their own there; one ball is enough.
            if knots.insert([end.x, end.y, end.z].map(|x| (x * 1e3).round() as i64)) {
                bars.push(sphere(&mut stage.shapes, end, BAR * 1.35)?);
            }
        }
    }
    let ring = Axis { origin: top + Vec3::Z * 9.0, direction: Vec3::Y };
    bars.push(torus(&mut stage.shapes, &ring, 7.5, 1.6)?);
    let frame = join(&stage.shapes, &bars.iter().collect::<Vec<_>>())?;
    stage.show("Frame", Look::Black, frame)?;

    stage.step("Floor and candle", "The lowest ring is an area in the plane of the sketch. It carries the candle.");
    let floor = found.iter().find(|area| is_level(&area.place) && area.place.point(area.centre).z.abs() < 1e-6);
    let floor = floor.ok_or_else(|| Error::broken("the lantern has no floor"))?;
    for small in offset_areas(std::slice::from_ref(floor), -GAP, Corners::Sharp)? {
        let body = raise(&mut stage.shapes, &Frame { origin: Vec3::Z * -1.0, ..small.place }, &small.borders, 2.0)?;
        stage.show("Floor", Look::Brass, body)?;
    }
    let wax = raise(&mut stage.shapes, &level(1.5), &[circle(Vec3::ZERO, 11.0)], 44.0)?;
    stage.show("Candle", Look::White, wax)
}

fn is_level(place: &Frame) -> bool {
    place.z.x.hypot(place.z.y) < 1e-9
}
