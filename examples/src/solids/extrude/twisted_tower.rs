// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tower that turns floor by floor, with a sharp crown that goes on turning.

use crate::draw::{at, level, polygon};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Vec3, measure,
    sketch::Border,
    solid::{Twisted, twisted},
};

pub(super) const EXAMPLE: Example = Example {
    key: "twisted_tower",
    name: "Twisted tower",
    about: "A tower of glass storeys, each turned a little further and a little narrower than the one below, with a floor \
            slab between two of them. Each storey is one layer: straight from the outline below to the one above, its \
            walls two flat triangles. The crown is a smooth twist to a point.",
    look_at: "Switch the envelope on: it is the whole tower in one step, cut into layers, without the slabs.",
    variants: &["with twist, scale and steps", "outline of lines"],
    settings: &[
        Setting::count("floors", "Floors", 16, 8, 24),
        Setting::angle("twist", "Turn from street to roof", 100.0, 0.0, 180.0),
        Setting::factor("top", "Size at the roof", 0.65, 0.4, 1.0),
        Setting::length("crown", "Height of the crown", 45.0, 20.0, 70.0),
    ],
    build,
};

/// The height of one floor and of a slab.
const FLOOR: f64 = 9.0;
const SLAB: f64 = 1.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (floors, twist) = (values.count("floors")?, values.angle("twist")?);
    let (top, crown) = (values.number("top")?, values.number("crown")?);
    let share = |i: u32| f64::from(i) / f64::from(floors);
    let size = |i: u32| 1.0 + (top - 1.0) * share(i);
    let height = FLOOR * f64::from(floors);
    let turned = |i: u32, z: f64| {
        let angle = twist * share(i);
        let x = Vec3::new(angle.cos(), angle.sin(), 0.0);
        Frame { origin: Vec3::Z * z, x, y: Vec3::Z.cross(x), z: Vec3::Z }
    };

    stage.step("Envelope", format!("The whole tower in {floors} layers: an octagon that turns and narrows."));
    let plan = [octagon(20.0)?];
    let step = Twisted { place: level(0.0), borders: &plan, height, twist, scale: [top; 2], steps: Some(floors) };
    let envelope = twisted(&mut stage.shapes, &step)?;
    stage.tool("Envelope", envelope.clone())?;
    stage.note("Volume inside the envelope", measure(&stage.shapes, &envelope)?.volume, "mm³");

    stage.step("Storeys", "Each storey is one layer of its own, between two slabs. Its walls are flat triangles.");
    let mut glass = Vec::new();
    for i in 0..floors {
        let plan = [octagon(20.0 * size(i))?];
        let storey = Twisted {
            place: turned(i, FLOOR * f64::from(i) + SLAB),
            borders: &plan,
            height: FLOOR - SLAB,
            twist: twist / f64::from(floors),
            scale: [size(i + 1) / size(i); 2],
            steps: Some(1),
        };
        glass.push(twisted(&mut stage.shapes, &storey)?);
    }
    stage.show("Glass", Look::Blue, crate::draw::together(&glass)?)?;

    stage.step("Slabs", "A thin floor under every storey and a roof, 1 mm wider than the glass.");
    let mut slabs = Vec::new();
    for i in 0..=floors {
        let plan = [octagon(20.0 * size(i) + 1.0)?];
        let slab = Twisted {
            place: turned(i, FLOOR * f64::from(i)),
            borders: &plan,
            height: SLAB,
            twist: 0.0,
            scale: [1.0; 2],
            steps: None,
        };
        slabs.push(twisted(&mut stage.shapes, &slab)?);
    }
    stage.show("Slabs", Look::White, crate::draw::together(&slabs)?)?;

    stage.step("Crown", "The outline of the roof, turned on by a quarter turn and drawn to a point.");
    let plan = [octagon(15.0 * top)?];
    let roof = Twisted {
        place: turned(floors, height + SLAB),
        borders: &plan,
        height: crown,
        twist: std::f64::consts::FRAC_PI_2,
        scale: [0.0; 2],
        steps: None,
    };
    let roof: Body = twisted(&mut stage.shapes, &roof)?;
    let area = 8.0 * (15.0 * top).powi(2) * (std::f64::consts::PI / 8.0).sin() * (std::f64::consts::PI / 8.0).cos();
    stage.proof("Volume of the crown", measure(&stage.shapes, &roof)?.volume, "mm³", area * crown / 3.0);
    stage.show("Crown", Look::Aluminium, roof)
}

/// A regular octagon with this radius, a side facing along x.
fn octagon(radius: f64) -> Result<Border> {
    let corners: Vec<Vec3> = (0..8)
        .map(|i| {
            let angle = (f64::from(i) + 0.5) * std::f64::consts::FRAC_PI_4;
            at(radius * angle.cos(), radius * angle.sin())
        })
        .collect();
    polygon(&corners)
}
