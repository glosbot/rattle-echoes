// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two helical gears that mesh: each is its flat outline pushed up while it turns.

use crate::draw::{arc, at, border, level, line, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    curve::Segment,
    measure,
    sketch::Border,
    solid::{Twisted, twisted},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "twisted_gears",
    name: "Helical gear pair",
    about: "Two gears with slanted teeth. Each is one step: the outline with its teeth and the bore is pushed up while it \
            turns. The teeth of the small gear and of the large one slant opposite ways, so that they mesh at every height.",
    look_at: "Turn the pair and look along a tooth. Change the slant of the teeth: at 0 degrees the gears are straight. \
              The teeth still fit into each other.",
    variants: &["with twist, scale and steps", "outline with arcs or circles"],
    settings: &[
        Setting::angle("helix", "Slant of the teeth", 20.0, 0.0, 30.0),
        Setting::length("width", "Width of the gears", 24.0, 14.0, 34.0),
        Setting::count("teeth", "Teeth of the small gear", 14, 12, 18),
    ],
    build,
};

/// The module: the pitch diameter is this times the number of teeth.
const MODULE: f64 = 2.5;
/// The play between two teeth on the pitch circle.
const PLAY: f64 = 0.2;
/// The angle of the flanks at the pitch circle.
const PRESSURE: f64 = 20.0 * PI / 180.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (helix, width) = (values.angle("helix")?, values.number("width")?);
    let small = values.count("teeth")?;
    let large = 28;
    let radius = |teeth: u32| MODULE * f64::from(teeth) / 2.0;
    let apart = radius(small) + radius(large);
    // The surfaces move alike at the pitch circle, in opposite ways
    let turn = |teeth: u32| width * helix.tan() / radius(teeth);
    let place = level(0.0);
    let aside = Frame { origin: Vec3::X * apart, ..place };

    stage.step(
        "Small gear",
        format!("{small} teeth and a bore, turned by {:.0} degrees over {width} mm.", turn(small).to_degrees()),
    );
    let outline = [gear(small, 0.0)?, round_hole(at(0.0, 0.0), 5.0)];
    let one = push(stage, &place, &outline, width, turn(small))?;
    stage.show("Small gear", Look::Brass, one.clone())?;
    // Twisting does not change the volume
    let straight = Twisted { place, borders: &outline, height: width, twist: 0.0, scale: [1.0; 2], steps: None };
    let mut spare = stage.shapes.clone();
    let straight = twisted(&mut spare, &straight)?;
    stage.proof(
        "Volume of the small gear",
        measure(&stage.shapes, &one)?.volume,
        "mm³",
        measure(&spare, &straight)?.volume,
    );

    stage.step("Large gear", "28 teeth, turned the other way: a gap stands where the small gear has a tooth.");
    // A gap points to the small gear: half a tooth further than a tooth at half a turn
    let outline = [gear(large, PI + PI / f64::from(large))?, round_hole(at(0.0, 0.0), 9.0)];
    let two = push(stage, &aside, &outline, width, -turn(large))?;
    stage.show("Large gear", Look::Steel, two.clone())?;
    stage.note("Volume of the large gear", measure(&stage.shapes, &two)?.volume, "mm³");

    stage.step("Shafts", "Two pins in the bores.");
    for (name, x, r) in [("Small shaft", 0.0, 4.8), ("Large shaft", apart, 8.8)] {
        let pin = rod(&mut stage.shapes, Vec3::new(x, 0.0, -6.0), Vec3::new(x, 0.0, width + 6.0), r)?;
        stage.show(name, Look::Grey, pin)?;
    }
    Ok(())
}

fn push(stage: &mut Stage, place: &Frame, borders: &[Border], height: f64, twist: f64) -> Result<echoes_kernel::Body> {
    let step = Twisted { place: *place, borders, height, twist, scale: [1.0; 2], steps: None };
    twisted(&mut stage.shapes, &step)
}

/// The outline of a gear with a tooth around the angle `first`: involute flanks of two straight pieces each.
fn gear(teeth: u32, first: f64) -> Result<Border> {
    let pitch = MODULE * f64::from(teeth) / 2.0;
    let (root, tip, base) = (pitch - 1.25 * MODULE, pitch + MODULE, pitch * PRESSURE.cos());
    let involute = |a: f64| a.tan() - a;
    // Half the angle of a tooth at a radius
    let half = |r: f64| {
        let there = (base / r.max(base)).acos();
        PI / (2.0 * f64::from(teeth)) - PLAY / (2.0 * pitch) + involute(PRESSURE) - involute(there)
    };
    let step = TAU / f64::from(teeth);
    let point = |r: f64, angle: f64| at(r * angle.cos(), r * angle.sin());
    let radii = [root, base.max(root + 0.2), pitch, tip];
    let mut pieces: Vec<Segment> = Vec::new();
    for tooth in 0..teeth {
        let middle = first + step * f64::from(tooth);
        for pair in radii.windows(2) {
            pieces.push(line(point(pair[0], middle - half(pair[0])), point(pair[1], middle - half(pair[1])))?);
        }
        pieces.push(arc(Vec3::ZERO, tip, middle - half(tip), middle + half(tip)));
        for pair in radii.windows(2).rev() {
            pieces.push(line(point(pair[1], middle + half(pair[1])), point(pair[0], middle + half(pair[0])))?);
        }
        pieces.push(arc(Vec3::ZERO, root, middle + half(root), middle + step - half(root)));
    }
    Ok(border(pieces))
}
