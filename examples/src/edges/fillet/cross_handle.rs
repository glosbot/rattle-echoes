// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The handle of a tap: a hub and four arms that go over into each other.

use super::{edges, round, same};
use crate::draw::{at, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3, cut,
    edge::{Radius, Rounding, fillet},
    join,
    solid::sphere,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "cross_handle",
    name: "Cross handle of a tap",
    about: "A handle that one turns with wet hands. Where the round arms leave the round hub, the edge is a curve in space, \
            and the ball follows it. The rim on top is a wave: its radius grows and shrinks four times on the way around. \
            The two flat sides for a wrench have soft edges where they meet the round collar.",
    look_at: "Look at the places where the arms leave the hub: make the radius there small to see the curve that the ball \
              follows. Then set the wave of the rim to its smallest value, and the rim becomes an even one.",
    variants: &[
        "ellipse, or edge between two round faces",
        "straight edge beside bent faces",
        "radius that changes along the edge: two ends, several places",
        "circle: rim of a pin or hole",
    ],
    settings: &[
        Setting::length("arms", "Radius between hub and arms", 5.0, 1.0, 6.0),
        Setting::length("wave", "Largest radius of the rim", 7.0, 2.0, 8.0),
        Setting::length("flats", "Radius beside the flat sides", 2.0, 0.5, 3.0),
        Setting::length("reach", "Length of the arms", 42.0, 34.0, 50.0),
    ],
    build,
};

/// The hub and its height, the collar below it, half the distance of its flat sides, and the arms.
const HUB: f64 = 17.0;
const TOP: f64 = 34.0;
const COLLAR: f64 = 14.0;
const FLAT: f64 = 11.0;
const ARM: f64 = 6.0;
const ARMS: f64 = 13.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (arms, wave, flats, reach) =
        (values.number("arms")?, values.number("wave")?, values.number("flats")?, values.number("reach")?);

    stage.step(
        "Collar",
        "A round collar with two flat sides for a wrench. Their four upright edges lie beside a round wall.",
    );
    let shapes = &mut stage.shapes;
    let round_bar = rod(shapes, Vec3::Z * -16.0, Vec3::ZERO, COLLAR)?;
    let slab = polygon(&[at(-20.0, -FLAT), at(20.0, -FLAT), at(20.0, FLAT), at(-20.0, FLAT)])?;
    let slab = raise(shapes, &level(-20.0), &[slab], 30.0)?;
    let collar = echoes_kernel::intersect(shapes, &round_bar, &slab)?;
    let collar = round(shapes, &collar, &[(&|p| same(p.y.abs(), FLAT) && p.z < -1.0 && p.z > -15.0, flats)])?;

    stage.step(
        "Hub",
        format!("An upright cylinder. The radius of its rim changes four times between 2 mm and {wave} mm."),
    );
    let shapes = &mut stage.shapes;
    let hub = rod(shapes, Vec3::ZERO, Vec3::Z * TOP, HUB)?;
    let faces = topology(shapes, &hub)?;
    let places = (0..=8).map(|step| (f64::from(step) / 8.0, if step % 2 == 0 { 2.0 } else { wave })).collect();
    let rim = Rounding { edges: edges(&faces, |p| same(p.z, TOP)), radius: Radius::Along(places), smooth: false };
    let hub = fillet(shapes, &hub, &faces, &[rim], true)?;

    stage.step("Arms", "Two round bars that cross each other in the middle of the hub, with balls at their ends.");
    let shapes = &mut stage.shapes;
    let mut parts = vec![hub, collar];
    for way in [Vec3::X, Vec3::Y] {
        let (from, to) = (Vec3::Z * ARMS - way * reach, Vec3::Z * ARMS + way * reach);
        parts.extend([rod(shapes, from, to, ARM)?, sphere(shapes, from, 9.0)?, sphere(shapes, to, 9.0)?]);
    }
    let sharp = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    stage.before("Handle with sharp edges at the arms", sharp.clone())?;

    stage.step("Between hub and arms", format!("A ball of {arms} mm rolls around each arm and adds a hollow curve."));
    let beside = |p: Vec3| same(p.x.hypot(p.y), HUB) && p.z > 1.0 && p.z < ARMS + ARM + 0.1;
    let body = round(&mut stage.shapes, &sharp, &[(&beside, arms)])?;
    let hole = rod(&mut stage.shapes, Vec3::Z * -20.0, Vec3::Z * 8.0, 6.0)?;
    let body = cut(&stage.shapes, &body, &[&hole])?;
    stage.show("Handle", Look::Brass, body)
}
