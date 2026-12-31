// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A belt around three pulleys: the hull of the pulleys, made as thick as the belt.

use crate::draw::{circle, level, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Result, Vec3, area, sketch::Border};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "belt_drive",
    name: "Belt drive with three pulleys",
    about: "A motor pulley, a large wheel and an idler on one plate. The belt follows the convex hull of the three \
            circles: straight where it is free, round where it lies on a pulley. The belt has a thickness, which is the \
            sum of that outline and a small disc, and the plate is the hull of the bearing bosses.",
    look_at: "Move the idler and change the sizes: the straight stretches stay tangent to the pulleys. The thin ring in \
              the drawing shows the belt line that was found, before it got its thickness.",
    variants: &["convex hull of areas", "Minkowski sum of two areas"],
    settings: &[
        Setting::length("wheel", "Radius of the large wheel", 42.0, 30.0, 55.0),
        Setting::length("motor", "Radius of the motor pulley", 18.0, 12.0, 26.0),
        Setting::length("idler", "Height of the idler over the middle", 62.0, 45.0, 90.0),
        Setting::length("belt", "Thickness of the belt", 3.0, 1.5, 5.0),
    ],
    build,
};

/// The centres of the motor pulley and the wheel; the idler stands over the middle between them.
const APART: f64 = 140.0;
const IDLER: f64 = 14.0;
/// Width of the pulleys and of the belt, and the radius of the shafts.
const WIDE: f64 = 16.0;
const SHAFT: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wheel, motor) = (values.number("wheel")?, values.number("motor")?);
    let (high, thick) = (values.number("idler")?, values.number("belt")?);
    let pulleys = [
        ("Motor pulley", Vec3::ZERO, motor),
        ("Wheel", Vec3::new(APART, 0.0, 0.0), wheel),
        ("Idler", Vec3::new(APART * 0.4, high, 0.0), IDLER),
    ];

    stage.step(
        "Plate",
        "The hull of a round boss around each shaft, 8 mm thick: nothing sticks out, and no inner corner.",
    );
    let bosses: Vec<_> = pulleys.iter().flat_map(|p| circle(p.1, 14.0)).collect();
    let mut plate: Vec<Border> = vec![area::hull(&bosses, &[])?];
    plate.extend(pulleys.iter().map(|p| round_hole(p.1, SHAFT)));
    let body = raise(&mut stage.shapes, &level(-12.0), &plate, 8.0)?;
    stage.show("Plate", Look::Aluminium, body)?;
    for (name, centre, _) in pulleys {
        let ends = (centre - Vec3::Z * 12.0, centre + Vec3::Z * (WIDE + 4.0));
        let pin = rod(&mut stage.shapes, ends.0, ends.1, SHAFT - 0.1)?;
        stage.show(format!("Shaft of the {}", name.to_lowercase()), Look::Steel, pin)?;
    }

    stage.step("Pulleys", "Three pulleys of different sizes with their bores.");
    for (name, centre, radius) in pulleys {
        let outlines = [circle(centre, radius), round_hole(centre, SHAFT)];
        let body = raise(&mut stage.shapes, &level(0.0), &outlines, WIDE)?;
        stage.show(name, if name == "Idler" { Look::Red } else { Look::Steel }, body)?;
    }

    stage.step("Belt line", "The hull of the three circles. Where it leaves a pulley it runs along the tangent.");
    let circles: Vec<_> = pulleys.iter().flat_map(|p| circle(p.1, p.2)).collect();
    let line = area::hull(&circles, &[])?;
    let length: f64 = line.iter().map(|p| p.1.length()).sum();
    stage.note("Length of the belt at its inner side", length, "mm");
    let straight = line.iter().filter(|p| p.0 == area::BRIDGE).count();
    stage.note("Straight stretches", straight as f64, "");

    stage.step("Thickness", format!("The outline and a disc of {thick} mm added: every point moved out by it."));
    let outer = area::minkowski(std::slice::from_ref(&line), &[circle(Vec3::ZERO, thick)])?;
    let outer: Vec<Border> = outer.into_iter().flat_map(|a| a.borders).collect();
    let belt = area::cut(&outer, std::slice::from_ref(&line))?;
    let Some(belt) = belt.first() else { return Err(Error::broken("no belt is left")) };
    // A convex outline moved out by t gains its length times t and a disc.
    stage.proof(
        "Area of the belt's cross section seen from the front",
        belt.size,
        "mm²",
        length * thick + PI * thick * thick,
    );
    let body = raise(&mut stage.shapes, &level(0.5), &belt.borders, WIDE - 1.0)?;
    stage.show("Belt", Look::Black, body)
}
