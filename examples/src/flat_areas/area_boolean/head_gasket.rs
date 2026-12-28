// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The gasket under the head of an engine: lobes joined around the screws, bores and passages cut out.

use super::{ellipse_loop, spline_loop};
use crate::draw::{at, circle, level, polygon, raise, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    area::{self, common, cut, join},
    sketch::Border,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "head_gasket",
    name: "Head gasket of an engine",
    about: "The sheet between an engine block and its head. Its outline is a rounded rectangle joined with a lobe for \
            every screw. The curved water passages are what a ring around a bore has in common with a few wedges, and \
            all openings are cut out in one go.",
    look_at: "The gasket floats above the block with its pistons. Change the number of cylinders or the bore; switch on \
              the tools to see the rings and wedges that shape the passages.",
    variants: &["outlines of lines, arcs, ellipses, splines"],
    settings: &[
        Setting::count("cylinders", "Cylinders", 4, 2, 6),
        Setting::length("bore", "Radius of the bores", 26.0, 20.0, 28.0),
        Setting::angle("passage", "Angle of each water passage", 34.0, 20.0, 46.0),
        Setting::length("float", "Height of the gasket above the block", 36.0, 1.0, 70.0),
    ],
    build,
};

/// From one bore to the next, the half width of the block, and the radius of a screw lobe.
const STEP: f64 = 70.0;
const HALF: f64 = 48.0;
const LOBE: f64 = 13.0;
/// The fire ring of copper around each bore is this wide.
const FIRE: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let cylinders = values.count("cylinders")?;
    let (bore, open, float) = (values.number("bore")?, values.angle("passage")?, values.number("float")?);
    let length = STEP * f64::from(cylinders);
    let middles: Vec<Vec3> = (0..cylinders).map(|i| at(STEP * (f64::from(i) + 0.5), 0.0)).collect();
    let screws: Vec<Vec3> = (0..=cylinders).flat_map(|i| [-HALF, HALF].map(|y| at(STEP * f64::from(i), y))).collect();

    stage.step("Outline", "A rounded rectangle joined with a lobe around every screw.");
    // Room at the left end for the chain that drives the valves.
    let mut outline = vec![rounded_rectangle(at(-56.0, -HALF), at(length + 26.0, HALF), 12.0)?];
    outline.extend(screws.iter().map(|place| circle(*place, LOBE)));
    let plate = join(&outline)?;
    let [plate] = plate.as_slice() else { return Err(Error::broken("the outline is not one area")) };
    let box_area = (length + 82.0) * 2.0 * HALF - (4.0 - PI) * 144.0;
    // Every lobe sits on a straight side, so half of it stands out.
    let lobes_outside = screws.len() as f64 * PI * LOBE * LOBE / 2.0;
    stage.proof("Area of the outline", plate.size, "mm²", box_area + lobes_outside);

    stage.step(
        "Passages",
        "What a ring around each bore has in common with four wedges: curved slots that let the water up.",
    );
    let (near, far) = (bore + FIRE + 2.5, bore + FIRE + 6.5);
    let mut slots: Vec<Border> = Vec::new();
    let mut tools = Vec::new();
    for middle in &middles {
        let ring = [circle(*middle, far), round_hole(*middle, near)];
        let mut wedges = Vec::new();
        for quarter in 0..4 {
            let angle = TAU * (f64::from(quarter) / 4.0) + TAU / 8.0;
            // Long enough that the far side of the triangle stays outside of the ring.
            let reach = far * 1.3;
            let point = |angle: f64| *middle + at(angle.cos(), angle.sin()) * reach;
            wedges.push(polygon(&[*middle, point(angle - open / 2.0), point(angle + open / 2.0)])?);
        }
        for area in common(&ring, &wedges)? {
            slots.extend(area.borders);
        }
        tools.push((ring.to_vec(), wedges));
    }
    let sector = open / 2.0 * (far * far - near * near);
    let found = sector * slots.len() as f64;
    let opened: f64 = slots
        .iter()
        .map(|slot| area::enclosed(&slot.clone()).map(|areas| areas.iter().map(|area| area.size).sum::<f64>()))
        .sum::<Result<f64>>()?;
    stage.proof("Area of the water passages", opened, "mm²", found);

    stage.step(
        "Openings",
        "Bores, screw holes, two oil holes in the shape of ellipses and a spline opening for the chain, all cut out.",
    );
    let chain_points = [
        at(-44.0, -26.0),
        at(-28.0, -30.0),
        at(-18.0, -18.0),
        at(-24.0, 0.0),
        at(-18.0, 20.0),
        at(-30.0, 30.0),
        at(-44.0, 24.0),
        at(-40.0, 0.0),
    ];
    let chain = spline_loop(&chain_points)?;
    let mut openings: Vec<Border> = middles.iter().map(|middle| circle(*middle, bore + FIRE)).collect();
    openings.extend(screws.iter().map(|place| circle(*place, 5.5)));
    openings.push(ellipse_loop(at(length + 13.0, 20.0), Vec3::Y, 11.0, 5.0)?);
    openings.push(ellipse_loop(at(length + 13.0, -20.0), Vec3::Y, 11.0, 5.0)?);
    openings.push(chain.clone());
    openings.extend(slots);
    let gasket = cut(&plate.borders, &openings)?;
    let [gasket] = gasket.as_slice() else { return Err(Error::broken("the gasket is not one area")) };
    let round = f64::from(cylinders) * PI * (bore + FIRE).powi(2) + screws.len() as f64 * PI * 5.5 * 5.5;
    let ovals = 2.0 * PI * 11.0 * 5.0;
    let chain_area = green(&chain)?;
    let holes = round + ovals + chain_area + opened;
    stage.proof("Outline less the gasket", plate.size - gasket.size, "mm²", holes);

    stage.step("Gasket", "The area as a sheet of 2 mm, with a copper ring around each bore to hold the fire in.");
    let sheet = raise(&mut stage.shapes, &level(50.0 + float), &gasket.borders, 2.0)?;
    stage.show("Gasket", Look::Black, sheet)?;
    for (number, middle) in middles.iter().enumerate() {
        let ring = cut(&[circle(*middle, bore + FIRE)], &[circle(*middle, bore)])?;
        let ring = ring.first().ok_or_else(|| Error::broken("no fire ring"))?;
        let body = raise(&mut stage.shapes, &level(50.0 + float - 0.2), &ring.borders, 2.4)?;
        stage.show(format!("Fire ring {}", number + 1), Look::Copper, body)?;
    }
    for (number, (ring, wedges)) in tools.into_iter().enumerate() {
        let under = level(50.0 + float - 6.0);
        let body = raise(&mut stage.shapes, &under, &ring, 1.0)?;
        stage.tool(format!("Ring {}", number + 1), body)?;
        for (quarter, wedge) in wedges.into_iter().enumerate() {
            let body = raise(&mut stage.shapes, &level(50.0 + float - 4.0), &[wedge], 1.0)?;
            stage.tool(format!("Wedge {}.{}", number + 1, quarter + 1), body)?;
        }
    }

    stage.step("Block", "The same outline, with bores and screw holes, 50 mm high, and a piston in each bore.");
    let mut deep: Vec<Border> = middles.iter().map(|middle| circle(*middle, bore)).collect();
    deep.extend(screws.iter().map(|place| circle(*place, 5.5)));
    deep.push(chain);
    let block = cut(&plate.borders, &deep)?;
    let [block] = block.as_slice() else { return Err(Error::broken("the block is not one area")) };
    let block = raise(&mut stage.shapes, &level(0.0), &block.borders, 50.0)?;
    stage.show("Block", Look::Blue, block)?;
    for (number, middle) in middles.iter().enumerate() {
        // The pistons stand at different heights, as in a turning engine.
        let top = [49.0, 30.0, 40.0][number % 3];
        let piston = rod(&mut stage.shapes, *middle + Vec3::Z * 4.0, *middle + Vec3::Z * top, bore - 0.6)?;
        stage.show(format!("Piston {}", number + 1), Look::Aluminium, piston)?;
    }
    Ok(())
}

/// The area inside of a closed curve by Green's theorem, added up over small steps: a second way to measure it.
fn green(outline: &Border) -> Result<f64> {
    let mut sum = 0.0;
    for (_, piece) in outline {
        let steps = 4000;
        let step = (piece.end - piece.start) / f64::from(steps);
        for i in 0..=steps {
            // Simpson's rule: 1 4 2 4 ... 4 1.
            let weight = if i == 0 || i == steps {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            let [point, slope, _] = piece.curve.derivatives(piece.start + step * f64::from(i));
            sum += weight * (point.x * slope.y - point.y * slope.x) * step / 3.0;
        }
    }
    Ok(sum / 2.0)
}
