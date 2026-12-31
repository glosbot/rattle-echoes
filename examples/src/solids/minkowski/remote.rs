// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A handheld remote control: the shell is a stepped core summed with a ball, and the same core with a smaller ball
//! taken out of it leaves a wall of one thickness everywhere.

use crate::draw::{at, block, polygon, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, cut, intersect, join, measure, moved,
    solid::{minkowski, sphere},
};

pub(super) const EXAMPLE: Example = Example {
    key: "remote",
    name: "Handheld remote control",
    about: "The stepped core of a remote, a grip, a wider head and a battery hump, summed with a ball. The sum is the \
            core grown by the radius with every edge round. The same sum with a ball smaller by the wall is taken out, \
            so the wall is the same everywhere. A cross of two bars summed with a small ball is the direction pad.",
    look_at: "The top is lifted and the battery lid lowered. Change the radius of the edges, the wall and the keys.",
    variants: &["of a body with a ball (same as an offset with round edges)"],
    settings: &[
        Setting::length("radius", "Radius of the round edges", 5.0, 3.5, 6.5),
        Setting::length("wall", "Wall", 1.8, 1.2, 2.4),
        Setting::count("rows", "Rows of keys", 3, 2, 4),
        Setting::length("lift", "How far the top is lifted", 26.0, 0.0, 45.0),
    ],
    build,
};

/// Height of the core of grip and head, and depth of the battery hump under the grip.
const CORE: f64 = 6.0;
const HUMP: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, wall) = (values.number("radius")?, values.number("wall")?);
    let (rows, lift) = (values.count("rows")?, values.number("lift")?);
    let top = CORE + radius;

    stage.step("Core", "The plan of grip and head, 6 mm high, with a 4 mm hump for the batteries under the grip.");
    let plan = [
        at(0.0, -15.0),
        at(68.0, -15.0),
        at(84.0, -22.0),
        at(140.0, -22.0),
        at(140.0, 22.0),
        at(84.0, 22.0),
        at(68.0, 15.0),
        at(0.0, 15.0),
    ];
    let slab = crate::draw::raise(&mut stage.shapes, &crate::draw::level(0.0), &[polygon(&plan)?], CORE)?;
    let hump = block(&mut stage.shapes, Vec3::new(10.0, -12.0, -HUMP), Vec3::new(62.0, 12.0, 1.0))?;
    let core = join(&stage.shapes, &[&slab, &hump])?;
    stage.before("Core", core.clone())?;

    stage.step("Shell", "The core summed with a ball, less the core summed with a ball smaller by the wall.");
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, radius)?;
    stage.tool("Ball", ball.clone())?;
    let outer = minkowski(&mut stage.shapes, &core, &ball)?;
    let small = sphere(&mut stage.shapes, Vec3::ZERO, radius - wall)?;
    let inner = minkowski(&mut stage.shapes, &core, &small)?;
    let shell = cut(&stage.shapes, &outer, &[&inner])?;

    stage.step("Halves", "The shell is parted at the middle of the core.");
    let low = Vec3::new(-20.0, -40.0, -30.0);
    let above = block(&mut stage.shapes, Vec3::new(low.x, low.y, CORE / 2.0), Vec3::new(170.0, 40.0, 30.0))?;
    let below = block(&mut stage.shapes, low, Vec3::new(170.0, 40.0, CORE / 2.0))?;
    let upper = intersect(&stage.shapes, &shell, &above)?;
    let lower = intersect(&stage.shapes, &shell, &below)?;

    stage.step("Key holes", "Round holes for the keys and a cross for the direction pad in the top.");
    let places: Vec<Vec3> = (0..rows)
        .flat_map(|row| (-1..=1).map(move |column| (row, column)))
        .map(|(row, column)| Vec3::new(20.0 + 14.0 * f64::from(row), 10.0 * f64::from(column), 0.0))
        .collect();
    let mut tools = Vec::new();
    for place in &places {
        tools.push(rod(&mut stage.shapes, *place + Vec3::Z * CORE, *place + Vec3::Z * (top + 5.0), 3.6)?);
    }
    let pad = Vec3::new(112.0, 0.0, 0.0);
    let ring = rod(&mut stage.shapes, pad + Vec3::Z * CORE, pad + Vec3::Z * (top + 5.0), 14.0)?;
    tools.push(ring);
    let tools: Vec<&Body> = tools.iter().collect();
    let upper = cut(&stage.shapes, &upper, &tools)?;

    stage.step("Battery lid", "A window in the flat bottom of the hump, and the lid with a gap of 0.3 mm.");
    let floor = -HUMP - radius;
    let window =
        block(&mut stage.shapes, Vec3::new(16.0, -10.0, floor - 1.0), Vec3::new(56.0, 10.0, floor + wall + 0.5))?;
    let inside =
        block(&mut stage.shapes, Vec3::new(16.3, -9.7, floor - 1.0), Vec3::new(55.7, 9.7, floor + wall + 0.5))?;
    let lid = intersect(&stage.shapes, &lower, &inside)?;
    let lower = cut(&stage.shapes, &lower, &[&window])?;

    stage.step("Keys", "Round keys with a collar inside, and the direction pad: two bars summed with a ball of 1 mm.");
    let under = top - wall;
    let mut keys = Vec::new();
    for place in &places {
        let collar = rod(&mut stage.shapes, *place + Vec3::Z * (under - 1.2), *place + Vec3::Z * under, 4.6)?;
        let stem = rod(&mut stage.shapes, *place + Vec3::Z * (under - 0.2), *place + Vec3::Z * (top + 1.5), 3.3)?;
        keys.push(join(&stage.shapes, &[&collar, &stem])?);
    }
    let across = block(&mut stage.shapes, pad + Vec3::new(-10.0, -3.0, under), pad + Vec3::new(10.0, 3.0, top + 0.5))?;
    let along = block(&mut stage.shapes, pad + Vec3::new(-3.0, -10.0, under), pad + Vec3::new(3.0, 10.0, top + 0.5))?;
    let cross = join(&stage.shapes, &[&across, &along])?;
    let soft = sphere(&mut stage.shapes, Vec3::ZERO, 1.0)?;
    let cross = minkowski(&mut stage.shapes, &cross, &soft)?;
    let collar = rod(&mut stage.shapes, pad + Vec3::Z * (under - 2.0), pad + Vec3::Z * (under - 0.6), 15.5)?;
    keys.push(join(&stage.shapes, &[&cross, &collar])?);

    let size = measure(&stage.shapes, &outer)?;
    stage.proof("Length", size.high.x - size.low.x, "mm", 140.0 + 2.0 * radius);
    stage.proof("Height", size.high.z - size.low.z, "mm", CORE + HUMP + 2.0 * radius);

    let up = Matrix { origin: Vec3::Z * lift, ..Matrix::IDENTITY };
    let upper = moved(&mut stage.shapes, &upper, &up)?;
    let down = Matrix { origin: Vec3::Z * (-12.0), ..Matrix::IDENTITY };
    let lid = moved(&mut stage.shapes, &lid, &down)?;
    stage.show("Lower half", Look::Black, lower)?;
    stage.show("Battery lid", Look::Grey, lid)?;
    stage.show("Upper half", Look::Blue, upper)?;
    let half = Matrix { origin: Vec3::Z * (lift / 2.0), ..Matrix::IDENTITY };
    for (number, key) in keys.iter().enumerate() {
        let key = moved(&mut stage.shapes, key, &half)?;
        let name = if number + 1 == keys.len() { "Direction pad".into() } else { format!("Key {}", number + 1) };
        stage.show(name, Look::White, key)?;
    }
    Ok(())
}
