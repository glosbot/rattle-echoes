// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The model of a house from its floor plan: rooms, walls, doors and windows are all areas of one sketch.

use crate::draw::{at, level, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec3, join,
    sketch::{Area, Drawing, areas, areas_together, shapes},
    solid::sphere,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "floor_plan",
    name: "House from its floor plan",
    about: "A model of a house, 1:50. The plan is one sketch: the outline of the house, the outline of every room, and \
            two short lines across a wall for each door and window. The areas between them are the floors, the walls and \
            the openings. Walls are taken as one body, the ground plate is all areas as one.",
    look_at: "Look at the doors: there the wall is an area of its own that was left out. The living room is an area with \
              a hole, because the glass court stands in it. Make the court or the doors wider: nothing has to be drawn \
              again.",
    variants: &["lines", "arcs and circles", "ellipses", "holes in areas", "several areas as one"],
    settings: &[
        Setting::length("height", "Height of the walls", 40.0, 24.0, 56.0),
        Setting::length("door", "Width of the doors", 18.0, 14.0, 21.0),
        Setting::length("court", "Half the length of the court", 32.0, 24.0, 42.0),
        Setting::length("bay", "Radius of the round bay", 36.0, 24.0, 44.0),
    ],
    build,
};

/// The house is 280 x 200 mm: 14 x 10 m.
const SIZE: Vec3 = Vec3::new(280.0, 200.0, 0.0);
/// The thickness of the outer walls.
const WALL: f64 = 7.0;
/// Where the round bay stands on the front wall, and the middle of the court.
const BAY: f64 = 62.0;
const COURT: Vec3 = Vec3::new(126.0, 66.0, 0.0);
/// Rooms without a round side: name, floor, and two opposite corners.
const ROOMS: [(&str, Look, [f64; 4]); 7] = [
    ("Kitchen", Look::White, [189.0, 7.0, 273.0, 76.0]),
    ("Bath", Look::Blue, [189.0, 80.0, 228.0, 110.0]),
    ("Store", Look::Grey, [232.0, 80.0, 273.0, 110.0]),
    ("Hall", Look::Brass, [7.0, 114.0, 273.0, 136.0]),
    ("Bedroom 1", Look::Wood, [7.0, 140.0, 100.0, 193.0]),
    ("Bedroom 2", Look::Wood, [104.0, 140.0, 185.0, 193.0]),
    ("Bedroom 3", Look::Wood, [189.0, 140.0, 273.0, 193.0]),
];
/// Doors: the middle, and whether the wall runs along x.
const DOORS: [(f64, f64, bool); 8] = [
    (60.0, 112.0, true),
    (187.0, 50.0, false),
    (209.0, 112.0, true),
    (252.0, 112.0, true),
    (80.0, 138.0, true),
    (146.0, 138.0, true),
    (222.0, 138.0, true),
    (3.5, 125.0, false),
];
/// Windows: the middle, the width, and whether the wall runs along x.
const WINDOWS: [(f64, f64, f64, bool); 8] = [
    (232.0, 3.5, 54.0, true),
    (144.0, 3.5, 50.0, true),
    (276.5, 42.0, 40.0, false),
    (276.5, 125.0, 12.0, false),
    (54.0, 196.5, 46.0, true),
    (144.0, 196.5, 46.0, true),
    (231.0, 196.5, 46.0, true),
    (3.5, 60.0, 44.0, false),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bay, court, door) = (values.number("bay")?, values.number("court")?, values.number("door")?);
    let mut plan = Drawing::default();

    stage.step("Outlines", "The house, 280 x 200 mm with a round bay, then each room inside of it.");
    round_front(&mut plan, at(0.0, 0.0), SIZE, bay)?;
    let living = plan.curves.len() as u32;
    round_front(&mut plan, at(WALL, WALL), at(185.0, 110.0), bay - WALL)?;
    let mut rooms = vec![("Living room", Look::Wood, living)];
    for (name, look, [left, front, right, back]) in ROOMS {
        rooms.push((name, look, plan.curves.len() as u32));
        let corners = [at(left, front), at(right, front), at(right, back), at(left, back)];
        for (k, corner) in corners.iter().enumerate() {
            shapes::line(&mut plan, *corner, corners[(k + 1) % 4])?;
        }
    }

    stage.step("Court", "Two ellipses in the living room: between them stands a wall of glass, inside grows grass.");
    let mut ellipse = |half: f64| shapes::ellipse(&mut plan, COURT, Vec3::X * half, half * 0.6);
    let (glass, grass) = (ellipse(court)?, ellipse(court - 2.5)?);

    stage.step("Doors and windows", "Two short lines across the wall for each. They cut an area out of the wall.");
    let mut gap = |x: f64, y: f64, width: f64, along: bool| {
        // Longer than the wall is thick, but not so long that they end in the next room.
        let (side, across) = if along { (Vec3::X, Vec3::Y) } else { (Vec3::Y, Vec3::X) };
        let half = if [x, y, SIZE.x - x, SIZE.y - y].contains(&3.5) { 5.0 } else { 3.0 };
        let mut cross = |end: f64| {
            let middle = at(x, y) + side * (width * end);
            shapes::line(&mut plan, middle - across * half, middle + across * half)
        };
        Ok([cross(-0.5)?, cross(0.5)?])
    };
    let doors = DOORS.iter().map(|&(x, y, along)| gap(x, y, door, along)).collect::<Result<Vec<_>>>()?;
    let windows = WINDOWS.iter().map(|&(x, y, width, along)| gap(x, y, width, along));
    let mut windows = windows.collect::<Result<Vec<_>>>()?;
    // The window of the bay lies between two lines from its middle.
    let ray = |angle: f64| at(BAY, 0.0) + at(angle.to_radians().cos(), angle.to_radians().sin()) * (bay + 2.0);
    let inner = |angle: f64| at(BAY, 0.0) + (ray(angle) - at(BAY, 0.0)) * ((bay - WALL - 2.0) / (bay + 2.0));
    let [one, two] = [200.0, 340.0].map(|angle| shapes::line(&mut plan, inner(angle), ray(angle)));
    windows.push([one?, two?]);

    stage.step(
        "Areas",
        "Every area is found once. Its border says which curves lie around it, so one knows what it is.",
    );
    let found = areas(&plan)?;
    let around = |area: &Area, curve: u32| area.borders.iter().flatten().any(|(number, _)| *number == curve);
    // The smallest area with all these curves on its border.
    let between = |curves: &[u32]| {
        let fitting = (0..found.len()).filter(|&k| curves.iter().all(|&curve| around(&found[k], curve)));
        let smallest = fitting.min_by(|&a, &b| found[a].size.total_cmp(&found[b].size));
        smallest.ok_or_else(|| Error::broken("an area of the plan is missing"))
    };
    let doors = doors.iter().map(|lines| between(lines)).collect::<Result<Vec<_>>>()?;
    let windows = windows.iter().map(|lines| between(lines)).collect::<Result<Vec<_>>>()?;
    // The area whose outer border is made of nothing but the curves of one outline.
    let inside = |first: u32, count: u32| {
        let own = |area: &Area| area.borders[0].iter().all(|(number, _)| (first..first + count).contains(number));
        found.iter().position(own).ok_or_else(|| Error::broken("a room of the plan is missing"))
    };
    let sides = |first: u32| if first == living { 6 } else { 4 };
    let floors = rooms.iter().map(|&(_, _, first)| inside(first, sides(first))).collect::<Result<Vec<_>>>()?;
    let [glass, grass] = [inside(glass, 1)?, inside(grass, 1)?];
    let other = [&doors[..], &windows, &floors, &[glass, grass]].concat();
    let walls: Vec<usize> = (0..found.len()).filter(|k| !other.contains(k)).collect();
    stage.note("Number of areas", found.len() as f64, "");

    stage.step("Ground plate", "All areas as one: every inner line is gone and only the outline of the house is left.");
    let everything: Vec<usize> = (0..found.len()).collect();
    let whole = areas_together(&plan, &everything)?;
    stage.proof("Ground of the house", whole[0].size, "mm²", SIZE.x * SIZE.y + PI * bay * bay / 2.0);
    let plate = raise(&mut stage.shapes, &level(-6.0), &whole[0].borders, 6.0)?;
    stage.show("Ground plate", Look::Grey, plate)?;

    stage.step("Floors", "One area for each room, 1.5 mm thick, in its own colour.");
    for (&(name, look, _), &floor) in rooms.iter().zip(&floors) {
        let body = raise(&mut stage.shapes, &level(0.0), &found[floor].borders, 1.5)?;
        stage.show(name, look, body)?;
    }
    let body = raise(&mut stage.shapes, &level(0.0), &found[grass].borders, 2.5)?;
    stage.show("Grass in the court", Look::Green, body)?;
    let trunk = rod(&mut stage.shapes, COURT + Vec3::Z * 2.5, COURT + Vec3::Z * 34.0, 1.6)?;
    let crown = sphere(&mut stage.shapes, COURT + Vec3::Z * 40.0, 11.0)?;
    let tree = join(&stage.shapes, &[&trunk, &crown])?;
    stage.show("Tree in the court", Look::Green, tree)?;

    stage
        .step("Walls", "Up to the window sill, walls and windows together; above it the walls alone. Doors stay open.");
    let height = values.number("height")?;
    let sill = height * 0.35;
    let low = up(stage, &plan, &[&walls[..], &windows].concat(), 0.0, sill)?;
    let high = up(stage, &plan, &walls, sill, height)?;
    let body = join(&stage.shapes, &[&low, &high])?;
    stage.show("Walls", Look::White, body)?;

    stage.step("Glass", "The court, and a pane in every window.");
    let body = raise(&mut stage.shapes, &level(0.0), &found[glass].borders, height)?;
    stage.show("Glass of the court", Look::Clear, body)?;
    let panes = up(stage, &plan, &windows, sill, height * 0.9)?;
    stage.show("Windows", Look::Clear, panes)
}

/// A closed outline between two corners whose front side has a round bay. The arc comes second.
fn round_front(plan: &mut Drawing, low: Vec3, high: Vec3, radius: f64) -> Result<()> {
    let half = (radius * radius - low.y * low.y).sqrt();
    let [from, to] = [at(BAY - half, low.y), at(BAY + half, low.y)];
    shapes::line(plan, low, from)?;
    shapes::arc_by_centre(plan, at(BAY, 0.0), from, to)?;
    for (from, to) in
        [(to, at(high.x, low.y)), (at(high.x, low.y), high), (high, at(low.x, high.y)), (at(low.x, high.y), low)]
    {
        shapes::line(plan, from, to)?;
    }
    Ok(())
}

/// Some areas pushed up together, from one height to another. Those that touch become one.
fn up(stage: &mut Stage, plan: &Drawing, which: &[usize], from: f64, to: f64) -> Result<Body> {
    let areas = areas_together(plan, which)?;
    let bodies = areas.iter().map(|area| raise(&mut stage.shapes, &level(from), &area.borders, to - from));
    together(&bodies.collect::<Result<Vec<_>>>()?)
}
