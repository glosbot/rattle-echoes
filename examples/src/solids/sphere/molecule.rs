// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model of the molecule of sixty carbon atoms, shaped like a football, on a stand with a hollow seat.

use crate::draw::together;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Vec3, cut, measure,
    solid::{End, cone, sphere},
};
// The corners of this body are all made of the golden ratio.
use std::f64::consts::{GOLDEN_RATIO as GOLD, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "molecule",
    name: "Model of the molecule of sixty carbon atoms",
    about: "A desk model of a round carbon molecule: 60 balls for the atoms and 90 rods for the bonds. The rods are cut \
            back to the surfaces of their two balls, and a last large ball hollows the seat of the stand.",
    look_at: "Turn it and count the five-sided rings: there are twelve, with yellow rods. Larger balls hide the rods, \
              smaller ones show the cage.",
    variants: &["whole"],
    settings: &[
        Setting::length("bond", "Distance between two atoms", 20.0, 14.0, 26.0),
        Setting::factor("atom", "Size of an atom, in distances", 0.3, 0.2, 0.4),
        Setting::factor("rod", "Size of a rod, in distances", 0.1, 0.05, 0.15),
        Setting::switch("stand", "Stand", true),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let bond = values.number("bond")?;
    let (atom, rod) = (values.number("atom")? * bond, values.number("rod")? * bond / 2.0);
    let places: Vec<Vec3> = corners().iter().map(|p| *p * (bond / 2.0)).collect();
    let around = places[0].length();

    stage.step("Atoms", format!("60 balls of {atom:.1} mm radius on the corners of a football."));
    let mut balls = Vec::new();
    for place in &places {
        balls.push(sphere(&mut stage.shapes, *place, atom)?);
    }
    let all = together(&balls)?;
    let volume = measure(&stage.shapes, &all)?.volume;
    stage.proof("Volume of all atoms", volume, "mm³", 60.0 * 4.0 * PI * atom.powi(3) / 3.0);
    stage.show("Carbon atoms", Look::Blue, all)?;

    stage.step("Bonds", "A rod from ball to ball wherever two atoms are one distance apart; the balls are taken out.");
    let (mut five, mut six) = (Vec::new(), Vec::new());
    for (i, from) in places.iter().enumerate() {
        for (j, to) in places.iter().enumerate().skip(i + 1) {
            if (*to - *from).length() > bond * 1.01 {
                continue;
            }
            let ends = [End { centre: *from, radius: rod }, End { centre: *to, radius: rod }];
            let whole = cone(&mut stage.shapes, ends[0], ends[1])?;
            let short = cut(&stage.shapes, &whole, &[&balls[i], &balls[j]])?;
            if pentagon(*from, *to) { five.push(short) } else { six.push(short) }
        }
    }
    // The rod between two balls is shorter than the distance of their middles by the two round ends.
    let one = PI * rod * rod * bond - 4.0 * PI * (atom.powi(3) - (atom * atom - rod * rod).powf(1.5)) / 3.0;
    let rings = together(&five)?;
    let volume = measure(&stage.shapes, &rings)?.volume;
    stage.proof("Volume of the rods of the five-sided rings", volume, "mm³", 60.0 * one);
    stage.show("Bonds of the five-sided rings", Look::Yellow, rings)?;
    stage.show("Other bonds", Look::White, together(&six)?)?;

    if values.is_on("stand")? {
        stage.step("Stand", "A round foot. A large ball takes a dish out of its top, so that the molecule sits in it.");
        let low = -around - atom - 9.0;
        let ends = [(low, 0.72 * around), (-0.72 * around, 0.66 * around)];
        let ends = ends.map(|(z, radius)| End { centre: Vec3::Z * z, radius });
        let foot = cone(&mut stage.shapes, ends[0], ends[1])?;
        stage.before("Stand without its dish", foot.clone())?;
        let dish = sphere(&mut stage.shapes, Vec3::ZERO, around + atom + 0.3)?;
        stage.tool("Ball that hollows the dish", dish.clone())?;
        let foot: Body = cut(&stage.shapes, &foot, &[&dish])?;
        stage.show("Stand", Look::Wood, foot)?;
    }
    Ok(())
}

/// The corners of the body with 12 faces of five sides and 20 of six, with sides of length 2, turned so that a face
/// with five sides is at the bottom.
fn corners() -> Vec<Vec3> {
    let mut all = Vec::new();
    let kinds = [[0.0, 1.0, 3.0 * GOLD], [1.0, 2.0 + GOLD, 2.0 * GOLD], [GOLD, 2.0, 2.0 * GOLD + 1.0]];
    for kind in kinds {
        for signs in 0..8 {
            let [a, b, c] = std::array::from_fn(|i| if signs >> i & 1 == 1 { -kind[i] } else { kind[i] });
            if kind[0] == 0.0 && signs & 1 == 1 {
                continue;
            }
            for point in [Vec3::new(a, b, c), Vec3::new(c, a, b), Vec3::new(b, c, a)] {
                all.push(point);
            }
        }
    }
    // Turn the middle of one face of five sides, (0, 1, GOLD), down to -z.
    let down = Vec3::new(0.0, -1.0, -GOLD) * (1.0 / (1.0 + GOLD * GOLD).sqrt());
    let aside = Vec3::X;
    let third = down.cross(aside);
    all.iter().map(|p| Vec3::new(p.dot(aside), -p.dot(third), -p.dot(down))).collect()
}

/// Whether a bond is a side of a face with five sides: its middle then lies as near to the middle of such a face as a
/// side can.
fn pentagon(from: Vec3, to: Vec3) -> bool {
    let middle = (from + to) * 0.5;
    // The twelve middles of the five-sided faces are the corners of a body of twenty faces.
    let faces = faces().into_iter().map(|face| face.unit().unwrap_or(Vec3::Z));
    let best = faces.map(|face| face.dot(middle) / middle.length()).fold(-1.0, f64::max);
    best > 0.9
}

/// The directions of the twelve faces with five sides, turned as the corners.
fn faces() -> Vec<Vec3> {
    let mut all = Vec::new();
    for a in [-1.0, 1.0] {
        for b in [-GOLD, GOLD] {
            all.extend([Vec3::new(0.0, a, b), Vec3::new(b, 0.0, a), Vec3::new(a, b, 0.0)]);
        }
    }
    let down = Vec3::new(0.0, -1.0, -GOLD) * (1.0 / (1.0 + GOLD * GOLD).sqrt());
    let third = down.cross(Vec3::X);
    all.iter().map(|p| Vec3::new(p.x, -p.dot(third), -p.dot(down))).collect()
}
