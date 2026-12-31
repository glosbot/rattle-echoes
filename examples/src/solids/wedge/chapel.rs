// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small stone chapel. Its roofs, its spire and its buttresses are blocks whose upper ends are smaller.

use crate::draw::{block, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, cut, join, measure,
    solid::{Wedge, pyramid, sphere, wedge},
};

pub(super) const EXAMPLE: Example = Example {
    key: "chapel",
    name: "Chapel with a crooked spire",
    about: "A roof is a block that ends in a ridge, a spire one that ends in a tip, and a buttress leans against its wall \
            because its upper end is thinner and shifted. The choir behind has eight corners, and so has its roof.",
    look_at: "Shorten the ridge until the roof slopes on all four sides, or make it as long as the house. Push the tip of \
              the spire to the side: all its faces stay flat.",
    variants: &["box whose upper end is smaller or shifted", "regular prism or pyramid"],
    settings: &[
        Setting::length("ridge", "Length of the ridge", 150.0, 40.0, 196.0),
        Setting::length("roof", "Height of the roof", 62.0, 30.0, 90.0),
        Setting::length("spire", "Height of the spire", 130.0, 70.0, 180.0),
        Setting::length("crooked", "Tip of the spire to the side", 14.0, 0.0, 30.0),
    ],
    build,
};

/// Length and width of the house, the height of its walls, the width of the tower and its height.
const HOUSE: [f64; 2] = [180.0, 100.0];
const WALLS: f64 = 74.0;
const TOWER: f64 = 58.0;
const BELFRY: f64 = 165.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (ridge, roof) = (values.number("ridge")?, values.number("roof")?);
    let (spire, crooked) = (values.number("spire")?, values.number("crooked")?);
    let [length, width] = HOUSE;
    let tower = Vec3::new(-length / 2.0 - TOWER / 2.0 + 6.0, 0.0, 0.0);
    let choir = Vec3::new(length / 2.0, 0.0, 0.0);
    let place = |origin: Vec3| Frame { origin, ..Frame::WORLD };

    stage.step("Walls", "A long house, a square tower in front of it and a choir with eight corners behind it.");
    let s = &mut stage.shapes;
    let (a, b) = (length / 2.0, width / 2.0);
    let house = block(s, Vec3::new(-a, -b, 0.0), Vec3::new(a, b, WALLS))?;
    let half = Vec3::new(TOWER, TOWER, 0.0) * 0.5;
    let shaft = block(s, tower - half, tower + half + Vec3::Z * BELFRY)?;
    let apse = pyramid(s, &turned(choir), 8, [44.0, 44.0], WALLS - 14.0)?;
    let mut stone = vec![house, shaft, apse];

    stage.step(
        "Buttresses",
        "Each stands 22 mm deep on the ground and 6 mm below the eaves; the side at the wall is upright.",
    );
    let mut added = Vec::new();
    for i in 0..4 {
        for side in [-1.0, 1.0] {
            let x = -a + 22.0 + (length - 44.0) / 3.0 * f64::from(i);
            // The middle of the upper end moves towards the wall by half of what the block becomes thinner.
            let lean =
                Wedge { bottom: [11.0, 24.0], top: [11.0, 8.0], shift: [0.0, -side * 8.0], height: WALLS - 12.0 };
            added.push(wedge(&mut stage.shapes, &place(Vec3::new(x, side * (b + 10.0), 0.0)), &lean)?);
        }
    }
    let one = measure(&stage.shapes, &added[0])?.volume;
    stage.proof("Stone in one buttress", one, "mm³", 11.0 * (24.0 + 8.0) / 2.0 * (WALLS - 12.0));
    stone.extend(added);
    let walls = join(&stage.shapes, &stone.iter().collect::<Vec<_>>())?;
    stage.before("Walls without openings", walls.clone())?;

    stage.step("Windows and door", "Each is a slot with a small ridge on top: a pointed arch with straight sides.");
    let mut slots = Vec::new();
    let s = &mut stage.shapes;
    for i in 0..3 {
        let x = -a + 22.0 + (length - 44.0) / 3.0 * (f64::from(i) + 0.5);
        for side in [-1.0, 1.0] {
            slots.extend(slot(s, Vec3::new(x, side * b, 22.0), [14.0, 14.0], 26.0)?);
        }
    }
    let front = tower - Vec3::X * (TOWER / 2.0);
    slots.extend(slot(s, front, [16.0, 26.0], 34.0)?);
    for z in [70.0, 122.0] {
        slots.extend(slot(s, front + Vec3::Z * z, [16.0, 14.0], 18.0)?);
        slots.extend(slot(s, tower + Vec3::new(0.0, -TOWER / 2.0, z), [14.0, 16.0], 18.0)?);
    }
    let walls = cut(&stage.shapes, &walls, &slots.iter().collect::<Vec<_>>())?;
    stage.show("Walls", Look::White, walls)?;

    stage.step("Roof", format!("From {} x {} mm to a ridge of {ridge} mm.", length + 16.0, width + 16.0));
    let bottom = [length + 16.0, width + 16.0];
    let over = Wedge { bottom, top: [ridge, 0.0], shift: [0.0; 2], height: roof };
    let over = wedge(&mut stage.shapes, &place(Vec3::Z * WALLS), &over)?;
    let formula = roof * bottom[1] * (2.0 * bottom[0] + ridge) / 6.0;
    stage.proof("Roof", measure(&stage.shapes, &over)?.volume, "mm³", formula);
    let round = pyramid(&mut stage.shapes, &turned(choir + Vec3::Z * (WALLS - 14.0)), 8, [50.0, 0.0], 46.0)?;
    // The tower stands in the roof, and the choir leans against the house.
    let body = block(&mut stage.shapes, tower - half - Vec3::Z, tower + half + Vec3::Z * BELFRY)?;
    let house = block(&mut stage.shapes, Vec3::new(-a, -b, 0.0), Vec3::new(a, b, WALLS))?;
    let round = cut(&stage.shapes, &round, &[&house])?;
    let whole = join(&stage.shapes, &[&over, &round])?;
    let whole = cut(&stage.shapes, &whole, &[&body])?;
    stage.show("Roof", Look::Red, whole)?;

    stage.step(
        "Spire",
        format!("A block that ends in a tip, {crooked} mm beside its middle. The shift changes no volume."),
    );
    let foot = TOWER + 10.0;
    let tip = Wedge { bottom: [foot, foot], top: [0.0; 2], shift: [crooked * 0.4, -crooked], height: spire };
    let top = wedge(&mut stage.shapes, &place(tower + Vec3::Z * BELFRY), &tip)?;
    stage.proof("Spire", measure(&stage.shapes, &top)?.volume, "mm³", foot * foot * spire / 3.0);
    stage.show("Spire", Look::Copper, top)?;
    let end = tower + Vec3::new(tip.shift[0], tip.shift[1], BELFRY + spire + 3.0);
    let ball = sphere(&mut stage.shapes, end, 5.0)?;
    stage.show("Ball on the spire", Look::Brass, ball)?;

    stage.step("Ground", "A low mound whose upper end is smaller.");
    let mound = Wedge { bottom: [360.0, 210.0], top: [340.0, 190.0], shift: [0.0; 2], height: 10.0 };
    let mound = wedge(&mut stage.shapes, &place(Vec3::new(-8.0, 0.0, -10.0)), &mound)?;
    stage.show("Ground", Look::Green, together(&[mound])?)
}

/// An upright frame, turned so that an octagon stands on a side and not on a corner.
fn turned(origin: Vec3) -> Frame {
    let (sin, cos) = std::f64::consts::FRAC_PI_8.sin_cos();
    Frame { origin, x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z }
}

/// A slot around a place on a wall, with a ridge on top of it across the wall. The first size lies along x.
fn slot(shapes: &mut Shapes, foot: Vec3, size: [f64; 2], height: f64) -> Result<[Body; 2]> {
    let half = Vec3::new(size[0], size[1], 0.0) * 0.5;
    let along_x = foot.x.abs() > foot.y.abs() && foot.y == 0.0;
    let top = if along_x { [size[0], 0.0] } else { [0.0, size[1]] };
    let peak = Wedge { bottom: size, top, shift: [0.0; 2], height: 0.7 * height };
    let peak = wedge(shapes, &Frame { origin: foot + Vec3::Z * height, ..Frame::WORLD }, &peak)?;
    Ok([block(shapes, foot - half, foot + half + Vec3::Z * height)?, peak])
}
