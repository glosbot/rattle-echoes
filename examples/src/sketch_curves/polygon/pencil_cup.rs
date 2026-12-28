// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pencil cup with sharpened pencils: the cup and every pencil are regular polygons inside a circle.

use crate::draw::{self, level, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Vec3, common,
    curve::Segment,
    cut, join, measure, moved,
    sketch::{
        Border, Drawing, areas,
        shapes::{Size, polygon},
    },
    solid::{End, cone},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pencil_cup",
    name: "Pencil cup",
    about: "A cup with sharpened pencils. The wall of the cup and the body of each pencil are regular polygons inside a \
            circle: the circle says how much room the shape takes, its corners lie on it. A sharpener cuts a cone, \
            which leaves the wavy edge where the paint ends.",
    look_at: "The orange wires beside the cup are its sketch from above: the polygons and their circles. Give the cup more \
              sides and it gets rounder; look closely at the tips of the pencils.",
    variants: &["around or inside a circle, any number of sides"],
    settings: &[
        Setting::count("sides", "Sides of the cup", 8, 5, 14),
        Setting::count("pencils", "Pencils", 6, 3, 7),
        Setting::length("radius", "Radius of the circle around the cup", 36.0, 32.0, 44.0),
        Setting::length("pencil", "Radius of the circle around a pencil", 4.5, 3.5, 5.5),
    ],
    build,
};

/// Height and wall of the cup, its floor, and the length of the sharpened part of a pencil.
const HIGH: f64 = 90.0;
const WALL: f64 = 3.0;
const FLOOR: f64 = 5.0;
const TIP: f64 = 18.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sides, pencils) = (values.count("sides")?, values.count("pencils")?);
    let (radius, thin) = (values.number("radius")?, values.number("pencil")?);
    let turn = -FRAC_PI_2 + PI / f64::from(sides);
    // The area of a regular polygon inside a circle of this radius.
    let area = |count: u32, r: f64| f64::from(count) / 2.0 * r * r * (TAU / f64::from(count)).sin();

    stage.step(
        "Sketch of the cup",
        format!("Two polygons of {sides} sides inside circles: the outside and, {WALL} mm in, the inside."),
    );
    let outer = drawn(sides, radius, turn)?;
    let inner = drawn(sides, radius - WALL / (PI / f64::from(sides)).cos(), turn)?;
    let mut both = outer.clone();
    polygon(&mut both, Vec3::ZERO, sides, Size::Inside(radius - WALL / (PI / f64::from(sides)).cos()), turn)?;
    let ring = areas(&both)?.into_iter().max_by_key(|a| a.borders.len()).ok_or_else(|| Error::broken("no ring"))?;
    let inner_radius = radius - WALL / (PI / f64::from(sides)).cos();
    stage.proof("Area of the wall seen from above", ring.size, "mm²", area(sides, radius) - area(sides, inner_radius));

    stage.step("Cup", format!("The wall, {HIGH} mm high, on a floor of {FLOOR} mm."));
    let wall = raise(&mut stage.shapes, &level(FLOOR), &ring.borders, HIGH - FLOOR)?;
    let floor = raise(&mut stage.shapes, &level(0.0), &borders(&outer)?, FLOOR)?;
    let cup = join(&stage.shapes, &[&wall, &floor])?;
    let size = area(sides, radius) * HIGH - area(sides, inner_radius) * (HIGH - FLOOR);
    stage.proof("Volume of the cup", measure(&stage.shapes, &cup)?.volume, "mm³", size);
    stage.show("Cup", Look::Clear, cup)?;

    stage.step(
        "Pencils",
        format!("Each is a hexagon inside a circle of {thin} mm, pushed up, then sharpened with a cone."),
    );
    let hexagon = drawn(6, thin, -FRAC_PI_2)?;
    let flat = areas(&hexagon)?;
    let flat = flat.first().ok_or_else(|| Error::broken("no hexagon"))?;
    stage.proof("Area of a pencil", flat.size, "mm²", area(6, thin));
    // The paint, the wood, the lead, the metal band and the rubber of all pencils.
    let mut kinds: [Vec<Body>; 5] = Default::default();
    // The pencils stand in a circle and lean on nothing: each at its own height.
    let around = if pencils > 3 { 0.5 * (radius - WALL) } else { 0.4 * (radius - WALL) };
    // One more lies flat in front of the cup, so that one sees its whole length.
    for number in 0..=pencils {
        let angle = TAU * f64::from(number) / f64::from(pencils) + 0.3;
        let long = 115.0 + f64::from((number * 3) % pencils) * 9.0;
        let place = match number == pencils {
            false => {
                Matrix { origin: Vec3::new(angle.cos() * around, angle.sin() * around, FLOOR), ..Matrix::IDENTITY }
            }
            // Its axis goes to the right, and it rests on one of its flat sides.
            true => Matrix {
                x: -Vec3::Z,
                y: Vec3::Y,
                z: Vec3::X,
                origin: Vec3::new(-70.0, -radius - 20.0, thin * (PI / 6.0).cos()),
            },
        };
        for (kind, body) in kinds.iter_mut().zip(pencil(stage, &hexagon, thin, long)?) {
            kind.push(moved(&mut stage.shapes, &body, &place)?);
        }
    }
    let names = [
        ("Paint", Look::Yellow),
        ("Wood of the tips", Look::Wood),
        ("Lead", Look::Black),
        ("Metal bands", Look::Brass),
        ("Rubbers", Look::Red),
    ];
    for ((name, look), bodies) in names.into_iter().zip(kinds) {
        stage.show(name, look, together(&bodies)?)?;
    }

    stage.step(
        "The sketch",
        "Seen from above: the two polygons of the cup, and in their middle the hexagon of a pencil, four times as large.",
    );
    let beside = Vec3::new(radius * 2.0 + 24.0, 0.0, HIGH);
    let mut seen: Vec<Segment> = vec![draw::arc(beside, radius, 0.0, TAU), draw::arc(beside, thin * 4.0, 0.0, TAU)];
    let large = drawn(6, thin * 4.0, -FRAC_PI_2)?;
    for drawing in [&outer, &inner, &large] {
        for number in 0..drawing.curves.len() as u32 {
            let side = drawing.segment(number)?;
            seen.push(draw::line(side.start_point() + beside, side.end_point() + beside)?);
        }
    }
    let seen = wires(&mut stage.shapes, &seen, 1.0)?;
    stage.mark("Sketch from above", seen)
}

/// A pencil that stands on its rubber at the middle of the sketch: paint, wood, lead, metal band and rubber.
fn pencil(stage: &mut Stage, hexagon: &Drawing, thin: f64, long: f64) -> Result<[Body; 5]> {
    let z = |h: f64| Vec3::Z * h;
    // The paint starts above the band; the cone of the tip narrows to the point at the top.
    let (base, top) = (10.0, 10.0 + long);
    let start = top - TIP;
    let prism = raise(&mut stage.shapes, &level(base), &borders(hexagon)?, long)?;
    // The wood inside the paint: a hexagon that is a little smaller.
    let core = raise(&mut stage.shapes, &level(base), &borders(&drawn(6, thin - 0.4, -FRAC_PI_2)?)?, long)?;
    // What a sharpener leaves: a cylinder up to the start of the tip, and a cone above it.
    let slope = (thin + 0.2 - 0.5) / TIP;
    let lead_low = top - 5.0;
    let narrow = thin + 0.2 - slope * (lead_low - start);
    let below = rod(&mut stage.shapes, z(base - 1.0), z(start), thin + 0.2)?;
    let flank = cone(&mut stage.shapes, end(z(start), thin + 0.2), end(z(lead_low), narrow))?;
    let cutter = join(&stage.shapes, &[&below, &flank])?;
    let painted = common(&stage.shapes, &[&prism, &cutter])?;
    Ok([
        cut(&stage.shapes, &painted, &[&core])?,
        common(&stage.shapes, &[&core, &cutter])?,
        cone(&mut stage.shapes, end(z(lead_low), narrow), end(z(top), 0.5))?,
        rod(&mut stage.shapes, z(4.0), z(base), thin * 0.95)?,
        rod(&mut stage.shapes, z(0.0), z(4.0), thin * 0.85)?,
    ])
}

/// A polygon inside a circle around the middle.
fn drawn(sides: u32, radius: f64, turn: f64) -> Result<Drawing> {
    let mut drawing = Drawing::default();
    polygon(&mut drawing, Vec3::ZERO, sides, Size::Inside(radius), turn)?;
    Ok(drawing)
}

fn borders(drawing: &Drawing) -> Result<Vec<Border>> {
    Ok(areas(drawing)?.into_iter().flat_map(|a| a.borders).collect())
}

fn end(centre: Vec3, radius: f64) -> End {
    End { centre, radius }
}
