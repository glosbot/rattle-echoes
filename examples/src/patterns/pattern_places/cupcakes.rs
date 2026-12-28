// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tray of cupcakes: cups on a square grid, a ring of sugar pearls on every cake, and crumbs of sugar beside them.

use crate::draw::{at, level, polygon, raise, rectangle, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    pattern::{Change, circle as ring, combined, copies, onto_points, random, square, varied},
    solid::{End, Extrude, cone, extrude, sphere},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "cupcakes",
    name: "Tray of cupcakes",
    about: "A baking tray whose cups lie on a square grid inside its rim. One cake is drawn and copied to every cup. \
            One sugar pearl is drawn too: a ring of pearls around the cake, and that whole ring again on every cake, \
            is a pattern of a pattern. Sugar sticks lie at random places between the cups.",
    look_at: "Add columns and rows: the tray grows and the grid fills it. Change the pearls on each cake: all rings \
              change together. The sticks keep clear of the cups and of the rim.",
    variants: &[
        "square grid inside an outline",
        "pattern of a pattern",
        "at random inside an outline",
        "angle changes from copy to copy",
    ],
    settings: &[
        Setting::count("columns", "Cups in a row", 4, 3, 5),
        Setting::count("rows", "Rows", 3, 2, 3),
        Setting::count("pearls", "Pearls around each cake", 8, 4, 12),
        Setting::count("sticks", "Sugar sticks on the tray", 30, 10, 40),
    ],
    build,
};

/// From cup to cup, and from the middle of an outer cup to the rim.
const PITCH: f64 = 48.0;
const EDGE: f64 = 33.0;
/// Thickness of the tray and radius of a cup.
const TRAY: f64 = 10.0;
const CUP: f64 = 17.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (columns, rows) = (values.count("columns")?, values.count("rows")?);
    let (pearls, sticks) = (values.count("pearls")?, values.count("sticks")?);
    let high = at(f64::from(columns - 1) * PITCH + EDGE, f64::from(rows - 1) * PITCH + EDGE);
    let low = at(-EDGE, -EDGE);

    stage.step("Grid of the cups", "Points in squares inside the rim of the tray; the grid starts in the first cup.");
    let rim = [rectangle(low, high)?];
    // No point may be nearer to the rim than this.
    let points = square(&level(TRAY), &rim, PITCH, 0.0, EDGE - 1.0)?;
    stage.proof("Cups", points.len() as f64, "", f64::from(columns * rows));
    let places = onto_points(points[0], &points)?;

    stage.step("Tray", "A flat plate; a round cup is cut at every point of the grid.");
    let plate = raise(&mut stage.shapes, &level(0.0), &rim, TRAY)?;
    let cup = rod(&mut stage.shapes, Vec3::Z * 2.0, Vec3::Z * (TRAY + 5.0), CUP)?;
    stage.tool("Cutting body of the first cup", cup.clone())?;
    let cups = copies(&mut stage.shapes, &cup, &places)?;
    let tray = cut(&stage.shapes, &plate, &cups.iter().collect::<Vec<_>>())?;
    stage.show("Tray", Look::Aluminium, tray)?;

    stage.step("One cake", "A pleated paper case, three turns of icing and a cherry, then copied to every cup.");
    let parts = cake(&mut stage.shapes)?;
    // Every second cake has the other colours.
    let chequered = |k: usize| (k % columns as usize + k / columns as usize).is_multiple_of(2);
    let (one, two): (Vec<_>, Vec<_>) = places.iter().enumerate().partition(|(k, _)| chequered(*k));
    let groups: [(&str, Vec<Matrix>); 2] =
        [("first", one.into_iter().map(|p| *p.1).collect()), ("second", two.into_iter().map(|p| *p.1).collect())];
    for ((name, group), (paper, icing)) in groups.iter().zip([(Look::Red, Look::White), (Look::Blue, Look::Wood)]) {
        for (part, body, look) in [("Paper cases", &parts[0], paper), ("Icing", &parts[1], icing)] {
            let all = copies(&mut stage.shapes, body, group)?;
            stage.show(format!("{part}, {name} colour"), look, together(&all)?)?;
        }
    }
    let cherries = copies(&mut stage.shapes, &parts[2], &places)?;
    stage.show("Cherries", Look::Red, together(&cherries)?)?;

    stage.step(
        "Pearls",
        format!(
            "{pearls} pearls in a ring around the first cake, and the ring on every cake: {columns} x {rows} rings."
        ),
    );
    let pearl = sphere(&mut stage.shapes, Vec3::new(17.2, 0.0, 27.0), 2.6)?;
    stage.before("First pearl", pearl.clone())?;
    let around = ring(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, pearls, TAU, false)?;
    let every = combined(&places, &around)?;
    stage.proof("Pearls", every.len() as f64, "", f64::from(columns * rows * pearls));
    let all = copies(&mut stage.shapes, &pearl, &every)?;
    stage.show("Pearls", Look::Yellow, together(&all)?)?;

    stage.step("Sugar sticks", "Random places on the tray outside the cups; each stick is turned 67 degrees further.");
    let mut outline = vec![rectangle(low, high)?];
    for point in &points {
        outline.push(round_hole(at(point.x, point.y), 20.5));
    }
    let spots = random(&level(TRAY), &outline, sticks as usize, 8.5, 4.5, 3)?;
    let stick = rod(&mut stage.shapes, spots[0] + Vec3::new(-3.5, 0.0, 1.2), spots[0] + Vec3::new(3.5, 0.0, 1.2), 1.2)?;
    let change = Change { centre: spots[0], growth: 0.0, axis: Vec3::Z, angle: 67f64.to_radians() };
    let places = varied(&onto_points(spots[0], &spots)?, &change)?;
    let all = copies(&mut stage.shapes, &stick, &places)?;
    for (number, look) in [Look::Red, Look::Green, Look::Blue].into_iter().enumerate() {
        let colour: Vec<Body> = all.iter().skip(number).step_by(3).cloned().collect();
        stage.show(format!("Sticks, colour {}", number + 1), look, together(&colour)?)?;
    }
    Ok(())
}

/// Paper case, icing and cherry of the cake in the first cup.
fn cake(shapes: &mut Shapes) -> Result<[Body; 3]> {
    // Pleats: the corners lie in turn further out and further in.
    let corners: Vec<Vec3> = (0..48)
        .map(|k| {
            let (a, r) = (f64::from(k) * TAU / 48.0, if k % 2 == 0 { 14.6 } else { 13.4 });
            at(a.cos(), a.sin()) * r
        })
        .collect();
    let outline = [polygon(&corners)?];
    let place = Frame { origin: Vec3::Z * 2.0, ..Frame::WORLD };
    let step = Extrude { place, borders: &outline, start: 0.0, end: 22.0, taper: [0.0, 0.2], solid: true };
    let paper = extrude(shapes, &step)?;
    let mut turns = Vec::new();
    for (height, high, wide, narrow) in [(24.0, 7.0, 19.5, 14.0), (31.0, 7.0, 15.0, 9.0), (38.0, 9.0, 10.0, 0.0)] {
        let low = End { centre: Vec3::Z * height, radius: wide };
        turns.push(cone(shapes, low, End { centre: Vec3::Z * (height + high), radius: narrow })?);
    }
    let icing = echoes_kernel::join(shapes, &turns.iter().collect::<Vec<_>>())?;
    let cherry = sphere(shapes, Vec3::Z * 48.0, 4.5)?;
    Ok([paper, icing, cherry])
}
