// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A house model on an L-shaped plan: a plinth around its foot and a cornice around its top.

use super::{Section, To, section};
use crate::draw::{at, block, level, polygon, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Vec3, cut, measure,
    solid::{Evolved, Extrude, PathCorners, evolved, extrude},
};

pub(super) const EXAMPLE: Example = Example {
    key: "house",
    name: "House with plinth and cornice",
    about: "A model of a house with a wing. Its plan is one outline with five outer corners and one inner corner. A \
            heavy plinth is carried around the foot of the walls and a cornice around their top, each from its own \
            cross-section; all six corners close by themselves.",
    look_at: "Follow the mouldings into the inner corner. The red plates beside it are the two cross-sections, three times as large. Change \
              the plan of the house or make the mouldings larger.",
    variants: &["frame of one cross-section around any flat outline, corners closed"],
    settings: &[
        Setting::length("length", "Length of the front", 160.0, 130.0, 200.0),
        Setting::length("wing", "How far the wing sticks out behind", 50.0, 30.0, 80.0),
        Setting::factor("size", "Size of the mouldings", 1.0, 0.6, 1.4),
    ],
    build,
};

/// Depth of the main house, width of the wing, height of the walls and their thickness.
const DEEP: f64 = 70.0;
const WING: f64 = 70.0;
const HIGH: f64 = 62.0;
const WALL: f64 = 5.0;

fn plinth(size: f64) -> Result<Section> {
    use To::{Arc, Line};
    let way = [Line(8.0, 0.0), Line(8.0, 8.0), Arc(3.0, 13.0, [8.0, 13.0]), Line(0.0, 13.0)];
    section([0.0, 0.0], &way, size)
}

fn cornice(size: f64) -> Result<Section> {
    use To::{Arc, Line};
    // A hollow below, a round nose above it and a sloping top that sheds the rain.
    let way = [
        Line(2.0, 0.0),
        Arc(7.0, 5.0, [7.0, 0.0]),
        Line(9.0, 5.0),
        Arc(13.0, 9.0, [9.0, 9.0]),
        Line(13.0, 10.0),
        Line(3.0, 15.0),
        Line(0.0, 15.0),
    ];
    section([0.0, 0.0], &way, size)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (long, wing) = (values.number("length")?, values.number("wing")?);
    let size = values.number("size")?;
    let corners =
        [at(0.0, 0.0), at(long, 0.0), at(long, DEEP), at(WING, DEEP), at(WING, DEEP + wing), at(0.0, DEEP + wing)];
    let plan = polygon(&corners)?;

    stage.step("Walls", "The plan pushed up, hollow, with windows and a door.");
    let walls = walls(stage, long, wing, &corners)?;
    stage.show("Walls", Look::White, walls)?;

    let mouldings = [("Plinth", plinth(size)?, 0.0, Look::Grey), ("Cornice", cornice(size)?, HIGH, Look::Yellow)];
    let around = 2.0 * (long + DEEP + wing);
    for (name, profile, height, look) in &mouldings {
        stage.step(*name, "Its cross-section is carried around the plan; x leads out of the wall, y up.");
        let step = Evolved {
            place: level(*height),
            outline: &plan,
            section: std::slice::from_ref(&profile.border),
            corners: PathCorners::Cut,
        };
        let body = evolved(&mut stage.shapes, &step)?;
        let volume = measure(&stage.shapes, &body)?.volume;
        // Five corners turn one way and one the other: four quarter turns are left over.
        let expected = profile.area * around + 8.0 * profile.moment;
        stage.proof(format!("Volume of the {}", name.to_lowercase()), volume, "mm³", expected);
        stage.show(*name, *look, body)?;
    }

    stage.step("Roof", "A hipped roof: the plan pushed up with all sides leaning in.");
    let under = level(HIGH + 15.0 * size + 0.05);
    let roof = Extrude {
        place: under,
        borders: std::slice::from_ref(&plan),
        start: 0.0,
        end: 26.0,
        taper: [0.0, -0.93],
        solid: true,
    };
    let roof = extrude(&mut stage.shapes, &roof)?;
    stage.show("Roof", Look::Red, roof)?;
    // The two cross-sections three times as large, beside the house, each at the height of its moulding.
    for (number, profile) in [plinth(3.0 * size)?, cornice(3.0 * size)?].iter().enumerate() {
        let place = Vec3::new(long + 34.0 + 6.0 * size, 0.0, HIGH * number as f64);
        let upright = echoes_kernel::Frame { origin: place, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let plate = raise(&mut stage.shapes, &upright, std::slice::from_ref(&profile.border), 2.0)?;
        stage.show(format!("Cross-section {}", number + 1), Look::Red, plate)?;
    }
    Ok(())
}

/// The walls with openings, and panes and a door in them.
fn walls(stage: &mut Stage, long: f64, wing: f64, corners: &[Vec3; 6]) -> Result<Body> {
    let mut inner = [
        at(WALL, WALL),
        at(long - WALL, WALL),
        at(long - WALL, DEEP - WALL),
        at(WING - WALL, DEEP - WALL),
        at(WING - WALL, DEEP + wing - WALL),
        at(WALL, DEEP + wing - WALL),
    ];
    inner.reverse();
    let inner = polygon(&inner)?.into_iter().map(|(number, piece)| (number + 10, piece)).collect();
    let mut walls = raise(&mut stage.shapes, &level(0.0), &[polygon(corners)?, inner], HIGH)?;
    // Windows along the front and the right side, a door in the middle of the front.
    let mut openings = Vec::new();
    let step = long / 5.0;
    for k in [0, 1, 3, 4] {
        let middle = step * (f64::from(k) + 0.5);
        openings.push((Vec3::new(middle - 9.0, -1.0, 24.0), Vec3::new(middle + 9.0, WALL + 1.0, 48.0)));
    }
    openings.push((Vec3::new(long / 2.0 - 10.0, -1.0, 0.0), Vec3::new(long / 2.0 + 10.0, WALL + 1.0, 46.0)));
    for y in [DEEP * 0.3, DEEP * 0.7] {
        openings.push((Vec3::new(long - WALL - 1.0, y - 9.0, 24.0), Vec3::new(long + 1.0, y + 9.0, 48.0)));
    }
    let (mut panes, mut door) = (Vec::new(), None);
    for (number, (low, high)) in openings.into_iter().enumerate() {
        let hole = block(&mut stage.shapes, low, high)?;
        walls = cut(&stage.shapes, &walls, &[&hole])?;
        // A leaf that stands back in its opening.
        let side = number > 4;
        let (from, to) = if side {
            (Vec3::new(long - 3.0, low.y, low.z), Vec3::new(long - 2.0, high.y, high.z))
        } else {
            (Vec3::new(low.x, 2.0, low.z.max(0.0)), Vec3::new(high.x, 3.0, high.z))
        };
        let leaf = block(&mut stage.shapes, from, to)?;
        if number == 4 { door = Some(leaf) } else { panes.push(leaf) }
    }
    stage.show("Window panes", Look::Blue, crate::draw::together(&panes)?)?;
    if let Some(door) = door {
        stage.show("Door", Look::Wood, door)?;
    }
    Ok(walls)
}
