// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gear pump taken apart: housing, gaskets and cover from hulls and sums of the two bores.

use crate::draw::{circle, level, polygon, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Result, Vec3, area, sketch::Border};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "gear_pump",
    name: "Gear pump with its gasket",
    about: "Two gears turn in two bores that overlap. The outline of the housing is the hull of the round bosses around \
            the six screws, and the gasket seals a margin around both bores: the two bores and a disc added give its \
            inner edge.",
    look_at: "The cover and the gasket float over the pump. Widen the margin or move the bores together; the inner edge \
              of the gasket stays the same distance away from both bores, also in the waist between them.",
    variants: &["convex hull of areas", "Minkowski sum of two areas"],
    settings: &[
        Setting::length("bore", "Radius of the bores", 24.0, 20.0, 28.0),
        Setting::length("apart", "Distance of the two shafts", 38.0, 32.0, 46.0),
        Setting::length("margin", "Margin around the bores", 3.0, 1.5, 6.0),
        Setting::length("lift", "Cover lifted", 30.0, 0.0, 60.0),
    ],
    build,
};

const BOSS: f64 = 9.0;
const SCREW: f64 = 3.3;
const DEEP: f64 = 18.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bore, apart) = (values.number("bore")?, values.number("apart")?);
    let (margin, lift) = (values.number("margin")?, values.number("lift")?);
    let ends = [Vec3::new(-apart / 2.0, 0.0, 0.0), Vec3::new(apart / 2.0, 0.0, 0.0)];
    // Six screws on a hexagon that is stretched along the shafts.
    let out = bore + margin + BOSS - 2.0;
    let screws: Vec<Vec3> = (0..6)
        .map(|i| {
            let angle = TAU * f64::from(i) / 6.0;
            let (sin, cos) = angle.sin_cos();
            Vec3::new(cos * (out + 0.55 * apart), sin * (out + 4.0), 0.0)
        })
        .collect();

    stage.step("Bores", "Two discs that overlap: together they are the room in which the gears turn.");
    let bores: Vec<Border> =
        area::join(&[circle(ends[0], bore), circle(ends[1], bore)])?.into_iter().flat_map(|a| a.borders).collect();

    stage.step("Outline", "The hull of six bosses of 9 mm: the outer edge of housing, gasket and cover.");
    let bosses: Vec<_> = screws.iter().flat_map(|&at| circle(at, BOSS)).collect();
    let outline = area::hull(&bosses, &[])?;
    let holes: Vec<Border> = screws.iter().map(|&at| round_hole(at, SCREW)).collect();

    stage.step("Sealing edge", format!("The bores and a disc of {margin} mm added: a margin all around."));
    let grown = area::minkowski(&bores, &[circle(Vec3::ZERO, margin)])?;
    let Some(grown) = grown.first() else { return Err(Error::broken("the sum is empty")) };
    // Two discs of the radius bore + margin less what they share.
    let radius = bore + margin;
    let shared = 2.0 * radius * radius * (apart / 2.0 / radius).acos()
        - apart / 2.0 * (4.0 * radius * radius - apart * apart).sqrt();
    stage.proof("Area inside the sealing edge", grown.size, "mm²", 2.0 * PI * radius * radius - shared);
    let inner: Vec<Border> = vec![grown.borders[0].iter().rev().map(|(n, s)| (*n, s.reversed())).collect()];

    stage.step("Housing", "The outline with the bores cut out, 18 mm deep, on a floor of 6 mm.");
    let mut walls = vec![outline.clone()];
    walls.extend(bores.iter().map(reversed));
    walls.extend(holes.clone());
    let body = raise(&mut stage.shapes, &level(0.0), &walls, DEEP)?;
    stage.show("Housing", Look::Aluminium, body)?;
    let mut floor = vec![outline.clone()];
    floor.extend(holes.clone());
    let body = raise(&mut stage.shapes, &level(-6.0), &floor, 6.0)?;
    stage.show("Floor", Look::Grey, body)?;

    stage.step("Gears", "Two gears with a little room around their tips.");
    for (i, (&centre, name)) in ends.iter().zip(["Driving gear", "Driven gear"]).enumerate() {
        let gear = gear(centre, apart / 2.0 + 2.5, apart / 2.0 - 3.0, i as f64)?;
        let body = raise(&mut stage.shapes, &level(0.5), &[gear, round_hole(centre, 5.0)], DEEP - 1.0)?;
        stage.show(name, Look::Brass, body)?;
    }

    stage.step("Gasket", "Between the sealing edge and the outline, with the screw holes: 1 mm thick.");
    let mut seal = vec![outline.clone()];
    seal.extend(inner);
    seal.extend(holes.clone());
    let body = raise(&mut stage.shapes, &level(DEEP + lift), &seal, 1.0)?;
    stage.show("Gasket", Look::Red, body)?;

    stage.step("Cover", "The same outline as a lid, 8 mm thick.");
    let mut lid = vec![outline];
    lid.extend(holes);
    let body = raise(&mut stage.shapes, &level(DEEP + 2.0 * lift + 1.0), &lid, 8.0)?;
    stage.show("Cover", Look::Blue, body)
}

fn reversed(border: &Border) -> Border {
    border.iter().rev().map(|(n, s)| (*n, s.reversed())).collect()
}

/// A wheel with twelve straight-sided teeth. The first one points a tooth along x, the second one a gap.
fn gear(centre: Vec3, outer: f64, inner: f64, half: f64) -> Result<Border> {
    let teeth = 12;
    let corners: Vec<Vec3> = (0..teeth)
        .flat_map(|i| {
            let turn = |share: f64| TAU * (f64::from(i) + share - 0.335 + half / 2.0) / f64::from(teeth);
            [(0.0, inner), (0.22, outer), (0.45, outer), (0.67, inner)].map(|(share, r)| {
                let (sin, cos) = turn(share).sin_cos();
                centre + Vec3::new(cos * r, sin * r, 0.0)
            })
        })
        .collect();
    polygon(&corners)
}
