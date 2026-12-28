// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tank wagon: the walls of the tank, the baffles and the level of the liquid enclose rooms, which become solids.

use crate::draw::{arc, block, border, level, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    cut, measure, moved,
    solid::{Revolve, Wall, revolve, spaces},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "tanker",
    name: "Tank trailer with its compartments",
    about: "A road tank that carries liquid in compartments, so that it does not slosh. The tank wall is only a surface, the \
            baffles and the level of the liquid are endless planes. Boundary fill finds every closed room between them and \
            makes each a solid: the liquid in one compartment.",
    look_at: "Through the clear wall one sees the liquid of each compartment in its own colour. Above, the same solids are \
              lifted out and pulled apart. Move the level or the number of compartments.",
    variants: &["closed rooms between surfaces and planes become solids (boundary fill)"],
    settings: &[
        Setting::count("rooms", "Compartments", 4, 3, 5),
        Setting::length("fill", "Level of the liquid above the middle", 6.0, -18.0, 20.0),
        Setting::length("lift", "Height of the liquid lifted out", 74.0, 62.0, 92.0),
    ],
    build,
};

/// Radius and straight length of the tank, and how far its ends bulge out.
const RADIUS: f64 = 30.0;
const LENGTH: f64 = 160.0;
const BULGE: f64 = 11.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, fill) = (values.count("rooms")?, values.number("fill")?);
    let lift = values.number("lift")?;
    let gap = LENGTH / f64::from(count);

    stage.step("Tank wall", "A surface turned around the axis: a round wall with a shallow dome at each end.");
    let shell = tank(stage, false, 0.0)?;
    // Drawn a little outside of the wall that counts, so that it does not flicker with the liquid on it
    let drawn = tank(stage, false, 0.5)?;
    stage.show("Tank wall", Look::Clear, drawn)?;

    stage.step(
        "Walls",
        "Endless planes: one for each baffle and one for the level of the liquid. Only the shell closes them into rooms.",
    );
    let across = |x: f64| Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let baffles: Vec<Frame> = (1..count).map(|number| across(f64::from(number) * gap - LENGTH / 2.0)).collect();
    let surface = level(fill);
    let mut walls = vec![Wall::Body(&shell), Wall::Plane(&surface)];
    walls.extend(baffles.iter().map(Wall::Plane));

    stage.step(
        "Boundary fill",
        "Every closed room between the walls becomes a solid: liquid below the level, air above.",
    );
    let found = spaces(&mut stage.shapes, &walls)?;
    let rooms = found.all(&stage.shapes)?;
    let mut liquids = Vec::new();
    let mut everything = 0.0;
    for room in rooms {
        let size = measure(&stage.shapes, &room.body)?;
        everything += size.volume;
        if size.centre.z < fill {
            liquids.push((size.centre.x, size.volume, room.body));
        }
    }
    liquids.sort_by(|a, b| a.0.total_cmp(&b.0));
    if liquids.len() != count as usize {
        return Err(Error::broken("each compartment holds one room of liquid"));
    }
    let full = tank(stage, true, 0.0)?;
    let whole = measure(&stage.shapes, &full)?.volume;
    stage.proof("All rooms together", everything, "mm³", whole);
    // A compartment between two baffles is a slice of the round tank, cut off at the level
    let segment = RADIUS * RADIUS * (-fill / RADIUS).acos() + fill * (RADIUS * RADIUS - fill * fill).sqrt();
    stage.proof("Liquid in the second compartment", liquids[1].1, "mm³", segment * gap);
    stage.note("Full share of the second compartment", segment / (PI * RADIUS * RADIUS), "");

    stage.step("Lift the liquid out", "The rooms of liquid, in place and once more above the tank, pulled apart.");
    let looks = [Look::Red, Look::Yellow, Look::Green, Look::Blue, Look::Copper];
    for (number, (middle, _, body)) in liquids.iter().enumerate() {
        let look = looks[number % looks.len()];
        stage.show(format!("Liquid {}", number + 1), look, body.clone())?;
        let by = Vec3::new(middle * 0.2, 0.0, lift);
        let above = moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })?;
        stage.show(format!("Liquid {}, lifted out", number + 1), look, above)?;
    }
    wagon(stage, &full)
}

/// The outline of the tank from one end of its axis to the other, turned around it.
fn tank(stage: &mut Stage, solid: bool, grow: f64) -> Result<Body> {
    let (half, radius, bulge) = (LENGTH / 2.0, RADIUS + grow, BULGE + grow);
    let sphere = (radius * radius + bulge * bulge) / (2.0 * bulge);
    let open = (radius / sphere).asin();
    let centre = half + bulge - sphere;
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let mut outline: Vec<Segment> = vec![
        arc(at(centre, 0.0), sphere, 0.0, open),
        line(at(half, radius), at(-half, radius))?,
        arc(at(-centre, 0.0), sphere, PI - open, PI),
    ];
    if solid {
        outline.push(line(at(-half - bulge, 0.0), at(half + bulge, 0.0))?);
    }
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step = Revolve {
        place,
        borders: &[border(outline)],
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::X },
        start: 0.0,
        end: TAU,
        solid,
    };
    revolve(&mut stage.shapes, &step)
}

/// A frame with two saddles and four wheels under the tank.
fn wagon(stage: &mut Stage, tank: &Body) -> Result<()> {
    let low = -RADIUS - 9.0;
    let frame = block(&mut stage.shapes, Vec3::new(-86.0, -16.0, low), Vec3::new(86.0, 16.0, -RADIUS - 4.0))?;
    stage.show("Frame", Look::Black, frame)?;
    let mut saddles = Vec::new();
    for x in [-52.0, 52.0] {
        let body = block(&mut stage.shapes, Vec3::new(x - 5.0, -16.0, -RADIUS - 4.0), Vec3::new(x + 5.0, 16.0, -18.0))?;
        saddles.push(cut(&stage.shapes, &body, &[tank])?);
    }
    let saddles = crate::draw::together(&saddles)?;
    stage.show("Saddles", Look::Black, saddles)?;
    let mut wheels = Vec::new();
    for (x, side) in [(-60.0, -1.0), (-60.0, 1.0), (60.0, -1.0), (60.0, 1.0)] {
        let inner = Vec3::new(x, side * 17.0, low);
        wheels.push(rod(&mut stage.shapes, inner, inner + Vec3::Y * (side * 9.0), 13.0)?);
    }
    let wheels = crate::draw::together(&wheels)?;
    stage.show("Wheels", Look::Black, wheels)?;
    let mut hubs = Vec::new();
    for (x, side) in [(-60.0, -1.0), (-60.0, 1.0), (60.0, -1.0), (60.0, 1.0)] {
        let inner = Vec3::new(x, side * 26.0, low);
        hubs.push(rod(&mut stage.shapes, inner, inner + Vec3::Y * (side * 1.5), 6.0)?);
    }
    let hubs = crate::draw::together(&hubs)?;
    stage.show("Hubs", Look::Aluminium, hubs)
}
