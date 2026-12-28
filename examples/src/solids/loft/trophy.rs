// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A twisted ring on a plinth: a loft that leads back to where it began, turned to another corner.

use crate::draw::{at, level, polygon, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::Segment,
    measure,
    sketch::Border,
    solid::{Loft, LoftWays, Section, loft_with},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "trophy",
    name: "Trophy with a twisted ring",
    about: "A ring without a beginning. Squares stand around a circle, each turned a little further than the one \
            before, and the last leads back to the first, so that the faces arrive at another corner. The plinth is a \
            straight loft between two octagons.",
    look_at: "Follow one edge of the ring: after a whole round it arrives one or more corners further. Change the twist \
              and the number of squares, and switch on the squares.",
    variants: &[
        "back to the first outline (closed)",
        "closed loft whose outline comes back turned to another corner",
        "straight (ruled) between all outlines",
        "many outlines",
        "two outlines of lines, same number of corners",
    ],
    settings: &[
        Setting::count("corners", "Corners by which the ring turns", 3, 1, 4),
        Setting::count("squares", "Squares around the ring", 32, 20, 40),
        Setting::length("thick", "Thickness of the ring", 10.0, 6.0, 12.0),
    ],
    build,
};

/// Radius of the ring and the height of its middle.
const BIG: f64 = 24.0;
const HEART: f64 = 43.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Plinth", "Two octagons, the upper one smaller, and flat sides between them.");
    let eight = |r: f64| -> Result<Vec<Border>> {
        let corner = |i: u32| {
            let (sin, cos) = ((f64::from(i) + 0.5) * TAU / 8.0).sin_cos();
            at(r * cos, r * sin)
        };
        Ok(vec![polygon(&(0..8).map(corner).collect::<Vec<_>>())?])
    };
    let places = [(level(0.0), eight(20.0)?), (level(9.0), eight(15.0)?)];
    let plinth = straight(&mut stage.shapes, &places, false)?;
    let area = |r: f64| 2.0 * 2f64.sqrt() * r * r;
    let volume = 9.0 / 6.0 * (area(20.0) + 4.0 * area(17.5) + area(15.0));
    stage.proof("Volume of the plinth", measure(&stage.shapes, &plinth)?.volume, "mm³", volume);
    stage.show("Plinth", Look::Black, plinth)?;

    let turn = values.count("corners")?;
    let count = values.count("squares")?;
    stage.step(
        "Ring",
        format!("{count} squares around a circle and straight sides. After a round they have turned {turn} corners."),
    );
    let thick = values.number("thick")?;
    let half = thick / 2.0 * 2f64.sqrt();
    let mut places = Vec::new();
    let mut drawn: Vec<Segment> = Vec::new();
    for i in 0..count {
        let share = f64::from(i) / f64::from(count);
        let angle = share * TAU - PI / 2.0;
        let out = Vec3::new(angle.cos(), 0.0, angle.sin());
        let along = Vec3::new(-angle.sin(), 0.0, angle.cos());
        let place = Frame::new(Vec3::new(0.0, 0.0, HEART) + out * BIG, along, out)
            .ok_or_else(|| Error::broken("a place on the ring"))?;
        let corner = |k: u32| {
            let angle = PI / 4.0 + f64::from(k) * PI / 2.0 + share * f64::from(turn) * PI / 2.0;
            at(half * angle.cos(), half * angle.sin())
        };
        let square = polygon(&[corner(0), corner(1), corner(2), corner(3)])?;
        let moved = echoes_kernel::Matrix { origin: place.origin, x: place.x, y: place.y, z: place.z };
        for (_, side) in &square {
            drawn.push(side.moved(&moved).ok_or_else(|| Error::broken("a side of a square"))?);
        }
        places.push((place, vec![square]));
    }
    let lines = wires(&mut stage.shapes, &drawn, 0.3)?;
    stage.tool("Squares around the ring", lines)?;
    let ring = straight(&mut stage.shapes, &places, true)?;
    stage.show("Twisted ring", Look::Brass, ring)?;

    stage.step("Post", "A round pin from the plinth into the ring.");
    let top = HEART - BIG - thick / 2.0 + 1.0;
    let post = rod(&mut stage.shapes, Vec3::new(0.0, 0.0, 9.0), Vec3::new(0.0, 0.0, top), 3.0)?;
    stage.show("Post", Look::Steel, post)
}

/// Straight lines from each outline to the next one.
fn straight(shapes: &mut Shapes, places: &[(Frame, Vec<Border>)], closed: bool) -> Result<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed, solid: true };
    loft_with(shapes, &step, &LoftWays { ruled: true, ..LoftWays::default() })
}
