// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An extraction hood with its duct: a canopy with straight walls, a piece from rectangle to round, a pipe around the
//! corner and a mouth that goes on smoothly from it.

use crate::draw::{arc, border, level, line, rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3, curve, cut, measure,
    sketch::Border,
    solid::{Loft, LoftEnd, LoftWays, Section, loft_with},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "range_hood",
    name: "Extraction hood over a stove",
    about: "Four lofts in a row carry the air. The canopy has flat walls between two rectangles, the next piece turns \
            the rectangle into a circle, a pipe follows a line around the corner, and the mouth at its end widens \
            without a kink.",
    look_at: "Cut open, one sees that every piece is hollow and that the walls join exactly. Make the duct wider or the \
              transition taller, and switch off the cut to see it whole.",
    variants: &[
        "with holes",
        "straight (ruled) between all outlines",
        "two outlines of lines, same number of corners",
        "two outlines, bent or different",
        "outlines with different numbers of corners",
        "ends that begin in a given direction or with a given strength",
        "centre line around a corner",
        "along a centre line",
        "ends that go on smoothly from the faces beside them (G1, G2)",
    ],
    settings: &[
        Setting::length("duct", "Radius of the duct", 6.0, 4.5, 7.0),
        Setting::length("rise", "Height of the transition", 11.0, 8.0, 17.0),
        Setting::length("wall", "Thickness of the walls", 0.75, 0.5, 1.25),
        Setting::length("reach", "Reach of the pipe to the side", 17.0, 13.0, 23.0),
        Setting::switch("open", "Cut open", true),
    ],
    build,
};

/// Half sides of the canopy below and above, and its height.
const LOW: [f64; 2] = [23.0, 16.0];
const HIGH: [f64; 2] = [10.0, 8.0];
const CANOPY: f64 = 14.0;
/// The height of the upright rim below the canopy.
const RIM: f64 = 4.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (duct, rise) = (values.number("duct")?, values.number("rise")?);
    let (wall, reach) = (values.number("wall")?, values.number("reach")?);

    stage
        .step("Canopy", "Two rectangles, each with a smaller one as a hole, and straight lines from corner to corner.");
    let low = (level(0.0), rectangles(LOW, wall)?);
    let top = (level(CANOPY), rectangles(HIGH, wall)?);
    let ruled = LoftWays { ruled: true, ..LoftWays::default() };
    let canopy = through(&mut stage.shapes, &[low, top.clone()], None, &ruled)?;
    // A prismatoid: the areas below, halfway and on top. The inner one is taken off.
    let area = |half: [f64; 2], less: f64| 4.0 * (half[0] - less) * (half[1] - less);
    let middle = [(LOW[0] + HIGH[0]) / 2.0, (LOW[1] + HIGH[1]) / 2.0];
    let volume = |less: f64| CANOPY / 6.0 * (area(LOW, less) + 4.0 * area(middle, less) + area(HIGH, less));
    let expected = volume(0.0) - volume(wall);
    stage.proof("Volume of the canopy", measure(&stage.shapes, &canopy)?.volume, "mm³", expected);

    stage.step(
        "Transition",
        "From four corners to none: the rectangle turns into a circle, leaving and arriving straight up.",
    );
    let up = || LoftEnd::Along { direction: Vec3::Z, weight: 0.8 };
    // The circles begin at the front, where the cut takes the wall away anyway.
    let ring = |out: f64, from: f64| {
        let wall_ring = |r: f64, a: f64, b: f64| border([arc(Vec3::ZERO, r, a, b)]);
        vec![wall_ring(out, from, from + 2.0 * PI), wall_ring(out - wall, from + 2.0 * PI, from)]
    };
    let mouth = (level(CANOPY + rise), ring(duct, -PI / 2.0));
    let ways = LoftWays { ends: [up(), up()], ..LoftWays::default() };
    let transition = through(&mut stage.shapes, &[top, mouth.clone()], None, &ways)?;

    stage.step("Pipe", "A ring at both ends and a centre line with a corner: the walls meet in a mitre.");
    let corner = Vec3::new(0.0, 0.0, CANOPY + rise + 12.0);
    let end = corner + Vec3::new(reach, 0.0, 0.0);
    let way = [line(Vec3::new(0.0, 0.0, CANOPY + rise), corner)?, line(corner, end)?];
    let turned = Frame::new(end, Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("the end of the pipe"))?;
    let pipe = through(&mut stage.shapes, &[mouth, (turned, ring(duct, PI))], Some(&way), &LoftWays::default())?;
    let ring_area = PI * (duct * duct - (duct - wall) * (duct - wall));
    stage.proof("Volume of the pipe", measure(&stage.shapes, &pipe)?.volume, "mm³", ring_area * (12.0 + reach));

    stage.step("Mouth", "A wider ring further out. It begins as the pipe ends, in the same direction.");
    let wide = duct + 2.5;
    let far = Frame { origin: end + Vec3::new(7.0, 0.0, 0.0), ..turned };
    let lip = ring(wide, PI);
    let beside = LoftEnd::Beside { body: &pipe, bends: false, weight: 1.0 };
    let ways = LoftWays { ends: [beside, LoftEnd::Free], ..LoftWays::default() };
    let cowl = through(&mut stage.shapes, &[(turned, ring(duct, PI)), (far, lip)], None, &ways)?;

    stage.step("Rim", "An upright frame under the canopy.");
    let rim = crate::draw::raise(&mut stage.shapes, &level(-RIM), &rectangles(LOW, wall)?, RIM)?;

    let parts = [
        ("Rim", Look::Black, rim),
        ("Canopy", Look::Steel, canopy),
        ("Transition", Look::Aluminium, transition),
        ("Pipe", Look::Aluminium, pipe),
        ("Mouth", Look::Copper, cowl),
    ];
    if values.is_on("open")? {
        stage.step("Look inside", "The front half is taken away.");
        let front = crate::draw::block(&mut stage.shapes, Vec3::new(-35.0, -30.0, -10.0), Vec3::new(50.0, 0.0, 70.0))?;
        for (name, look, body) in parts {
            stage.before(format!("{name}, whole"), body.clone())?;
            let half = cut(&stage.shapes, &body, &[&front])?;
            stage.show(name, look, half)?;
        }
        let drawn = wires(&mut stage.shapes, &way, 0.45)?;
        stage.mark("Centre line of the pipe", drawn)
    } else {
        for (name, look, body) in parts {
            stage.show(name, look, body)?;
        }
        Ok(())
    }
}

/// A rectangle by its half sides, with a hole that leaves the wall.
fn rectangles([x, y]: [f64; 2], wall: f64) -> Result<Vec<Border>> {
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let inner = rectangle(at(wall - x, wall - y), at(x - wall, y - wall))?;
    let backwards = inner.iter().rev().enumerate().map(|(i, (_, piece))| (i as u32, piece.reversed())).collect();
    Ok(vec![rectangle(at(-x, -y), at(x, y))?, backwards])
}

fn through(
    shapes: &mut Shapes,
    places: &[(Frame, Vec<Border>)],
    centre_line: Option<&[curve::Segment]>,
    ways: &LoftWays,
) -> Result<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line, closed: false, solid: true };
    loft_with(shapes, &step, ways)
}
