// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A frame from a bee hive: cells on a hexagonal grid inside the frame, and bees at random places on them.

use crate::draw::{at, block, circle, polygon, raise, rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    curve::Segment,
    measure,
    pattern::{Change, copies, hexagonal, onto_points, random, varied},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "bee_frame",
    name: "Frame of a bee hive",
    about: "A wooden frame full of comb. One wax cell is drawn and copied to the points of a hexagonal grid inside the \
            opening, as close as round things can lie. Filled cells make two patches of honey. A few bees sit at random \
            places inside the frame, each turned further than the one before.",
    look_at: "Change the size of the cells: the grid is laid out anew and keeps its distance to the wood. Change the \
              number that seeds the dice, and the bees find other places.",
    variants: &["hexagonal grid inside an outline", "at random inside an outline", "angle changes from copy to copy"],
    settings: &[
        Setting::length("cell", "Width of a cell", 12.0, 10.0, 18.0),
        Setting::length("width", "Width of the opening", 200.0, 170.0, 260.0),
        Setting::count("bees", "Bees", 6, 2, 10),
        Setting::count("dice", "Number that seeds the dice", 7, 1, 30),
    ],
    build,
};

/// Height of the opening, width of the wooden bars, depth of the frame and of the comb.
const HIGH: f64 = 130.0;
const BAR: f64 = 11.0;
const DEEP: f64 = 16.0;
const COMB: f64 = 7.0;
const WALL: f64 = 1.1;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cell, width) = (values.number("cell")?, values.number("width")?);
    let (bees, dice) = (values.count("bees")?, values.count("dice")?);
    let (half, top) = (width / 2.0, HIGH / 2.0);

    stage.step("Frame", "Four wooden bars; the top one sticks out, to hang the frame in the hive.");
    for (name, low, high) in [
        ("Top bar", [-half - BAR - 16.0, top], [half + BAR + 16.0, top + BAR + 3.0]),
        ("Bottom bar", [-half - BAR, -top - BAR], [half + BAR, -top]),
        ("Left bar", [-half - BAR, -top], [-half, top]),
        ("Right bar", [half, -top], [half + BAR, top]),
    ] {
        let bar =
            block(&mut stage.shapes, Vec3::new(low[0], -DEEP / 2.0, low[1]), Vec3::new(high[0], DEEP / 2.0, high[1]))?;
        stage.show(name, Look::Wood, bar)?;
    }
    let sheet = block(&mut stage.shapes, Vec3::new(-half, 0.0, -top), Vec3::new(half, 1.0, top))?;
    stage.show("Wax sheet", Look::Yellow, sheet)?;

    stage.step(
        "Grid",
        format!("Points {cell} mm apart in rows that are shifted by half a step, inside the opening of the frame."),
    );
    let plane = upright(0.0);
    let opening = [rectangle(at(-half, -top), at(half, top))?];
    // The corner of a cell is this far from its middle.
    let reach = cell / 3f64.sqrt();
    let points = hexagonal(&plane, &opening, cell, 0.0, reach)?;
    stage.proof("Cells in the opening", points.len() as f64, "", count(half - reach, top - reach, cell));

    stage.step("One cell", "A six-sided tube of wax, a little narrower than the grid so that neighbours stay apart.");
    let tube = cell_body(&mut stage.shapes, cell - 0.15, WALL, points[0])?;
    stage.before("First cell", tube.clone())?;
    let places = onto_points(points[0], &points)?;
    let cells = copies(&mut stage.shapes, &tube, &places)?;
    let volume = measure(&stage.shapes, &cells[cells.len() - 1])?.volume;
    let ring = |across: f64| 3f64.sqrt() / 2.0 * across * across;
    stage.proof("Volume of a cell", volume, "mm³", (ring(cell - 0.15) - ring(cell - 0.15 - 2.0 * WALL)) * COMB);
    stage.show("Cells", Look::Brass, together(&cells)?)?;

    stage.step("Honey", "The cells of two round patches are filled.");
    let drop = cell_body(&mut stage.shapes, cell - 0.15 - 2.0 * WALL, 0.0, points[0])?;
    let honey: Vec<usize> = (0..points.len())
        .filter(|k| {
            let p = points[*k];
            (p - Vec3::new(-half, 0.0, -top)).length() < HIGH * 0.55
                || (p - Vec3::new(half, 0.0, top)).length() < HIGH * 0.4
        })
        .collect();
    let filled: Vec<_> = honey.iter().map(|k| places[*k]).collect();
    let filled = copies(&mut stage.shapes, &drop, &filled)?;
    stage.show("Honey", Look::Copper, together(&filled)?)?;

    stage.step(
        "Bees",
        format!("{bees} places thrown at random, at least 34 mm apart. Each bee is turned 77 degrees further."),
    );
    let spots = random(&upright(-COMB), &opening, bees as usize, 34.0, 20.0, u64::from(dice))?;
    let change = Change { centre: spots[0], growth: 0.0, axis: -Vec3::Y, angle: 77f64.to_radians() };
    let places = varied(&onto_points(spots[0], &spots)?, &change)?;
    for (name, look, part) in bee(&mut stage.shapes, spots[0])? {
        let all = copies(&mut stage.shapes, &part, &places)?;
        stage.show(name, look, together(&all)?)?;
    }
    Ok(())
}

/// The upright plane that faces the front, `y` behind the middle of the comb.
fn upright(y: f64) -> Frame {
    Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// Rows of the grid from the middle outwards, every second one shifted by half a step.
fn count(half: f64, top: f64, cell: f64) -> f64 {
    let rise = cell * 3f64.sqrt() / 2.0;
    let rows = (top / rise).floor() as i64;
    let in_row = |row: i64| {
        let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
        ((half / cell - shift).floor() + (half / cell + shift).floor() + 1.0).max(0.0)
    };
    (-rows..=rows).map(in_row).sum()
}

/// A hexagon with its flats towards its neighbours, pushed out from the wax sheet. A wall of 0 gives a full one.
fn cell_body(shapes: &mut Shapes, across: f64, wall: f64, middle: Vec3) -> Result<Body> {
    let corners = |across: f64| -> Vec<Vec3> {
        let radius = across / 3f64.sqrt();
        let angle = |k: u32| (f64::from(k) + 0.5) * TAU / 6.0;
        (0..6).map(|k| at(angle(k).cos(), angle(k).sin()) * radius).collect()
    };
    let mut borders = vec![polygon(&corners(across))?];
    if wall > 0.0 {
        let mut inner = corners(across - 2.0 * wall);
        inner.reverse();
        borders.push(polygon(&inner)?.into_iter().map(|(number, piece)| (number + 6, piece)).collect());
    }
    let mut place = upright(0.0);
    place.origin = middle;
    // The honey stands a little lower than the walls.
    let high = if wall > 0.0 { COMB } else { COMB - 2.0 };
    raise(shapes, &place, &borders, high)
}

/// A bee that looks up, on the comb: body rings in two colours, head, eyes and wings.
fn bee(shapes: &mut Shapes, middle: Vec3) -> Result<Vec<(&'static str, Look, Body)>> {
    let mut place = upright(0.0);
    place.origin = middle;
    // Half the width of the hind body at these heights.
    let outline = [(-16.0, 1.0), (-13.0, 4.0), (-9.5, 6.0), (-6.0, 6.5), (-2.5, 5.5), (1.0, 3.0)];
    let (mut yellow, mut black) = (Vec::new(), Vec::new());
    for (number, (low, high)) in outline.iter().zip(outline.iter().skip(1)).enumerate() {
        let ring = [at(-low.1, low.0), at(low.1, low.0), at(high.1, high.0), at(-high.1, high.0)];
        let ring = raise(shapes, &place, &[polygon(&ring)?], 5.0)?;
        if number % 2 == 0 { black.push(ring) } else { yellow.push(ring) }
    }
    let chest = raise(shapes, &place, &[circle(at(0.0, 5.0), 4.2)], 5.5)?;
    let head = raise(shapes, &place, &[circle(at(0.0, 12.0), 3.0)], 4.5)?;
    let mut wings = Vec::new();
    for side in [-1.0, 1.0] {
        let (root, tip) = (at(side * 1.0, 5.0), at(side * 13.0, -8.0));
        let across = at(-(tip - root).y, (tip - root).x) * (0.28 * side);
        let mid = (root + tip) * 0.5;
        let (out, back) = if side > 0.0 { (mid - across, mid + across) } else { (mid + across, mid - across) };
        let arcs = [Segment::arc_through([root, out, tip])?, Segment::arc_through([tip, back, root])?];
        let above = Frame { origin: middle - Vec3::Y * 5.6, ..place };
        wings.push(raise(shapes, &above, &[crate::draw::border(arcs)], 0.6)?);
    }
    black.push(head);
    Ok(vec![
        ("Bees: black rings and heads", Look::Black, together(&black)?),
        ("Bees: yellow rings", Look::Yellow, together(&yellow)?),
        ("Bees: chests", Look::Wood, chest),
        ("Bees: wings", Look::Clear, together(&wings)?),
    ])
}
