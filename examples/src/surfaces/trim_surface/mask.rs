// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A welding mask: a half round wall of surface, cut by a sketch, a plane, a curved surface and round drills.

use crate::draw::{arc, at, border, line, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, measure, moved,
    sketch::Border,
    solid::{End, Extrude, cone, extrude, torus},
    surface::{Cutter, Keep, offset, trim},
    topology, turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "mask",
    name: "Welding mask",
    about: "A mask shell cut out of a half round wall of surface. A sketch gives its outline and its window, a curved \
            surface parts the two colours, round drills cut the air holes all at once and a plane cuts the top off \
            flat. The piece cut out of the window becomes the tinted glass that flips up.",
    look_at: "Move the flip of the glass: it is the very piece that was cut from the window. Switch on the outline, the drills and the \
              curved surface to see what cut where.",
    variants: &[
        "trim by a plane, a surface, a body or a sketch, and pick the pieces",
        "cut by several solids, together or in turn",
    ],
    settings: &[
        Setting::angle("flip", "Glass flipped up", 80.0, 0.0, 95.0),
        Setting::length("width", "Width of the window", 116.0, 90.0, 130.0),
        Setting::count("holes", "Air holes in each row", 4, 2, 5),
        Setting::length("crown", "Height of the flat top", 292.0, 270.0, 300.0),
    ],
    build,
};

/// The radius of the shell, and the lower and upper side of the window.
const R: f64 = 120.0;
const SILL: f64 = 172.0;
const HEAD: f64 = 228.0;
const CORNER: f64 = 12.0;
/// The radius of an air hole.
const HOLE: f64 = 5.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (half, holes) = (values.number("width")? / 2.0, values.count("holes")?);
    // The plane of a sketch that stands before the mask: x goes to the right and y goes up
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };

    stage.step("Half round wall", "A part of a circle of 240 mm raised 320 mm as a surface.");
    let round = border([arc(Vec3::ZERO, R, -PI / 2.0 - 1.4, -PI / 2.0 + 1.4)]);
    let wall = raise(&mut stage.shapes, Frame::WORLD, round, 0.0, 320.0)?;
    stage.before("Half round wall", wall.clone())?;

    stage.step("Outline", "The outline of the mask is drawn in the front view. What lies inside is kept.");
    let chains = [outline()?];
    let sketch = [Cutter::Sketch { place: &front, chains: &chains }];
    let shell = trim(&mut stage.shapes, &wall, &sketch, &Keep::Back)?;
    let drawn = raise(&mut stage.shapes, front, chains[0].clone(), 150.0, 151.5)?;
    stage.tool("Sketch of the outline", drawn)?;

    stage.step("Flat top", "A level plane cuts the crown off. The piece below it is kept.");
    let crown = Frame { origin: Vec3::Z * values.number("crown")?, ..Frame::WORLD };
    let shell = trim(&mut stage.shapes, &shell, &[Cutter::Plane(&crown)], &Keep::Back)?;

    stage.step("Window", "A second sketch cuts the window. The outer piece stays on the mask.");
    let pane = [rounded_rectangle(at(-half, SILL), at(half, HEAD), CORNER)?];
    let cut = [Cutter::Sketch { place: &front, chains: &pane }];
    let open = trim(&mut stage.shapes, &shell, &cut, &Keep::Front)?;
    let whole = measure(&stage.shapes, &shell)?.area;
    let rest = measure(&stage.shapes, &open)?.area;
    stage.proof("Area of the window", whole - rest, "mm²", window_area(half));
    let drawn = raise(&mut stage.shapes, front, pane[0].clone(), 146.0, 147.5)?;
    stage.tool("Sketch of the window", drawn)?;

    stage.step("Two colours", "A curved surface runs through the mask. The piece below it and the rest are kept.");
    let way = border([arc(at(0.0, 250.0), 150.0, -PI / 2.0 - 0.95, -PI / 2.0 + 0.95)]);
    let wave = raise(&mut stage.shapes, front, way, 20.0, 140.0)?;
    stage.tool("Curved surface between the colours", wave.clone())?;
    let knife = [Cutter::Body(&wave)];
    let chin = [Vec3::new(0.0, -R, 40.0)];
    let lower = trim(&mut stage.shapes, &open, &knife, &Keep::At(&chin))?;
    let upper = trim(&mut stage.shapes, &open, &knife, &Keep::Without(&chin))?;
    let both = measure(&stage.shapes, &lower)?.area + measure(&stage.shapes, &upper)?.area;
    stage.proof("Both colours together", both, "mm²", rest);

    stage.step("Air holes", format!("Two rows of {holes} round drills before the chin cut all at once."));
    let mut drills = Vec::new();
    let mut taken = 0.0;
    for row in 0..2 {
        for number in 0..holes {
            let x = (f64::from(number) - f64::from(holes - 1) / 2.0) * 17.0;
            let z = 52.0 + 18.0 * f64::from(row);
            let from = End { centre: Vec3::new(x, -R - 20.0, z), radius: HOLE };
            let to = End { centre: Vec3::new(x, -R + 40.0, z), radius: HOLE };
            drills.push(cone(&mut stage.shapes, from, to)?);
            taken += hole_area(x);
        }
    }
    let cutters: Vec<Cutter> = drills.iter().map(Cutter::Body).collect();
    let before = measure(&stage.shapes, &lower)?.area;
    let lower = trim(&mut stage.shapes, &lower, &cutters, &Keep::Outside)?;
    let after = measure(&stage.shapes, &lower)?.area;
    stage.proof("Area after the air holes", after, "mm²", before - taken);
    for (number, drill) in drills.into_iter().enumerate() {
        stage.tool(format!("Drill {}", number + 1), drill)?;
    }
    stage.show("Mask", Look::Blue, upper)?;
    stage.show("Chin", Look::Yellow, lower)?;

    stage.step("Glass", "The piece that the window sketch took is picked, set 7 mm out and flipped up on two pins.");
    let pane_piece = trim(&mut stage.shapes, &shell, &cut, &Keep::Back)?;
    let hinge = Vec3::new(0.0, -(R * R - half * half).sqrt() - 9.0, HEAD + 6.0);
    let flip = turn(&Axis { origin: hinge, direction: Vec3::X }, -values.angle("flip")?)?;
    let glass = out(&mut stage.shapes, &pane_piece, 7.0)?;
    let glass = moved(&mut stage.shapes, &glass, &flip)?;
    stage.show("Glass", Look::Copper, glass)?;
    let rim = [rounded_rectangle(at(-half - 9.0, SILL - 9.0), at(half + 9.0, HEAD + 9.0), CORNER + 9.0)?];
    let larger = [Cutter::Sketch { place: &front, chains: &rim }];
    let frame = trim(&mut stage.shapes, &wall, &larger, &Keep::Back)?;
    let frame = trim(&mut stage.shapes, &frame, &cut, &Keep::Front)?;
    let frame = out(&mut stage.shapes, &frame, 7.0)?;
    let frame = moved(&mut stage.shapes, &frame, &flip)?;
    stage.show("Glass frame", Look::Black, frame)?;

    stage.step("Pins and headband", "Two pins carry the glass, and a band holds the mask on the head.");
    for (side, name) in [(-1.0, "Left pin"), (1.0, "Right pin")] {
        let x = side * (half + 9.0);
        let from = End { centre: Vec3::new(x, hinge.y, hinge.z), radius: 7.0 };
        let to = End { centre: Vec3::new(x + side * 9.0, hinge.y, hinge.z), radius: 7.0 };
        let pin = cone(&mut stage.shapes, from, to)?;
        stage.show(name, Look::Steel, pin)?;
    }
    let around = Axis { origin: Vec3::new(0.0, -22.0, 246.0), direction: Vec3::Z };
    let band = torus(&mut stage.shapes, &around, 84.0, 5.0)?;
    stage.show("Headband", Look::Grey, band)
}

/// The outline in the front view: a narrow chin, wide cheeks and a high round brow.
fn outline() -> Result<Border> {
    Ok(border([
        line(at(-50.0, 18.0), at(50.0, 18.0))?,
        line(at(50.0, 18.0), at(108.0, 130.0))?,
        line(at(108.0, 130.0), at(108.0, 225.0))?,
        arc(at(0.0, 225.0), 108.0, 0.0, PI),
        line(at(-108.0, 225.0), at(-108.0, 130.0))?,
        line(at(-108.0, 130.0), at(-50.0, 18.0))?,
    ]))
}

/// An outline raised: closed ones to a thin solid, so that one sees the sketch, and a single curve to a wall of
/// surface.
fn raise(shapes: &mut Shapes, place: Frame, way: Border, start: f64, end: f64) -> Result<Body> {
    let solid = way.len() > 1;
    extrude(shapes, &Extrude { place, borders: &[way], start, end, taper: [0.0; 2], solid })
}

/// All faces of a surface body moved outwards.
fn out(shapes: &mut Shapes, sheet: &Body, by: f64) -> Result<Body> {
    let parts = topology(shapes, sheet)?;
    let all: Vec<u32> = (0..parts.faces.len() as u32).collect();
    offset(shapes, sheet, &parts, &all, by)
}

/// The area of the wall behind the window. Seen from the front, a strip at x of the width dx is
/// R / sqrt(R^2 - x^2) dx wide on the wall. The straight middle gives an angle, the round corners are added up.
fn window_area(half: f64) -> f64 {
    let straight = half - CORNER;
    let middle = R * (straight / R).asin() * (HEAD - SILL);
    let corners = sum(0.0, PI / 2.0, |t| {
        let x = straight + CORNER * t.sin();
        let high = HEAD - SILL - 2.0 * CORNER * (1.0 - t.cos());
        high * R / (R * R - x * x).sqrt() * CORNER * t.cos()
    });
    2.0 * (middle + corners)
}

/// The area that a drill from the front takes from the wall, when it points at x.
fn hole_area(x: f64) -> f64 {
    sum(-PI / 2.0, PI / 2.0, |t| {
        let at = x + HOLE * t.sin();
        2.0 * HOLE * HOLE * t.cos().powi(2) * R / (R * R - at * at).sqrt()
    })
}

/// An integral by the middle of many small steps.
fn sum(from: f64, to: f64, of: impl Fn(f64) -> f64) -> f64 {
    let steps = 4000;
    let width = (to - from) / f64::from(steps);
    (0..steps).map(|i| of(from + (f64::from(i) + 0.5) * width)).sum::<f64>() * width
}
