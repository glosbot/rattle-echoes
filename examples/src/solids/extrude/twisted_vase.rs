// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A vase with a pleated wall that turns and opens on its way up.

use crate::draw::{at, level, polygon, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3, measure,
    sketch::Border,
    solid::{Twisted, twisted},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "twisted_vase",
    name: "Twisted vase",
    about: "A star-shaped outline of flat pleats, pushed up while it turns and grows wider, so that the ridges wind around \
            the vase. The hollow is a round hole in the same outline, and the floor is the start of the same motion \
            without the hole.",
    look_at: "Change how far the vase turns and how wide it opens. A share below 1 makes it narrower at the top.",
    variants: &["with twist, scale and steps", "outline of lines"],
    settings: &[
        Setting::angle("twist", "Turn from foot to mouth", 90.0, 0.0, 140.0),
        Setting::length("height", "Height", 70.0, 50.0, 90.0),
        Setting::factor("flare", "Size of the mouth", 1.3, 0.8, 1.5),
        Setting::count("pleats", "Pleats", 8, 5, 12),
    ],
    build,
};

/// The distance of the hollows between the pleats from the axis at the foot, and the radius of the hole.
const VALLEY: f64 = 17.0;
const INSIDE: f64 = 14.5;
/// The height of the floor.
const FLOOR: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (twist, height) = (values.angle("twist")?, values.number("height")?);
    let (flare, pleats) = (values.number("flare")?, values.count("pleats")?);
    // The size and the turn where the floor ends
    let share = FLOOR / height;
    let (start, turned) = (1.0 + (flare - 1.0) * share, twist * share);

    stage.step("Floor", "The pleated outline without a hole, the first 3 mm of the way up.");
    let outline = [flower(pleats, VALLEY)?];
    let floor =
        Twisted { place: level(0.0), borders: &outline, height: FLOOR, twist: turned, scale: [start; 2], steps: None };
    let floor = twisted(&mut stage.shapes, &floor)?;
    stage.show("Floor", Look::Copper, floor)?;

    stage.step(
        "Wall",
        format!(
            "The same outline with a hole, turned on to {:.0} degrees and {flare} times as wide at the mouth.",
            twist.to_degrees()
        ),
    );
    let x = Vec3::new(turned.cos(), turned.sin(), 0.0);
    let place = Frame { origin: Vec3::Z * FLOOR, x, y: Vec3::Z.cross(x), z: Vec3::Z };
    let ring = [flower(pleats, VALLEY * start)?, round_hole(at(0.0, 0.0), INSIDE * start)];
    let wall = Twisted {
        place,
        borders: &ring,
        height: height - FLOOR,
        twist: twist - turned,
        scale: [flare / start; 2],
        steps: None,
    };
    let wall = twisted(&mut stage.shapes, &wall)?;
    // The hole stays round: a cone whose volume is taken from the full body
    let full = [ring[0].clone()];
    let flat = Twisted { place, borders: &full, height: 1.0, twist: 0.0, scale: [1.0; 2], steps: None };
    let mut spare = stage.shapes.clone();
    let slice = twisted(&mut spare, &flat)?;
    let area = measure(&spare, &slice)?.volume - PI * (INSIDE * start).powi(2);
    let grow = flare / start;
    let expected = area * (height - FLOOR) * (1.0 + grow + grow * grow) / 3.0;
    let size = measure(&stage.shapes, &wall)?;
    stage.proof("Volume of the wall", size.volume, "mm³", expected);
    stage.note("Widest at the mouth", size.high.x - size.low.x, "mm");
    stage.show("Wall", Look::Copper, wall)
}

/// Flat pleats: corners in turn at this distance from the axis and further out.
fn flower(pleats: u32, valley: f64) -> Result<Border> {
    let corners: Vec<Vec3> = (0..2 * pleats)
        .map(|i| {
            let angle = PI * f64::from(i) / f64::from(pleats);
            let out = if i % 2 == 0 { valley } else { valley * 1.22 };
            at(out * angle.cos(), out * angle.sin())
        })
        .collect();
    polygon(&corners)
}
