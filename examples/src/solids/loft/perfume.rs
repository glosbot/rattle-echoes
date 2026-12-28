// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A perfume bottle: thick glass that follows four rails, a stopper with a round tip and a collar around the neck.

use crate::draw::{arc, at, block, border, circle, level, polygon, raise, rod, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    sketch::Border,
    solid::{Loft, LoftEnd, LoftWays, Section, loft_with},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "perfume",
    name: "Perfume bottle with stopper",
    about: "The glass is one loft through two squares with round holes: four rails from corner to corner give it its \
            belly. The stopper ends in a round tip, and a collar that follows a closed circle sits around the neck.",
    look_at: "The front half is cut away to show the thickness of the glass. Change the belly of the rails, and switch \
              off the cut to see the whole bottle.",
    variants: &[
        "along rails",
        "rails together with holes, in a closed loft, or around a corner",
        "with holes",
        "closed centre line",
        "along a centre line",
        "back to the first outline (closed)",
        "round tip at a point",
        "to a point at an end",
    ],
    settings: &[
        Setting::length("belly", "Belly of the bottle", 15.0, 11.0, 18.0),
        Setting::length("tall", "Height of the glass", 32.0, 26.0, 40.0),
        Setting::length("stopper", "Height of the stopper", 14.0, 9.0, 20.0),
        Setting::switch("open", "Cut open", true),
    ],
    build,
};

/// Half sides of the foot and of the shoulder.
const FOOT: f64 = 9.0;
const SHOULDER: f64 = 5.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (belly, tall) = (values.number("belly")?, values.number("tall")?);
    let square = |half: f64| [at(half, half), at(-half, half), at(-half, -half), at(half, -half)];

    stage.step("Rails", "Four curves lead from the corners below to the corners above and bulge on the way.");
    let mut rails = Vec::new();
    for i in 0..4 {
        let up = |half: f64, z: f64| square(half)[i] + Vec3::new(0.0, 0.0, z);
        let points = [up(FOOT, 0.0), up(belly, 0.35 * tall), up(SHOULDER, tall)];
        let curve = Spline::through_with(&points, false, &[None; 3])?;
        let (start, end) = curve.domain();
        rails.push(vec![Segment { curve: Curve::Spline(curve.into()), start, end }]);
    }
    let drawn: Vec<Segment> = rails.iter().flatten().cloned().collect();
    let lines = wires(&mut stage.shapes, &drawn, 0.5)?;
    stage.tool("Rails", lines)?;

    stage.step("Glass", "A square with a round hole at the foot and a smaller one at the shoulder, along the rails.");
    let ring = |half: f64, hole: f64| -> Result<Vec<Border>> {
        Ok(vec![polygon(&square(half))?, round_hole(Vec3::ZERO, hole)])
    };
    let places = [(level(0.0), ring(FOOT, 6.0)?), (level(tall), ring(SHOULDER, 3.0)?)];
    let glass = through(&mut stage.shapes, &places, &rails, None, false, &LoftWays::default())?;

    stage.step("Floor and neck", "A plate closes the bottle below, a short tube stands on top.");
    let floor = raise(&mut stage.shapes, &level(-3.0), &[polygon(&square(FOOT))?], 3.0)?;
    let neck = raise(&mut stage.shapes, &level(tall), &[circle(Vec3::ZERO, 4.5), round_hole(Vec3::ZERO, 3.0)], 8.0)?;

    stage.step("Collar", "Four discs stand across a circle; the loft follows it and comes back to the first disc.");
    let height = tall + 3.0;
    let middle = Curve::Circle { frame: level(height), radius: 6.0 };
    let way = [Segment { curve: middle, start: -PI / 2.0, end: 3.0 * PI / 2.0 }];
    let mut places = Vec::new();
    for i in 0..4 {
        let angle = f64::from(i) * TAU / 4.0 - PI / 2.0;
        let out = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let place = Frame::new(out * 6.0 + Vec3::new(0.0, 0.0, height), Vec3::Z.cross(out), out)
            .ok_or_else(|| Error::broken("a place on the collar"))?;
        places.push((place, vec![circle(Vec3::ZERO, 1.5)]));
    }
    let collar = through(&mut stage.shapes, &places, &[], Some(&way), true, &LoftWays::default())?;

    stage.step("Stopper", "A plug in the neck, and above it discs that widen and end in a round tip.");
    let high = values.number("stopper")?;
    let base = tall + 8.0;
    let disc = |z: f64, r: f64| (level(z), vec![border([arc(Vec3::ZERO, r, -PI / 2.0, 3.0 * PI / 2.0)])]);
    let places = [disc(base, 4.0), disc(base + 0.35 * high, 7.0), (level(base + high), vec![])];
    let ways = LoftWays { ends: [LoftEnd::Free, LoftEnd::Round { weight: 1.0 }], ..LoftWays::default() };
    let knob = through(&mut stage.shapes, &places, &[], None, false, &ways)?;
    let plug = rod(&mut stage.shapes, Vec3::new(0.0, 0.0, base - 6.0), Vec3::new(0.0, 0.0, base), 2.8)?;

    let parts = [
        ("Glass", Look::Blue, glass),
        ("Floor", Look::Blue, floor),
        ("Neck", Look::Aluminium, neck),
        ("Collar", Look::Brass, collar),
        ("Plug", Look::Clear, plug),
        ("Stopper", Look::Yellow, knob),
    ];
    if values.is_on("open")? {
        stage.step("Look inside", "The front half of glass, floor and neck is taken away.");
        let front = block(&mut stage.shapes, Vec3::new(-30.0, -30.0, -5.0), Vec3::new(30.0, 0.0, tall + 8.0))?;
        for (name, look, body) in parts {
            if matches!(name, "Glass" | "Floor" | "Neck") {
                stage.before(format!("{name}, whole"), body.clone())?;
                let half = cut(&stage.shapes, &body, &[&front])?;
                stage.show(name, look, half)?;
            } else {
                stage.show(name, look, body)?;
            }
        }
    } else {
        for (name, look, body) in parts {
            stage.show(name, look, body)?;
        }
    }
    Ok(())
}

fn through(
    shapes: &mut Shapes,
    places: &[(Frame, Vec<Border>)],
    rails: &[Vec<Segment>],
    centre_line: Option<&[Segment]>,
    closed: bool,
    ways: &LoftWays,
) -> Result<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    loft_with(shapes, &Loft { sections: &sections, rails, centre_line, closed, solid: true }, ways)
}
