// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A finger guard of six-sided holes in front of a fan.

use super::facing;
use crate::draw::{at, circle, raise, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, join, measure, moved,
    plastic::{Grid, Grille, Opening, grille, openings},
    sketch::Border,
    solid::{End, Extrude, cone, extrude},
    turn,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "fan_guard",
    name: "Honeycomb fan guard",
    about: "A square plate that is screwed in front of a cooling fan. Six-sided holes in a honeycomb let the air \
            through but no finger. One grille step cuts them all into a round field with a whole badge in the middle.",
    look_at: "The guard stands beside its fan; put it on with the switch. A larger hole with a thinner web lets \
              more air through: watch the open share in the notes.",
    variants: &["six-sided holes in a round field"],
    settings: &[
        Setting::length("across", "Width of a hole", 9.0, 6.0, 14.0),
        Setting::length("web", "Web between the holes", 1.5, 1.0, 3.0),
        Setting::length("badge", "Radius of the middle badge", 15.0, 8.0, 25.0),
        Setting::switch("on", "Screw the guard to the fan", false),
    ],
    build,
};

/// Half the side of the square frame, the radius of the field and the thickness of the guard.
const HALF: f64 = 62.0;
const FIELD: f64 = 56.0;
const PLATE: f64 = 2.5;
/// Depth of the fan.
const DEEP: f64 = 25.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (across, web) = (values.number("across")?, values.number("web")?);
    let badge = values.number("badge")?;

    stage.step("Fan", "A square frame with a round duct, a hub and seven slanted blades.");
    fan(stage)?;

    stage.step("Guard plate", format!("A square plate of {PLATE} mm with round corners and four screw holes."));
    let shift = if values.is_on("on")? { Vec3::Y * -PLATE } else { Vec3::new(2.0 * HALF + 20.0, -PLATE, 0.0) };
    let place = facing(shift + Vec3::Z * HALF);
    let low = echoes_kernel::Frame { origin: place.origin - place.z * PLATE, ..place };
    let mut borders = vec![rounded_rectangle(at(-HALF, -HALF), at(HALF, HALF), 8.0)?];
    borders.extend(screws().map(|p| round_hole(p, 2.2)));
    let plate = raise(&mut stage.shapes, &low, &borders, PLATE)?;
    stage.before("Plate without holes", plate.clone())?;
    let before = measure(&stage.shapes, &plate)?.volume;

    stage.step(
        "Honeycomb",
        format!("Holes {across} mm wide with webs of {web} mm, in a ring of {FIELD} mm radius around the badge."),
    );
    let step = across + web;
    let row = step * 3f64.sqrt() / 2.0;
    let grid = Grid { start: at(0.0, 0.0), step: [step, row], shifted: true, turn: 0.0 };
    let honeycomb = Grille { opening: Opening::Hexagon(across), grid, margin: 0.5, depth: None };
    // The outline is a ring: the badge in the middle is a hole in it.
    let field: [Border; 2] = [circle(Vec3::ZERO, FIELD), round_hole(Vec3::ZERO, badge)];
    let count = openings(&field, &honeycomb)?.len() as f64;
    let guard = grille(&mut stage.shapes, &plate, &place, &field, &honeycomb)?;
    let area = 3f64.sqrt() / 2.0 * across * across;
    let removed = before - measure(&stage.shapes, &guard)?.volume;
    stage.note("Holes", count, "");
    stage.proof("Material cut out", removed, "mm³", count * area * PLATE);
    stage.note("Open share of the ring", count * area / (std::f64::consts::PI * (FIELD * FIELD - badge * badge)), "");
    stage.show("Guard", Look::Black, guard)?;
    let front = shift + Vec3::new(0.0, -PLATE, HALF);
    let ends = [(front, badge - 2.0), (front - Vec3::Y * 2.0, badge - 3.5)];
    let [low, high] = ends.map(|(centre, radius)| End { centre, radius });
    let disc = cone(&mut stage.shapes, low, high)?;
    stage.show("Badge", Look::Brass, disc)?;
    Ok(())
}

fn screws() -> impl Iterator<Item = Vec3> {
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().map(|(x, y)| at(x * 52.0, y * 52.0))
}

/// The fan behind the guard, from the front face at y = 0 into +y.
fn fan(stage: &mut Stage) -> Result<()> {
    let shapes = &mut stage.shapes;
    let front = facing(Vec3::new(0.0, DEEP, HALF));
    let mut borders = vec![rounded_rectangle(at(-HALF, -HALF), at(HALF, HALF), 8.0)?, round_hole(Vec3::ZERO, 57.0)];
    borders.extend(screws().map(|p| round_hole(p, 2.2)));
    let frame = raise(shapes, &front, &borders, DEEP)?;
    stage.show("Fan frame", Look::Grey, frame)?;

    let shapes = &mut stage.shapes;
    let centre = |y: f64| Vec3::new(0.0, y, HALF);
    let hub = cone(shapes, End { centre: centre(4.0), radius: 19.0 }, End { centre: centre(22.0), radius: 22.0 })?;
    let blade = blade(shapes)?;
    let axis = echoes_kernel::Axis { origin: centre(0.0), direction: Vec3::Y };
    let mut blades = Vec::new();
    for number in 0..7 {
        let way = turn(&axis, TAU * f64::from(number) / 7.0)?;
        blades.push(moved(shapes, &blade, &way)?);
    }
    let rotor = join(shapes, &std::iter::once(&hub).chain(&blades).collect::<Vec<_>>())?;
    stage.show("Fan wheel", Look::Blue, rotor)?;
    Ok(())
}

/// One blade that points up from the hub. It is a flat plate, tilted so that it pushes air.
fn blade(shapes: &mut Shapes) -> Result<Body> {
    // The plane of the blade holds the way out from the axis (z) and a slant between x and y.
    let slant = Vec3::new(0.8, 0.6, 0.0);
    let place =
        echoes_kernel::Frame { origin: Vec3::new(0.0, 13.0, HALF), x: slant, y: Vec3::Z, z: slant.cross(Vec3::Z) };
    let outline = rounded_rectangle(at(-13.0, 17.0), at(13.0, 52.0), 10.0)?;
    let borders = [outline];
    extrude(shapes, &Extrude { place, borders: &borders, start: -0.8, end: 0.8, taper: [0.0; 2], solid: true })
}
