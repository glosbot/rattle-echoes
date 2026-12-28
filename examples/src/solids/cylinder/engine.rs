// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A one-cylinder engine cut open: liner with cooling fins, piston, rings, pin, rod and crank.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, cut, join, measure,
    solid::{End, cone},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "engine",
    name: "Engine cylinder with piston, cut open",
    about: "The heart of a small air-cooled engine. Liner, fins, piston, rings, pin and crank are all cylinders; the \
            rod is a cone between two eyes. The front half of the hot parts is cut away.",
    look_at: "Turn the crank and watch the piston go up and down, and the rod swing. More fins cool the cylinder better.",
    variants: &["cylinder", "cone, with or without a tip"],
    settings: &[
        Setting::angle("crank", "Angle of the crank", 50.0, 0.0, 360.0),
        Setting::length("bore", "Diameter of the piston", 68.0, 60.0, 80.0),
        Setting::length("stroke", "Way of the piston", 50.0, 40.0, 60.0),
        Setting::count("fins", "Cooling fins", 6, 3, 9),
    ],
    build,
};

/// The radius of the pin in the piston and of the crank pin.
const PIN: f64 = 8.0;
const CRANK_PIN: f64 = 9.0;
/// How far the piston reaches above and below its pin.
const ABOVE: f64 = 24.0;
const BELOW: f64 = 20.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, stroke) = (values.angle("crank")?, values.number("stroke")?);
    let (radius, fins) = (values.number("bore")? / 2.0, values.count("fins")?);
    let throw = stroke / 2.0;
    let long = 4.0 * throw;
    // Where the crank pin and the pin of the piston are now. The crank turns around the y axis.
    let crank = Vec3::new(throw * angle.sin(), 0.0, throw * angle.cos());
    let height = crank.z + (long * long - crank.x * crank.x).sqrt();
    let pin = Vec3::Z * height;
    let top = long + throw + ABOVE + 2.0;
    let foot = throw + 14.0 + 6.0;
    // Everything in front of the middle plane, to be taken away from the hot parts.
    let front = block(&mut stage.shapes, Vec3::new(-200.0, -200.0, foot - 10.0), Vec3::new(200.0, 0.0, 400.0))?;

    stage.step("Crank", "Two round webs, a crank pin between them and a journal behind and in front.");
    let shapes = &mut stage.shapes;
    let back = along_y(shapes, Vec3::ZERO, 8.5, 18.5, throw + 14.0)?;
    let journal = along_y(shapes, Vec3::ZERO, 18.0, 44.0, 12.0)?;
    let pivot = along_y(shapes, crank, -10.0, 10.0, CRANK_PIN)?;
    let crankshaft = join(shapes, &[&back, &journal, &pivot])?;
    stage.show("Crankshaft", Look::Steel, crankshaft)?;
    let web = along_y(&mut stage.shapes, Vec3::ZERO, -18.5, -10.0, throw + 14.0)?;
    let stub = along_y(&mut stage.shapes, Vec3::ZERO, -34.0, -18.0, 12.0)?;
    let cover = join(&stage.shapes, &[&web, &stub])?;
    stage.show("Front web, clear", Look::Clear, cover)?;

    stage.step("Rod", "A cylinder around each pin, and a cone as the shaft between them: thick below, thin above.");
    let shapes = &mut stage.shapes;
    let big = along_y(shapes, crank, -8.0, 8.0, 15.0)?;
    let small = along_y(shapes, pin, -8.0, 8.0, 12.5)?;
    let shank = cone(shapes, End { centre: crank, radius: 7.5 }, End { centre: pin, radius: 5.5 })?;
    let whole = join(shapes, &[&big, &small, &shank])?;
    let holes = [along_y(shapes, crank, -30.0, 30.0, CRANK_PIN)?, along_y(shapes, pin, -30.0, 30.0, PIN)?];
    let rod = cut(shapes, &whole, &[&holes[0], &holes[1]])?;
    stage.show("Rod", Look::Brass, rod)?;

    stage.step("Piston pin", "A cylinder through the piston and the small eye of the rod.");
    let shapes = &mut stage.shapes;
    let inside = radius - 2.0;
    let bolt = along_y(shapes, pin, -inside, inside, PIN)?;
    let volume = measure(shapes, &bolt)?.volume;
    stage.proof("Steel in the pin", volume, "mm³", PI * PIN * PIN * 2.0 * inside);
    stage.show("Piston pin", Look::Steel, bolt)?;

    stage.step("Piston", "A cylinder, hollow from below, with two grooves for rings and a bore for the pin.");
    let shapes = &mut stage.shapes;
    let skin = radius - 0.3;
    let blank = up(shapes, height - BELOW, height + ABOVE, skin, skin)?;
    let hollow = up(shapes, height - BELOW - 1.0, height + 14.0, skin - 5.0, skin - 5.0)?;
    let through = along_y(shapes, pin, -inside, inside, PIN)?;
    let mut tools = vec![hollow, through];
    let mut rings = Vec::new();
    for level in [8.0, 16.0] {
        let low = height + level;
        let outer = up(shapes, low, low + 3.5, radius + 2.0, radius + 2.0)?;
        let inner = up(shapes, low - 1.0, low + 4.5, skin - 3.0, skin - 3.0)?;
        tools.push(cut(shapes, &outer, &[&inner])?);
        let band = up(shapes, low + 0.25, low + 3.25, radius, radius)?;
        let hole = up(shapes, low - 1.0, low + 4.5, skin - 2.6, skin - 2.6)?;
        rings.push(cut(shapes, &band, &[&hole])?);
    }
    let piston = cut(shapes, &blank, &tools.iter().collect::<Vec<_>>())?;
    stage.before("Piston as a full cylinder", blank)?;
    let half = cut(&stage.shapes, &piston, &[&front])?;
    stage.show("Piston, cut open", Look::Aluminium, half)?;
    for (number, ring) in rings.iter().enumerate() {
        let ring = cut(&stage.shapes, ring, &[&front])?;
        stage.show(format!("Ring {}", number + 1), Look::Black, ring)?;
    }

    stage.step(
        "Liner and fins",
        format!("A tube around the piston, with {fins} thin discs that give the heat to the air."),
    );
    let shapes = &mut stage.shapes;
    let tube = up(shapes, foot, top, radius + 6.0, radius + 6.0)?;
    let mut discs = vec![tube];
    let space = (top - foot - 12.0) / f64::from(fins);
    for number in 0..fins {
        let low = foot + 8.0 + space * f64::from(number);
        discs.push(up(shapes, low, low + 3.0, radius + 24.0, radius + 24.0)?);
    }
    let solid = join(shapes, &discs.iter().collect::<Vec<_>>())?;
    let bore = up(shapes, foot - 1.0, top + 1.0, radius, radius)?;
    let liner = cut(shapes, &solid, &[&bore, &front])?;
    let ring = PI * ((radius + 6.0).powi(2) - radius * radius) * (top - foot);
    let fin = PI * ((radius + 24.0).powi(2) - (radius + 6.0).powi(2)) * 3.0;
    let volume = measure(shapes, &liner)?.volume;
    stage.proof("Metal of liner and fins", volume, "mm³", (ring + fin * f64::from(fins)) / 2.0);
    stage.show("Liner with fins, cut open", Look::Grey, liner)?;

    stage.step("Head and plug", "A lid with its own fins, and a spark plug: a few cylinders and a cone.");
    let shapes = &mut stage.shapes;
    let lid = up(shapes, top, top + 10.0, radius + 24.0, radius + 24.0)?;
    let neck = up(shapes, top + 10.0, top + 17.0, radius + 6.0, radius + 6.0)?;
    let cap = up(shapes, top + 17.0, top + 21.0, radius + 18.0, radius + 18.0)?;
    let head = join(shapes, &[&lid, &neck, &cap])?;
    let thread = up(shapes, top - 1.0, top + 22.0, 7.0, 7.0)?;
    let head = cut(shapes, &head, &[&thread, &front])?;
    stage.show("Head, cut open", Look::Red, head)?;
    let shapes = &mut stage.shapes;
    let shaft = up(shapes, top, top + 28.0, 7.0, 7.0)?;
    let nut = up(shapes, top + 21.0, top + 29.0, 10.0, 10.0)?;
    let china = up(shapes, top + 29.0, top + 46.0, 6.5, 4.0)?;
    let clip = up(shapes, top + 46.0, top + 52.0, 3.0, 3.0)?;
    let tip = up(shapes, top - 1.5, top, 0.0, 3.0)?;
    let plug = join(shapes, &[&shaft, &nut, &china, &clip, &tip])?;
    stage.show("Spark plug", Look::White, plug)
}

/// A cylinder or cone that stands on the axis of the liner.
fn up(shapes: &mut Shapes, from: f64, to: f64, low: f64, high: f64) -> Result<Body> {
    cone(shapes, End { centre: Vec3::Z * from, radius: low }, End { centre: Vec3::Z * to, radius: high })
}

/// A cylinder along the y axis, from one y to another, through a point of the middle plane.
fn along_y(shapes: &mut Shapes, at: Vec3, from: f64, to: f64, radius: f64) -> Result<Body> {
    let ends = [from, to].map(|y| End { centre: at + Vec3::Y * y, radius });
    cone(shapes, ends[0], ends[1])
}
