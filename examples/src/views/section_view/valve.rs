// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A globe valve cut along its middle: every part gets its own coloured cut face.

use super::cut::{sliced, wall_cut};
use crate::draw::{at, block, circle, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, join,
    solid::{sphere, torus},
};

pub(super) const EXAMPLE: Example = Example {
    key: "valve",
    name: "Globe valve, cut along the flow",
    about: "A valve closes a pipe with a disc that a screw presses onto a ring. All of it happens inside, so one plane is \
            laid through the middle. For every part the section gives the areas where the plane meets its material, and \
            each part gets its own colour there.",
    look_at: "The red body shows the S shaped way of the water: in from the left, up through the yellow seat ring, out to \
              the right. Open the valve and the green disc rises. Pull the cut faces forward to see them alone.",
    variants: &["flat areas with holes where a plane cuts bodies, exact curves"],
    settings: &[
        Setting::length("lift", "How far the valve is open", 6.0, 0.5, 9.0),
        Setting::length("plane", "Cut in front of or behind the middle", 0.0, -4.0, 4.0),
        Setting::length("pull", "Cut faces pulled forward", 0.0, 0.0, 60.0),
    ],
    build,
};

/// Radius of the seat ring outside and inside, and of the stem.
const RING: (f64, f64) = (12.0, 9.0);
const STEM: f64 = 5.0;
/// The packing around the stem: outer radius, lower and upper end.
const PACKING: (f64, f64, f64) = (9.0, 50.0, 58.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lift, plane, pull) = (values.number("lift")?, values.number("plane")?, values.number("pull")?);
    let place = (plane, pull);

    stage.step("Body", "A ball of 80 mm with two flanged ports, a slanted wall inside and an open neck on top.");
    let body = body(&mut stage.shapes)?;
    stage.step(
        "Inner parts",
        "Seat ring, disc, stem, bonnet, packing, gland nut and hand wheel. None overlaps another.",
    );
    let shapes = &mut stage.shapes;
    let ring = tube(shapes, RING.0, RING.1, 4.0, 7.0)?;
    let disc = rod(shapes, Vec3::Z * (7.0 + lift), Vec3::Z * (15.0 + lift), 11.5)?;
    let stem = rod(shapes, Vec3::Z * (15.0 + lift), Vec3::Z * (90.0 + lift), STEM)?;
    let bonnet = bonnet(shapes)?;
    let packing = tube(shapes, PACKING.0, STEM, PACKING.1, PACKING.2)?;
    let gland = tube(shapes, 12.0, STEM, PACKING.2, 65.0)?;
    let wheel = wheel(shapes, 80.0 + lift)?;

    stage.step("Section", "An upright plane along the pipe. The half in front is taken away.");
    sliced(stage, "Body", &body, (Look::Aluminium, Look::Red), place)?;
    sliced(stage, "Bonnet", &bonnet, (Look::Grey, Look::Blue), place)?;
    let seat = sliced(stage, "Seat ring", &ring, (Look::Brass, Look::Yellow), place)?;
    sliced(stage, "Disc", &disc, (Look::Brass, Look::Green), place)?;
    sliced(stage, "Stem", &stem, (Look::Steel, Look::White), place)?;
    let soft = sliced(stage, "Packing", &packing, (Look::Black, Look::Black), place)?;
    sliced(stage, "Gland nut", &gland, (Look::Brass, Look::Yellow), place)?;
    sliced(stage, "Hand wheel", &wheel, (Look::Black, Look::Red), place)?;
    stage.proof("Cut area of the seat ring", seat, "mm²", wall_cut(RING.0, RING.1, plane, 3.0));
    stage.proof("Cut area of the packing", soft, "mm²", wall_cut(PACKING.0, STEM, plane, PACKING.2 - PACKING.1));
    Ok(())
}

/// A ring around the upright axis between two heights.
fn tube(shapes: &mut Shapes, outer: f64, inner: f64, low: f64, high: f64) -> Result<Body> {
    let whole = rod(shapes, Vec3::Z * low, Vec3::Z * high, outer)?;
    let bore = rod(shapes, Vec3::Z * (low - 1.0), Vec3::Z * (high + 1.0), inner)?;
    cut(shapes, &whole, &[&bore])
}

fn body(shapes: &mut Shapes) -> Result<Body> {
    let x = |x: f64| Vec3::X * x;
    let parts = [
        sphere(shapes, Vec3::ZERO, 40.0)?,
        rod(shapes, x(-66.0), x(66.0), 19.0)?,
        rod(shapes, x(-72.0), x(-60.0), 31.0)?,
        rod(shapes, x(60.0), x(72.0), 31.0)?,
        rod(shapes, Vec3::Z * 20.0, Vec3::Z * 44.0, 21.0)?,
        rod(shapes, Vec3::Z * 37.0, Vec3::Z * 44.0, 25.0)?,
    ];
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    // The two chambers, one below the wall with the seat and one above it, as seen from the front.
    let chamber = |shapes: &mut Shapes, turn: f64| {
        let corners = [
            (-38.0, -11.0),
            (-22.0, -26.0),
            (4.0, -26.0),
            (13.0, -16.0),
            (13.0, -4.0),
            (-13.0, -4.0),
            (-22.0, 11.0),
            (-38.0, 11.0),
        ];
        let outline = polygon(&corners.map(|(x, z)| at(turn * x, turn * z)))?;
        let front = Frame { origin: Vec3::Y * 13.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        raise(shapes, &front, &[outline], 26.0)
    };
    let mut hollow = vec![chamber(shapes, 1.0)?, chamber(shapes, -1.0)?];
    hollow.push(rod(shapes, x(-74.0), x(-37.0), 12.5)?);
    hollow.push(rod(shapes, x(37.0), x(74.0), 12.5)?);
    hollow.push(rod(shapes, Vec3::Z * -6.0, Vec3::Z * 6.0, RING.1)?);
    hollow.push(rod(shapes, Vec3::Z * 15.0, Vec3::Z * 46.0, 14.0)?);
    for side in [-66.0, 66.0] {
        for (y, z) in [(0.0, 25.0), (0.0, -25.0), (25.0, 0.0), (-25.0, 0.0)] {
            let middle = Vec3::new(side, y, z);
            hollow.push(rod(shapes, middle - x(8.0), middle + x(8.0), 3.5)?);
        }
    }
    cut(shapes, &whole, &hollow.iter().collect::<Vec<_>>())
}

/// The lid of the neck, with the guide for the stem and the room for the packing.
fn bonnet(shapes: &mut Shapes) -> Result<Body> {
    let up = |z: f64| Vec3::Z * z;
    let parts = [
        rod(shapes, up(36.0), up(44.0), 14.0)?,
        rod(shapes, up(44.0), up(52.0), 24.0)?,
        rod(shapes, up(52.0), up(PACKING.2), 14.0)?,
    ];
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let guide = rod(shapes, up(30.0), up(PACKING.1), STEM)?;
    let chamber = rod(shapes, up(PACKING.1), up(70.0), PACKING.0)?;
    cut(shapes, &whole, &[&guide, &chamber])
}

/// A hand wheel at this height, with its hub around the stem.
fn wheel(shapes: &mut Shapes, height: f64) -> Result<Body> {
    let axis = Axis { origin: Vec3::Z * (height + 4.0), direction: Vec3::Z };
    let parts = [
        torus(shapes, &axis, 32.0, 4.0)?,
        raise(shapes, &level(height), &[circle(at(0.0, 0.0), 10.0)], 9.0)?,
        block(shapes, Vec3::new(-31.0, -2.5, height + 2.0), Vec3::new(31.0, 2.5, height + 6.0))?,
        block(shapes, Vec3::new(-2.5, -31.0, height + 2.0), Vec3::new(2.5, 31.0, height + 6.0))?,
    ];
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let bore = rod(shapes, Vec3::Z * (height - 1.0), Vec3::Z * (height + 12.0), STEM)?;
    cut(shapes, &whole, &[&bore])
}
