// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ring with a cut stone: the stone is the convex hull of the corners of its facets.

use crate::draw::dots;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Result, Vec3, join, measure,
    solid::{End, Hulled, cone, hull, sphere, torus},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "gem_ring",
    name: "Ring with a brilliant-cut stone",
    about: "The stone is nothing but its corners: a flat table, a ring of crown points, a round girdle, the pavilion and \
            a point at the bottom. The hull puts a facet wherever a plane can lie on them. The corners are placed so that \
            all of them stay corners, and the crown and the pavilion add up to the whole stone.",
    look_at: "Switch on the corner points to see what the hull was given. Change the number of sides and the depth of \
              the pavilion: the facets follow.",
    variants: &["of points and of flat-faced bodies, exact"],
    settings: &[
        Setting::count("sides", "Sides of the table", 8, 6, 12),
        Setting::length("stone", "Radius of the stone", 5.0, 4.0, 6.5),
        Setting::factor("table", "Size of the table", 0.55, 0.45, 0.7),
        Setting::count("prongs", "Prongs", 6, 4, 6),
    ],
    build,
};

/// The finger ring: radius to the middle of its wire, and the radius of the wire.
const RING: f64 = 9.5;
const WIRE: f64 = 1.2;

fn ring(count: u32, radius: f64, z: f64, turn: f64) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let a = TAU * (f64::from(i) + turn) / f64::from(count);
        Vec3::new(radius * a.cos(), radius * a.sin(), z)
    })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sides, radius) = (values.count("sides")?, values.number("stone")?);
    let (table, prongs) = (values.number("table")?, values.count("prongs")?);
    let (high, deep) = (0.38 * radius, 0.86 * radius);
    // The tip of the stone stays clear of the band
    let base = RING + WIRE + deep + 0.3;
    // The middle of the crown lies a little outside the straight line from the table to the girdle
    let middle = 0.5 * (radius * table + radius) + 0.06 * radius;
    let girdle: Vec<Vec3> = ring(2 * sides, radius, base, 0.0).collect();
    let mut crown: Vec<Vec3> = ring(sides, radius * table, base + high, 0.0).collect();
    crown.extend(ring(sides, middle, base + 0.6 * high, 0.5));
    let mut pavilion: Vec<Vec3> = ring(sides, 0.6 * radius, base - 0.52 * deep, 0.5).collect();
    pavilion.push(Vec3::Z * (base - deep));

    stage.step(
        "Corners",
        format!("{} points: table, crown, girdle of {} points, pavilion and tip.", sides * 5 + 1, 2 * sides),
    );
    let all: Vec<Vec3> = [&girdle[..], &crown, &pavilion].concat();
    let points = dots(&mut stage.shapes, &all, 0.5)?;
    stage.tool("Corner points", points)?;

    stage.step("Stone", "The hull of all the points. Every facet is one flat face.");
    let stone = hull(&mut stage.shapes, &[Hulled::Points(&all)])?;
    let volume = measure(&stage.shapes, &stone)?.volume;
    let part = |stage: &mut Stage, other: &[Vec3]| -> Result<f64> {
        let points = [&girdle[..], other].concat();
        let body = hull(&mut stage.shapes, &[Hulled::Points(&points)])?;
        Ok(measure(&stage.shapes, &body)?.volume)
    };
    let sum = part(stage, &crown)? + part(stage, &pavilion)?;
    stage.proof("Volume of the stone (crown and pavilion made alone add up to it)", volume, "mm³", sum);
    stage.show("Stone", Look::Clear, stone)?;

    stage.step("Ring", "A band of 2.4 mm wire with the stone's seat on top.");
    let finger = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let band = torus(&mut stage.shapes, &finger, RING, WIRE)?;
    stage.show("Band", Look::Brass, band)?;

    stage.step("Setting", "Prongs rise from the band beside the pavilion and bend over the girdle, with a round bead.");
    let foot = Vec3::Z * (RING + 0.2);
    let elbows = ring(prongs, radius + 0.9, base - 0.2, 0.25);
    let beads = ring(prongs, radius + 0.15, base + 0.75, 0.25);
    for (number, (elbow, bead)) in elbows.zip(beads).enumerate() {
        let lower = cone(&mut stage.shapes, End { centre: foot, radius: 0.85 }, End { centre: elbow, radius: 0.6 })?;
        let joint = sphere(&mut stage.shapes, elbow, 0.68)?;
        let upper = cone(&mut stage.shapes, End { centre: elbow, radius: 0.6 }, End { centre: bead, radius: 0.55 })?;
        let end = sphere(&mut stage.shapes, bead, 0.72)?;
        let prong = join(&stage.shapes, &[&lower, &joint, &upper, &end])?;
        stage.show(format!("Prong {}", number + 1), Look::Brass, prong)?;
    }
    Ok(())
}
