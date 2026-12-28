// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bus stop whose roof is a saddle: it looks bent, and every timber under it is straight.

use crate::draw::{block, level, line, raise, rectangle, rod, together, wires};
use crate::surfaces::patch::{plate, volume_between};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Result, Vec3, measure, surface::ruled_between, topology};

pub(super) const EXAMPLE: Example = Example {
    key: "bus_stop",
    name: "Bus stop with a saddle roof",
    about: "A shelter for a bus stop, 1 to 25. Its roof is the ruled surface between two beams that are not in one plane: \
            one rises to the right and the other one falls. The result is a saddle, called a hyperbolic paraboloid. It has \
            straight lines in two directions, so it can be built from straight timber.",
    look_at: "The timbers under the roof run both ways and each one is straight. Set the lift to 0 and the two beams lie \
              in one plane: the saddle becomes flat.",
    variants: &["between two curves"],
    settings: &[
        Setting::length("lift", "Rise and fall of the corners", 26.0, 0.0, 32.0),
        Setting::length("length", "Half length of the roof", 70.0, 55.0, 90.0),
        Setting::length("depth", "Half depth of the roof", 42.0, 32.0, 52.0),
        Setting::count("timbers", "Timbers each way", 7, 3, 11),
    ],
    build,
};

/// Height of the middle of the roof, thickness of the roof skin, radius of the timbers.
const HIGH: f64 = 100.0;
const SKIN: f64 = 2.0;
const TIMBER: f64 = 1.7;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lift, a, b) = (values.number("lift")?, values.number("length")?, values.number("depth")?);
    let timbers = values.count("timbers")?;
    // The height of the saddle above a place of the ground.
    let height = |x: f64, y: f64| HIGH - lift * x * y / (a * b);
    let on = |x: f64, y: f64| Vec3::new(x, y, height(x, y));

    stage.step(
        "Two straight beams",
        format!("Front and back edge of the roof. One end of each is {lift} mm higher than the middle."),
    );
    let (front, back) = (line(on(-a, -b), on(a, -b))?, line(on(-a, b), on(a, b))?);
    let both = wires(&mut stage.shapes, [&front, &back], 2.5)?;
    stage.tool("The two lines", both)?;

    stage.step("Ruled surface between them", "Points at the same share of both lines are joined by straight lines.");
    let sheet = ruled_between(&mut stage.shapes, &front, &back)?;
    stage.before("Roof without thickness", sheet.clone())?;
    // The same area by Simpson's rule over the ground plan.
    let steps = 200;
    let weight = |i: i32| {
        f64::from(if i == 0 || i == steps {
            1
        } else if i % 2 == 1 {
            4
        } else {
            2
        })
    };
    let mut area = 0.0;
    for i in 0..=steps {
        for j in 0..=steps {
            let (x, y) =
                (a * (2.0 * f64::from(i) / f64::from(steps) - 1.0), b * (2.0 * f64::from(j) / f64::from(steps) - 1.0));
            let slope = (lift / (a * b)).powi(2) * (x * x + y * y);
            area += weight(i) * weight(j) * (1.0 + slope).sqrt();
        }
    }
    area *= 4.0 * a * b / (9.0 * f64::from(steps * steps));
    stage.proof("Area of the roof surface", measure(&stage.shapes, &sheet)?.area, "mm²", area);
    // The other straight lines of a saddle: across the ones that were drawn.
    let parts = topology(&stage.shapes, &sheet)?;
    let face = parts.faces.first().ok_or_else(|| Error::broken("no roof"))?;
    let surface = stage.shapes.surfaces[face.surface as usize].clone();
    let probe = (on(0.3 * a, -0.6 * b) + on(0.3 * a, 0.8 * b)) / 2.0;
    let foot = surface.nearest(probe);
    stage.proof(
        "A crosswise straight line stays on the roof",
        1.0 + (surface.point(foot.u, foot.v) - probe).length(),
        "mm",
        1.0,
    );

    stage.step("Roof skin", format!("The surface gets {SKIN} mm towards the ground."));
    let skin = plate(&mut stage.shapes, &sheet, -SKIN)?;
    let areas = volume_between(&mut stage.shapes, &sheet, -SKIN, 0.0)?;
    stage.proof("Volume of the skin, and from three areas", measure(&stage.shapes, &skin)?.volume, "mm³", areas);
    stage.show("Roof of clear plates", Look::Clear, skin)?;

    stage.step(
        "Straight timbers",
        format!("{timbers} from front to back and {timbers} from left to right, in two layers."),
    );
    // Below the skin by its thickness and the radius of a timber, more where the roof is steep.
    let steep = (1.0 + (lift / a).powi(2) + (lift / b).powi(2)).sqrt();
    let under = |x: f64, y: f64, layer: f64| on(x, y) - Vec3::Z * ((SKIN + TIMBER * layer) * steep + 0.1);
    let share = |k: u32| 1.92 * f64::from(k) / f64::from(timbers - 1) - 0.96;
    let across: Vec<_> = (0..timbers)
        .map(|k| line(under(a * share(k), -0.97 * b, 1.0), under(a * share(k), 0.97 * b, 1.0)))
        .collect::<Result<_>>()?;
    let along: Vec<_> = (0..timbers)
        .map(|k| line(under(-0.97 * a, b * share(k), 3.1), under(0.97 * a, b * share(k), 3.1)))
        .collect::<Result<_>>()?;
    let first = wires(&mut stage.shapes, &across, 2.0 * TIMBER)?;
    stage.show("Timbers front to back", Look::Red, first)?;
    let second = wires(&mut stage.shapes, &along, 2.0 * TIMBER)?;
    stage.show("Timbers left to right", Look::Wood, second)?;

    stage.step("Posts", "Four steel posts, each as long as the roof asks for at its place.");
    let (px, py) = (a * 0.78, b * 0.72);
    let mut posts = Vec::new();
    for (x, y) in [(-px, -py), (px, -py), (-px, py), (px, py)] {
        let top = under(x, y, 3.1).z - TIMBER * steep - 0.3;
        posts.push(rod(&mut stage.shapes, Vec3::new(x, y, 3.0), Vec3::new(x, y, top), 2.4)?);
    }
    stage.show("Posts", Look::Steel, together(&posts)?)?;

    stage.step("Pavement, bench and sign", "A glass wall keeps the wind off the bench.");
    let paving = rectangle(Vec3::new(-a - 8.0, -b - 22.0, 0.0), Vec3::new(a + 30.0, b + 6.0, 0.0))?;
    let paving = raise(&mut stage.shapes, &level(0.0), &[paving], 3.0)?;
    stage.show("Pavement", Look::Grey, paving)?;
    let kerb = block(&mut stage.shapes, Vec3::new(-a - 8.0, -b - 30.0, 0.0), Vec3::new(a + 30.0, -b - 22.2, 4.5))?;
    stage.show("Kerb", Look::White, kerb)?;
    let wall = block(&mut stage.shapes, Vec3::new(-px + 6.0, py - 0.8, 10.0), Vec3::new(px - 6.0, py + 0.8, 62.0))?;
    stage.show("Glass wall", Look::Clear, wall)?;
    let seat = block(&mut stage.shapes, Vec3::new(-px * 0.7, py - 16.0, 20.0), Vec3::new(px * 0.7, py - 3.0, 23.0))?;
    stage.show("Seat", Look::Wood, seat)?;
    let mut feet = Vec::new();
    for x in [-px * 0.55, px * 0.55] {
        feet.push(block(&mut stage.shapes, Vec3::new(x - 2.0, py - 14.0, 3.2), Vec3::new(x + 2.0, py - 5.0, 19.8))?);
    }
    stage.show("Legs of the seat", Look::Black, together(&feet)?)?;
    let sign = Vec3::new(a + 20.0, -b - 16.0, 3.2);
    let pole = rod(&mut stage.shapes, sign, sign + Vec3::Z * 56.8, 1.6)?;
    stage.show("Pole of the sign", Look::Steel, pole)?;
    let disc = rod(&mut stage.shapes, sign + Vec3::new(0.0, -1.5, 66.6), sign + Vec3::new(0.0, 1.5, 66.6), 10.0)?;
    stage.show("Stop sign", Look::Yellow, disc)
}
