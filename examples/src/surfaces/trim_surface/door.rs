// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A car door skin: a damaged panel, the same panel repaired and the raw press blank, side by side.

use crate::draw::{arc, at, border, circle, line, polygon, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3, measure, moved,
    sketch::Border,
    solid::{End, Extrude, cone, extrude},
    surface::{Cutter, Keep, Untrim, trim, untrim},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "door",
    name: "Car door skin",
    about: "A car door skin with holes punched in it by mistake, and the same skin whole again. Untrim takes away only \
            the damage and leaves the window and the handle opening. Untrim of all borders gives back the plain curved \
            blank from which such a skin is pressed.",
    look_at: "Compare the three from left to right: damaged, repaired, blank. Punch more holes, or let the repair \
              close every hole, designed ones too.",
    variants: &[
        "trim by a plane, a surface, a body or a sketch, and pick the pieces",
        "take away holes and outer borders (untrim)",
        "cut by several solids, together or in turn",
    ],
    settings: &[
        Setting::count("punctures", "Punctures in the damaged door", 4, 1, 5),
        Setting::length("size", "Size of the punctures", 40.0, 20.0, 55.0),
        Setting::choice("repair", "What the repair closes", &["the damage only", "every hole"]),
        Setting::length("margin", "Margin of the blank", 60.0, 20.0, 120.0),
    ],
    build,
};

/// The radius of the bend of the door, and the height at which it bulges most.
const BEND: f64 = 1400.0;
const WAIST: f64 = 450.0;
/// How far apart the three doors stand.
const APART: f64 = 1220.0;
/// The door reaches this far to the front and to the back, and from this height to that.
const LONG: f64 = 540.0;
const BOTTOM: f64 = 40.0;
const TOP: f64 = 960.0;

/// Where the punctures go, in the front view, and how large each is beside the chosen size.
const HITS: [(f64, f64, f64); 5] =
    [(-280.0, 320.0, 1.0), (90.0, 220.0, 1.25), (-60.0, 480.0, 0.7), (300.0, 260.0, 0.85), (-330.0, 130.0, 0.6)];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (punctures, size) = (values.count("punctures")? as usize, values.number("size")?);
    let margin = values.number("margin")?;
    // The plane of a sketch that stands before the door: x goes to the right and y goes up
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };

    stage.step("Curved sheet", "A wide bend of 1400 mm radius, drawn from the side and raised along the car.");
    // In this plane x is the depth of the car and y is the height
    let side = Frame { origin: Vec3::X * -650.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let bend = border([arc(at(BEND, WAIST), BEND, PI - 0.5, PI + 0.5)]);
    let step = Extrude { place: side, borders: &[bend], start: 0.0, end: 1300.0, taper: [0.0; 2], solid: false };
    let sheet = extrude(&mut stage.shapes, &step)?;
    stage.before("Curved sheet", sheet.clone())?;

    stage.step("Door shape", "A sketch of the door cuts it out. A second one cuts the window and the handle opening.");
    let shape = [outline()?];
    let door = trim(&mut stage.shapes, &sheet, &[Cutter::Sketch { place: &front, chains: &shape }], &Keep::Back)?;
    let openings = openings()?;
    let cut = [Cutter::Sketch { place: &front, chains: &openings }];
    let door = trim(&mut stage.shapes, &door, &cut, &Keep::Front)?;
    let designed = measure(&stage.shapes, &door)?.area;

    stage.step("Damage", format!("{punctures} round punches go through the skin, all at the same time."));
    let mut punches = Vec::new();
    for (x, z, share) in &HITS[..punctures] {
        let radius = size * share;
        let from = End { centre: Vec3::new(*x, -200.0, *z), radius };
        let to = End { centre: Vec3::new(*x, 250.0, *z), radius };
        punches.push(cone(&mut stage.shapes, from, to)?);
    }
    let cutters: Vec<Cutter> = punches.iter().map(Cutter::Body).collect();
    let damaged = trim(&mut stage.shapes, &door, &cutters, &Keep::Outside)?;
    for (number, punch) in punches.into_iter().enumerate() {
        stage.tool(format!("Punch {}", number + 1), punch)?;
    }
    stage.show("Damaged door", Look::Red, damaged.clone())?;
    // The same grip on both doors. It stands a little before the skin.
    let grip = [rounded_rectangle(at(285.0, 508.0), at(425.0, 542.0), 16.0)?];
    let step = Extrude { place: front, borders: &grip, start: 6.0, end: 24.0, taper: [0.0; 2], solid: true };
    let grip = extrude(&mut stage.shapes, &step)?;
    stage.show("Handle of the damaged door", Look::Black, grip.clone())?;

    stage.step(
        "Repair",
        "Untrim gives the face its holes back as surface. A point at each puncture picks just those holes.",
    );
    let parts = topology(&stage.shapes, &damaged)?;
    let places: Vec<Vec3> = HITS[..punctures].iter().map(|(x, z, _)| Vec3::new(*x, depth(*z), *z)).collect();
    let all = values.choice("repair")? == "every hole";
    let what = if all { Untrim::Holes } else { Untrim::HolesAt(&places) };
    let repaired = untrim(&mut stage.shapes, &damaged, &parts, 0, &what)?;
    let area = measure(&stage.shapes, &repaired)?.area;
    if all {
        let parts = topology(&stage.shapes, &door)?;
        let closed = untrim(&mut stage.shapes, &door, &parts, 0, &Untrim::Holes)?;
        let expected = measure(&stage.shapes, &closed)?.area;
        stage.proof("Area with every hole closed", area, "mm²", expected);
    } else {
        stage.proof("Area of the repaired door, as before the damage", area, "mm²", designed);
    }
    let repaired = beside(stage, &repaired, 1.0)?;
    stage.show("Repaired door", Look::Blue, repaired)?;
    let grip = beside(stage, &grip, 1.0)?;
    stage.show("Handle of the repaired door", Look::Black, grip)?;

    stage.step(
        "Press blank",
        format!("Untrim of all borders gives the plain curved rectangle back, here {margin} mm larger on each side."),
    );
    let blank = untrim(&mut stage.shapes, &damaged, &parts, 0, &Untrim::All { beyond: margin })?;
    // Along the bend the blank reaches as far as the door does, and along the car too
    let angle = |z: f64| ((z - WAIST) / BEND).asin();
    let expected = (BEND * (angle(TOP) - angle(BOTTOM)) + 2.0 * margin) * (2.0 * LONG + 2.0 * margin);
    let area = measure(&stage.shapes, &blank)?.area;
    stage.proof("Area of the blank", area, "mm²", expected);
    let blank = beside(stage, &blank, 2.0)?;
    stage.show("Press blank", Look::Aluminium, blank)
}

/// Where the skin lies at this height.
fn depth(z: f64) -> f64 {
    BEND - (BEND * BEND - (z - WAIST) * (z - WAIST)).sqrt()
}

/// The body moved this many places to the right.
fn beside(stage: &mut Stage, body: &Body, places: f64) -> Result<Body> {
    let aside = Matrix { origin: Vec3::X * (APART * places), ..Matrix::IDENTITY };
    moved(&mut stage.shapes, body, &aside)
}

/// The outline of the door in the front view. The front of the car is on the left, where the window slants.
fn outline() -> Result<Border> {
    Ok(border([
        line(at(-LONG + 80.0, BOTTOM), at(LONG - 80.0, BOTTOM))?,
        arc(at(LONG - 80.0, BOTTOM + 80.0), 80.0, -PI / 2.0, 0.0),
        line(at(LONG, BOTTOM + 80.0), at(LONG, TOP - 60.0))?,
        arc(at(LONG - 60.0, TOP - 60.0), 60.0, 0.0, PI / 2.0),
        line(at(LONG - 60.0, TOP), at(-170.0, TOP))?,
        line(at(-170.0, TOP), at(-LONG, 600.0))?,
        line(at(-LONG, 600.0), at(-LONG, BOTTOM + 80.0))?,
        arc(at(-LONG + 80.0, BOTTOM + 80.0), 80.0, PI, 1.5 * PI),
    ]))
}

/// The window, the handle opening and the lock.
fn openings() -> Result<[Border; 3]> {
    Ok([
        polygon(&[at(-430.0, 610.0), at(470.0, 610.0), at(470.0, 890.0), at(-150.0, 890.0)])?,
        rounded_rectangle(at(270.0, 500.0), at(440.0, 550.0), 24.0)?,
        circle(at(470.0, 470.0), 14.0),
    ])
}
