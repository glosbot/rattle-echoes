// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cooling tower: a bent shell made of nothing but straight lines.

use crate::draw::{circle, level, raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Result, Vec3,
    curve::{Curve, Segment},
    file::faces::Piece,
    measure,
    solid::torus,
    surface::{Surface, ruled_between, stitch, stitch_pieces},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "cooling_tower",
    name: "Cooling tower on straight legs",
    about: "The model of a power station cooling tower, 1 to 800. Its wall is one ruled surface between a large circle at \
            the bottom and a small one at the top. The top circle begins at another angle, so every straight line leans, \
            and together the lines make a waist. Beside it stands the same surface as two rings and straight rods.",
    look_at: "Set the turn to 60 degrees and the wall is nearly a cone. Turn further and the waist gets thin, although \
              every rod stays straight.",
    variants: &["between two curves"],
    settings: &[
        Setting::angle("turn", "Turn of the top circle", 100.0, 60.0, 130.0),
        Setting::length("top", "Radius at the top", 33.0, 30.0, 42.0),
        Setting::length("height", "Height of the wall", 112.0, 80.0, 140.0),
        Setting::count("rods", "Straight lines shown", 24, 12, 36),
    ],
    build,
};

/// Radius of the lower circle, height of its plane over the ground, thickness of the wall.
const BASE: f64 = 50.0;
const FOOT: f64 = 18.0;
const WALL: f64 = 1.4;
/// Where the model of rods stands.
const ASIDE: f64 = 140.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, top, height) = (values.angle("turn")?, values.number("top")?, values.number("height")?);
    let rods = values.count("rods")?;

    stage
        .step("Two circles", format!("Radius {BASE} mm below and {top} mm above. The upper one begins further round."));
    let ring = |z: f64, radius: f64, from: f64| Segment {
        curve: Curve::Circle { frame: level(z), radius },
        start: from,
        end: from + TAU,
    };
    let (low, high) = (ring(FOOT, BASE, 0.0), ring(FOOT + height, top, turn));
    let both = wires(&mut stage.shapes, [&low, &high], 1.2)?;
    stage.tool("The two circles", both)?;

    stage.step(
        "Wall of straight lines",
        "A ruled surface joins points of both circles that lie at the same share of each.",
    );
    let sheet = ruled_between(&mut stage.shapes, &low, &high)?;
    stage.before("Wall without thickness", sheet.clone())?;
    let parts = topology(&stage.shapes, &sheet)?;
    let face = parts.faces.first().ok_or_else(|| Error::broken("no wall"))?;
    let surface = stage.shapes.surfaces[face.surface as usize].clone();

    // The narrowest radius of the lines, and the volume inside the wall between its two end discs.
    let apart = BASE * BASE + top * top - 2.0 * BASE * top * turn.cos();
    let waist = BASE * top * turn.sin() / apart.sqrt();
    let level_of_waist = FOOT + height * BASE * (BASE - top * turn.cos()) / apart;
    let axis = Vec3::Z * level_of_waist;
    let foot = surface.nearest(axis);
    stage.proof("Radius at the waist", (surface.point(foot.u, foot.v) - axis).length(), "mm", waist);
    stage.note("Height of the waist over the lower circle", level_of_waist - FOOT, "mm");
    let formula = |low: f64, high: f64| PI * height / 3.0 * (low * low + low * high * turn.cos() + high * high);

    stage.step(
        "Concrete shell",
        format!("A second ruled surface {WALL} mm further in, and two flat rings close the wall."),
    );
    let (deep, narrow) = (ring(FOOT, BASE - WALL, 0.0), ring(FOOT + height, top - WALL, turn));
    let inner = ruled_between(&mut stage.shapes, &deep, &narrow)?;
    let mut skins = vec![sheet.clone(), inner];
    for (z, radius) in [(FOOT, BASE), (FOOT + height, top)] {
        let borders = vec![vec![ring(z, radius, 0.0)], vec![ring(z, radius - WALL, 0.0).reversed()]];
        let flat = Piece { surface: Surface::Plane { frame: level(z) }, borders };
        skins.extend(stitch_pieces(&mut stage.shapes, &[flat], 1e-6, false)?.bodies);
    }
    let shell = stitch(&mut stage.shapes, &skins.iter().collect::<Vec<_>>(), 1e-4, true)?.bodies.swap_remove(0);
    let between = formula(BASE, top) - formula(BASE - WALL, top - WALL);
    stage.proof("Volume of the concrete", measure(&stage.shapes, &shell)?.volume, "mm³", between);
    stage.show("Wall of the tower", Look::White, shell)?;
    let crown = Axis { origin: Vec3::Z * (FOOT + height + 1.3), direction: Vec3::Z };
    let rim = torus(&mut stage.shapes, &crown, top - 0.4, 1.3)?;
    stage.show("Rim at the top", Look::Red, rim)?;

    stage.step("Legs and basin", "The wall stands on straight legs in pairs, so that air can flow in under it.");
    let point = |radius: f64, z: f64, angle: f64| Vec3::new(radius * angle.cos(), radius * angle.sin(), z);
    let mut legs = Vec::new();
    for pair in 0..18 {
        let angle = TAU * f64::from(pair) / 18.0;
        for side in [-1.0, 1.0] {
            let from = point(BASE + 5.0, 3.0, angle + side * 0.035);
            let to = point(BASE - 0.6, FOOT - 0.4, angle + side * (TAU / 36.0 - 0.02));
            legs.push(rod(&mut stage.shapes, from, to, 0.9)?);
        }
    }
    stage.show("Legs", Look::Grey, together(&legs)?)?;
    let floor = raise(&mut stage.shapes, &level(0.0), &[circle(Vec3::ZERO, BASE + 11.0)], 2.0)?;
    stage.show("Floor of the basin", Look::Grey, floor)?;
    let edge = [circle(Vec3::ZERO, BASE + 11.0), round_hole(Vec3::ZERO, BASE + 8.0)];
    let edge = raise(&mut stage.shapes, &level(2.0), &edge, 3.0)?;
    stage.show("Edge of the basin", Look::Steel, edge)?;
    let water = [circle(Vec3::ZERO, BASE + 7.8), round_hole(Vec3::ZERO, BASE + 6.5)];
    let water = raise(&mut stage.shapes, &level(2.0), &water, 1.5)?;
    stage.show("Water", Look::Blue, water)?;

    stage.step("The same lines as rods", format!("{rods} lines of the surface as wooden rods between two rings."));
    let shift = Vec3::X * ASIDE;
    for (z, radius, name) in [(FOOT, BASE, "Lower ring"), (FOOT + height, top, "Upper ring")] {
        let axis = Axis { origin: shift + Vec3::Z * z, direction: Vec3::Z };
        let hoop = torus(&mut stage.shapes, &axis, radius, 2.2)?;
        stage.show(name, Look::Steel, hoop)?;
    }
    // The lines lie on the surface: from v = 0 to v = 1 at one u.
    let (from, to) = match &surface {
        Surface::Spline(spline) => spline.domain_u(),
        _ => return Err(Error::broken("the wall is not a spline surface")),
    };
    let lines: Vec<Segment> = (0..rods)
        .map(|k| {
            let u = from + (to - from) * f64::from(k) / f64::from(rods);
            crate::draw::line(surface.point(u, 0.0) + shift, surface.point(u, 1.0) + shift)
        })
        .collect::<Result<_>>()?;
    let sticks = wires(&mut stage.shapes, &lines, 1.6)?;
    stage.show("Straight rods", Look::Wood, sticks)?;
    let middle = wires(&mut stage.shapes, &lines[..1], 2.6)?;
    stage.mark("One of the lines", middle)?;
    let stand = raise(&mut stage.shapes, &level(0.0), &[circle(shift, BASE + 8.0)], 2.0)?;
    stage.show("Stand of the model", Look::Black, stand)?;
    let props = (0..3).map(|k| {
        let angle = TAU * f64::from(k) / 3.0 + 0.3;
        rod(&mut stage.shapes, shift + point(BASE, 1.5, angle), shift + point(BASE, FOOT - 1.5, angle), 2.0)
    });
    let props = props.collect::<Result<Vec<_>>>()?;
    stage.show("Props of the lower ring", Look::Black, together(&props)?)?;
    // The upper ring stands on two thin posts behind the rods.
    let posts = [1.25, 1.75].map(|share| {
        let angle = PI * share - PI;
        rod(
            &mut stage.shapes,
            shift + point(BASE + 6.0, 1.5, angle),
            shift + point(top + 1.8, FOOT + height, angle),
            1.0,
        )
    });
    let posts = posts.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Posts of the upper ring", Look::Black, together(&posts)?)
}
