// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ring with a cut stone: the stone is what two rough stones share, and the mount is cut to fit it.

use super::facet::{ngon, painted, prism, rings, shifted};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Result, Shapes, Vec3, common, cut, join, measure, moved, surface::sew, turn};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "gem",
    name: "Ring with a faceted stone",
    about: "The stone is the common part of two simple faceted stones that are turned against each other, so each gives \
            every other facet. The mount is the band joined with a cup and claws, and the stone is cut out of it.",
    look_at: "The facets of the stone in the ring are blue where they come from the first stone and white where they come \
              from the second. Both stand apart at the right. Change the turn between them and watch the facets.",
    variants: &["flat facets"],
    settings: &[
        Setting::count("sides", "Sides of the rough stones", 8, 6, 9),
        Setting::angle("twist", "Turn between the two stones", 22.0, 10.0, 26.0),
        Setting::length("size", "Radius of the stone", 7.0, 6.0, 8.0),
        Setting::count("claws", "Claws", 4, 3, 6),
    ],
    build,
};

/// The radius of the band to the middle of its section, the radius of the section, and the height of the stone's widest
/// place.
const BAND: f64 = 11.0;
const THICK: f64 = 1.8;
const GIRDLE: f64 = 20.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sides, size) = (values.count("sides")?, values.number("size")?);
    stage.step("Two rough stones", "A point below, a wide girdle and a flat table: the second one is turned a little.");
    let first = rough(&mut stage.shapes, sides, size, 0.0, 7.0, 3.6)?;
    let second = rough(&mut stage.shapes, sides, size * 1.04, values.angle("twist")?, 7.6, 3.2)?;

    stage.step("Keep what they share", "The common part of both is the cut stone with twice as many facets.");
    let stone = common(&stage.shapes, &[&first, &second])?;
    let spare = cut(&stage.shapes, &first, &[&second])?;
    let [a, both, left] = [&first, &stone, &spare].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
    stage.proof("Volume of the stone", both?, "mm³", a? - left?);

    stage.step("Band and claws", "A band of flat facets is joined with a cup and claws.");
    let band = band(&mut stage.shapes)?;
    let mut mount = vec![band, cup(&mut stage.shapes, size)?];
    let count = values.count("claws")?;
    for i in 0..count {
        let angle = TAU * f64::from(i) / f64::from(count) + PI / 4.0;
        mount.push(claw(&mut stage.shapes, size, angle)?);
    }
    let all: Vec<&Body> = mount.iter().collect();
    let joined = join(&stage.shapes, &all)?;
    stage.before("Mount before the seat", joined.clone())?;

    stage.step("Cut the seat", "The stone itself is cut out of the mount, so the claws and the cup fit every facet.");
    let ring = cut(&stage.shapes, &joined, &[&stone])?;
    let bitten = common(&stage.shapes, &[&joined, &stone])?;
    let [full, rest, gone] = [&joined, &ring, &bitten].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
    stage.proof("Volume of the mount", rest?, "mm³", full? - gone?);
    stage.note("Triangles of the stone", stone.mesh.triangles.len() as f64, "");
    stage.show("Ring", Look::Brass, ring)?;

    // A triangle of the stone comes from the first one when its plane is one of the planes of the first.
    let own = |middle: Vec3| {
        first.mesh.triangles.iter().any(|t| {
            let [p, q, r] = t.map(|i| first.mesh.points[i as usize]);
            let normal = (q - p).cross(r - p).unit().unwrap_or(Vec3::Z);
            normal.dot(middle - p).abs() < 1e-6
        })
    };
    stage.show("Facets of the first stone", Look::Blue, painted(&stone, |middle, _| own(middle)))?;
    stage.show("Facets of the second stone", Look::White, painted(&stone, |middle, _| !own(middle)))?;
    for (name, look, body, x) in
        [("First stone", Look::Blue, &first, 24.0), ("Second stone", Look::White, &second, 41.0)]
    {
        let apart = shifted(&mut stage.shapes, body, Vec3::new(x, 0.0, -GIRDLE - 4.0))?;
        stage.show(name, look, apart)?;
    }
    Ok(())
}

/// A stone with one row of facets below the girdle and one above, under a flat table.
fn rough(shapes: &mut Shapes, sides: u32, size: f64, turned: f64, depth: f64, height: f64) -> Result<Body> {
    let ring = |z: f64, r: f64| ngon(Vec3::new(0.0, 0.0, GIRDLE + z), r, sides, turned);
    let tip = vec![Vec3::new(0.0, 0.0, GIRDLE - depth)];
    rings(shapes, &[tip, ring(0.0, size), ring(1.0, size), ring(height, size * 0.55)])
}

/// The band stands upright, its axis towards the viewer.
fn band(shapes: &mut Shapes) -> Result<Body> {
    const AROUND: u32 = 36;
    const SECTION: u32 = 10;
    let point = |i: u32, j: u32| {
        let a = TAU * f64::from(i % AROUND) / f64::from(AROUND);
        let b = TAU * f64::from(j % SECTION) / f64::from(SECTION);
        let out = BAND + THICK * b.cos();
        Vec3::new(out * a.cos(), 1.4 * THICK * b.sin(), out * a.sin())
    };
    let mut faces = Vec::new();
    for i in 0..AROUND {
        for j in 0..SECTION {
            faces.push(vec![vec![point(i, j), point(i, j + 1), point(i + 1, j + 1), point(i + 1, j)]]);
        }
    }
    sew(shapes, &faces)
}

/// The cup under the stone, sunk into the band.
fn cup(shapes: &mut Shapes, size: f64) -> Result<Body> {
    let ring = |z: f64, r: f64| ngon(Vec3::new(0.0, 0.0, z), r, 10, 0.1);
    let top = GIRDLE - 1.6;
    rings(shapes, &[ring(BAND + 0.3, 2.6), ring(BAND + 3.0, 3.0), ring(top, size * 0.86)])
}

/// One claw: a bent strip that rises from the cup and reaches over the girdle.
fn claw(shapes: &mut Shapes, size: f64, angle: f64) -> Result<Body> {
    let at = |r: f64, z: f64| Vec3::new(r, 1.1, GIRDLE + z);
    let outline = [
        at(size * 0.45, -5.0),
        at(size * 0.7, -5.4),
        at(size + 0.9, -1.0),
        at(size + 1.0, 1.6),
        at(size * 0.78, 3.0),
        at(size * 0.66, 2.3),
        at(size * 0.9, 0.9),
        at(size * 0.85, -0.6),
    ];
    let flat = prism(shapes, &outline, Vec3::Y * -2.2)?;
    let round = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, angle)?;
    moved(shapes, &flat, &round)
}
