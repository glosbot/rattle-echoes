// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A high-rise whose floors turn on their way up: blocks between two rectangles that are turned to each other.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Vec3, join, measure,
    solid::{Wedge, cuboid, pyramid, twisted_wedge, wedge},
};

pub(super) const EXAMPLE: Example = Example {
    key: "twisted_tower",
    name: "Twisted tower",
    about: "Every storey is a block whose upper end is a little smaller than the lower one and turned against it. The glass \
            on its four sides is twisted, yet made of straight lines only. Flat plates lie between the storeys.",
    look_at: "The block in front is one storey, enlarged and turned much farther. Turn the tower to 0 degrees: its \
              sides become flat.",
    variants: &["box whose upper end is smaller or shifted", "upper end turned against the lower one"],
    settings: &[
        Setting::angle("turn", "Turn from the foot to the top", 100.0, 0.0, 180.0),
        Setting::factor("top", "Width of the top as a part of the foot", 0.65, 0.4, 1.0),
        Setting::count("storeys", "Storeys", 14, 6, 18),
        Setting::length("storey", "Height of a storey", 18.0, 12.0, 24.0),
    ],
    build,
};

/// Length and depth of the tower at its foot.
const FOOT: [f64; 2] = [78.0, 60.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, top) = (values.angle("turn")?, values.number("top")?);
    let (storeys, height) = (values.count("storeys")?, values.number("storey")?);
    let share = |level: u32| 1.0 + (top - 1.0) * f64::from(level) / f64::from(storeys);
    let size = |level: u32| FOOT.map(|side| side * share(level));
    let place = |level: u32, z: f64| {
        let (sin, cos) = (turn * f64::from(level) / f64::from(storeys)).sin_cos();
        let (x, y) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
        Frame { origin: Vec3::Z * (f64::from(level) * height + z), x, y, z: Vec3::Z }
    };

    stage.step("Ground", "A square with two broad steps.");
    let low = block(&mut stage.shapes, Vec3::new(-95.0, -85.0, -11.5), Vec3::new(95.0, 85.0, -6.5))?;
    let high = block(&mut stage.shapes, Vec3::new(-70.0, -60.0, -6.5), Vec3::new(70.0, 60.0, -1.5))?;
    let ground = join(&stage.shapes, &[&low, &high])?;
    stage.show("Ground", Look::Grey, ground)?;

    let step = turn / f64::from(storeys);
    stage.step("Storeys", format!("{storeys} twisted blocks, each turned by {:.1} degrees.", step.to_degrees()));
    let (mut glass, mut formula) = (Vec::new(), 0.0);
    for level in 0..storeys {
        let ([a, b], [c, d]) = (size(level), size(level + 1));
        let block = Wedge { bottom: [a, b], top: [c, d], shift: [0.0; 2], height };
        glass.push(twisted_wedge(&mut stage.shapes, &place(level, 0.0), &block, step)?);
        formula += height * (2.0 * a * b + 2.0 * c * d + (a * d + b * c) * step.cos()) / 6.0;
    }
    let tower = join(&stage.shapes, &glass.iter().collect::<Vec<&Body>>())?;
    stage.proof("Room in the tower", measure(&stage.shapes, &tower)?.volume, "mm³", formula);
    stage.before("Tower without plates", tower.clone())?;

    stage.step("Plates", "A flat plate between two storeys, turned like the edge that it covers.");
    let mut plates = Vec::new();
    for level in 0..=storeys {
        let [a, b] = size(level).map(|side| side + 4.0);
        plates.push(cuboid(&mut stage.shapes, &place(level, 0.0), Vec3::new(a, b, 3.0))?);
    }
    let glass = echoes_kernel::cut(&stage.shapes, &tower, &plates.iter().collect::<Vec<_>>())?;
    stage.show("Glass", Look::Blue, glass)?;
    stage.show("Plates", Look::White, crate::draw::together(&plates)?)?;

    stage.step("Roof", "A low block on top and a mast that ends in a tip.");
    let [a, b] = size(storeys).map(|side| side * 0.6);
    let lantern = Wedge { bottom: [a, b], top: [a * 0.6, b * 0.6], shift: [0.0; 2], height: 12.0 };
    let lantern = wedge(&mut stage.shapes, &place(storeys, 1.5), &lantern)?;
    let mast = pyramid(&mut stage.shapes, &place(storeys, 10.0), 6, [3.5, 0.0], 55.0)?;
    let roof = join(&stage.shapes, &[&lantern, &mast])?;
    stage.show("Roof", Look::Steel, roof)?;

    stage.step(
        "One block",
        "The same operation once: one large storey with half of the turn of the tower, at most 45 degrees.",
    );
    let own = Wedge { bottom: [56.0, 44.0], top: [40.0, 31.0], shift: [0.0; 2], height: 54.0 };
    let beside = Frame { origin: Vec3::new(0.0, -140.0, -11.5), ..Frame::WORLD };
    let one = twisted_wedge(&mut stage.shapes, &beside, &own, (turn / 2.0).min(45f64.to_radians()))?;
    stage.show("One twisted block", Look::Brass, one)
}
