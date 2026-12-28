// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Everything leans a little, so that it slips out of its mould: a sand castle and the mould that makes it.

use super::{PLAIN, up};
use crate::draw::{arc, at, border, circle, level, line, raise, rectangle, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    cut, join, measure, moved,
    sketch::Border,
    solid::{Extrusion, extrusion},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "sandcastle",
    name: "Sand castle and its mould",
    about: "A castle for the beach, and the mould that is lifted off it. Every wall is an outline pushed up while its \
            sides lean inwards, so nothing holds the sand back. The roofs are the same step with sides that lean so \
            much that they meet: in a tip over a circle, in a ridge over a rectangle.",
    look_at: "The mould is cut open: its hollow is the castle. Change the lean of the walls and the slope of the roofs, \
              and set the lift to 0 to close the mould.",
    variants: &[
        "with a taper: lines",
        "with a taper: arcs and circles",
        "with a taper: ellipses and splines",
        "with a taper: sides that vanish beside an arc or meet before the end, an arc that grows beyond a circle",
        "a different taper for single sides",
        "several areas with holes in one step, areas that touch",
    ],
    settings: &[
        Setting::angle("lean", "Lean of the walls", 5.0, 2.0, 8.0),
        Setting::angle("slope", "Slope of the roofs", 52.0, 35.0, 60.0),
        Setting::length("towers", "Height of the towers", 42.0, 34.0, 52.0),
        Setting::length("lift", "Lift of the mould", 95.0, 0.0, 140.0),
    ],
    build,
};

/// Where the walls and towers begin: the top of the hill.
const HILL: f64 = 8.0;
/// Half the length and half the width between the middles of the towers, and the radius of a tower at its foot.
const LONG: f64 = 54.0;
const WIDE: f64 = 36.0;
const TOWER: f64 = 14.0;
/// Half the thickness of the walls at their foot, and their height.
const WALL: f64 = 6.0;
const HIGH: f64 = 24.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, slope) = (values.angle("lean")?, values.angle("slope")?);
    let shapes = &mut stage.shapes.clone();
    // The walls lean by one angle, the roofs by another. Roofs end where their sides meet, whatever height is asked for.
    let walls = Extrusion { taper: [0.0, -lean], ..PLAIN };
    let roof = FRAC_PI_2 - slope;
    let roofs = Extrusion { taper: [0.0, -roof], closes: true, ends: up(100.0), ..PLAIN };

    // The ellipse begins in front, where the mould is cut away later: made/faults/extrude.md says why.
    let turned = Frame { x: -Vec3::Y, y: Vec3::X, ..Frame::WORLD };
    let round = Curve::Ellipse { frame: turned, major: 72.0, minor: 92.0 };
    let foot = [vec![border([Segment { curve: round, start: 0.0, end: TAU }])]];
    let hill = extrusion(shapes, &Extrusion { areas: &foot, ends: up(HILL), taper: [0.0, -0.6], ..PLAIN })?;

    let ring = |out: f64| rectangle(at(-LONG - out, -WIDE - out), at(LONG + out, WIDE + out));
    let mut inner = ring(-WALL)?;
    inner = inner.iter().rev().map(|(number, piece)| (4 + number, piece.reversed())).collect();
    let wall = [vec![ring(WALL)?, inner]];
    let wall = extrusion(shapes, &Extrusion { place: level(HILL), areas: &wall, ends: up(HIGH), ..walls })?;
    let teeth = teeth(WALL - HIGH * lean.tan())?;
    let teeth = extrusion(shapes, &Extrusion { place: level(HILL + HIGH), areas: &teeth, ends: up(5.0), ..walls })?;

    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(x, y)| at(LONG * x, WIDE * y));
    let height = values.number("towers")?;
    let feet = corners.map(|corner| vec![circle(corner, TOWER)]);
    let towers = extrusion(shapes, &Extrusion { place: level(HILL), areas: &feet, ends: up(height), ..walls })?;
    // Each roof has exactly the size that is left at the top of its walls: a rim would hold in the mould.
    let small = TOWER - height * lean.tan();
    let tips = corners.map(|corner| vec![circle(corner, small)]);
    let tips = extrusion(shapes, &Extrusion { place: level(HILL + height), areas: &tips, ..roofs })?;

    let keep = [vec![rectangle(at(-24.0, -15.0), at(24.0, 19.0))?]];
    let tall = height + 6.0;
    let keep = extrusion(shapes, &Extrusion { place: level(HILL), areas: &keep, ends: up(tall), ..walls })?;
    // Sides 1 and 3 of the rectangle are its short ones: they stay nearly upright and become the gables.
    let less = tall * lean.tan();
    let house = [vec![rectangle(at(less - 24.0, less - 15.0), at(24.0 - less, 19.0 - less))?]];
    let single = [(1, [0.0, -lean]), (3, [0.0, -lean])];
    let gable = extrusion(shapes, &Extrusion { place: level(HILL + tall), areas: &house, single: &single, ..roofs })?;

    // The gate is round in front. Under its roof the straight sides become shorter until only the arc is left.
    let gate = [vec![round_front(at(0.0, -WIDE), 15.0, 9.0)?]];
    let front = extrusion(shapes, &Extrusion { place: level(HILL), areas: &gate, ends: up(HIGH + 8.0), ..walls })?;
    let less = (HIGH + 8.0) * lean.tan();
    let small_gate = [vec![round_front(at(0.0, -WIDE), 15.0 - less, 9.0 - less)?]];
    let hood = extrusion(shapes, &Extrusion { place: level(HILL + HIGH + 8.0), areas: &small_gate, ..roofs })?;

    stage.shapes = shapes.clone();
    stage.step("Hill", "An ellipse pushed up 8 mm, with sides that lean strongly.");
    let all = [&hill, &wall, &teeth, &towers, &keep, &front, &tips, &gable, &hood];
    let castle = join(shapes, &all)?;
    stage.tool("Hill", hill.clone())?;
    stage.step("Walls", "One area with a hole. Both faces of the wall lean, so it gets thinner upwards. The teeth on it are one step too.");
    stage.tool("Wall", wall.clone())?;
    stage.tool("Teeth", teeth.clone())?;
    stage.step("Towers", format!("Four circles in one step, {height} mm up. Leaning circles become cones."));
    let cones = 4.0 * PI * height / 3.0 * (TOWER * TOWER + TOWER * small + small * small);
    stage.proof("Volume of the towers", measure(shapes, &towers)?.volume, "mm³", cones);
    stage.tool("Towers", towers.clone())?;
    stage.tool("Keep and gate", join(shapes, &[&keep, &front])?)?;
    stage.step(
        "Roofs",
        "Sides that lean until they meet. Over the keep only two sides lean, so its roof has a ridge and two gables.",
    );
    let peaks = 4.0 * PI * small.powi(3) * slope.tan() / 3.0;
    stage.proof("Volume of the pointed roofs", measure(shapes, &tips)?.volume, "mm³", peaks);
    stage.tool("Pointed roofs", tips.clone())?;
    stage.tool("Roof of the keep", gable.clone())?;
    stage.tool("Roof of the gate", hood.clone())?;
    stage.step("Castle", "All of them together: every outline looks smaller from step to step, so the sand comes out.");
    stage.show("Castle", Look::Yellow, castle.clone())?;

    stage.step("Mould", "A block without the castle, lifted off and cut open through the front towers.");
    let outside = rounded_rectangle(at(-104.0, -84.0), at(104.0, 84.0), 24.0)?;
    let top = measure(shapes, &castle)?.high.z + 8.0;
    let block = raise(&mut stage.shapes, &level(0.0), &[outside], top)?;
    let mould = cut(&stage.shapes, &block, &[&castle])?;
    let [full, hollow, sand] = [&block, &mould, &castle].map(|body| measure(&stage.shapes, body).map(|m| m.volume));
    stage.proof("Volume of the hollow", full? - hollow?, "mm³", sand?);
    let front = rectangle(at(-150.0, -150.0), at(150.0, 1.0 - WIDE))?;
    let front = raise(&mut stage.shapes, &level(-1.0), &[front], top + 2.0)?;
    let half = cut(&stage.shapes, &mould, &[&front])?;
    let away = Matrix { origin: Vec3::Z * values.number("lift")?, ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &away)?;
    stage.show("Mould, cut open", Look::Blue, half)
}

/// The teeth on the four walls, a little narrower than the wall is at its top: `half` is half of that.
fn teeth(half: f64) -> Result<Vec<Vec<Border>>> {
    let half = half - 0.5;
    let mut all = Vec::new();
    let mut tooth = |x: f64, y: f64, along: f64, across: f64| -> Result<()> {
        all.push(vec![rectangle(at(x - along, y - across), at(x + along, y + across))?]);
        Ok(())
    };
    for side in [-1.0, 1.0] {
        for x in [-31.0, -21.0, 21.0, 31.0] {
            tooth(x, WIDE * side, 2.8, half)?;
        }
        for y in [-15.0, -5.0, 5.0, 15.0] {
            tooth(LONG * side, y, half, 2.8)?;
        }
    }
    Ok(all)
}

/// Half a circle to the front and a rectangle behind it, this deep.
fn round_front(middle: Vec3, radius: f64, deep: f64) -> Result<Border> {
    let (left, right) = (middle - Vec3::X * radius, middle + Vec3::X * radius);
    let back = Vec3::Y * deep;
    Ok(border([
        arc(middle, radius, PI, TAU),
        line(right, right + back)?,
        line(right + back, left + back)?,
        line(left + back, left)?,
    ]))
}
