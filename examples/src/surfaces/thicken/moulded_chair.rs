// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A moulded shell chair: one free-form surface, cut to a waisted outline, and then given its wall.

use crate::draw::{line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Edge, Error, Frame, Result, Vec3,
    curve::{Curve, Ends, Segment, Spline, Way},
    file::faces::Piece,
    join, measure,
    solid::sphere,
    surface::{Cutter, Keep, SplineSurface, stitch_pieces, thicken, trim},
    topology,
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "moulded_chair",
    name: "Moulded shell chair",
    about: "A chair whose seat and back are one moulded shell. It is drawn as a single free-form surface through a grid \
            of points and cut to a curved outline with a waist. This thin surface gets the wall in one step.",
    look_at: "The edge of the shell shows the wall. The orange line is the border of the thin \
              surface: choose to which side the wall grows and see on which face the line runs.",
    variants: &["one side, both sides"],
    settings: &[
        Setting::length("wall", "Thickness of the shell", 3.5, 2.0, 5.0),
        Setting::choice("side", "Where the wall grows", &["underneath", "towards the sitter", "half to each side"]),
        Setting::length("wrap", "How far the back wraps around", 12.0, 4.0, 18.0),
        Setting::length("waist", "How deep the waist is", 6.0, 0.0, 10.0),
    ],
    build,
};

/// Half the width of the surface before it is cut.
const HALF: f64 = 46.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, wrap) = (values.number("wall")?, values.number("wrap")?);
    let waist = values.number("waist")?;
    // The side view from the front lip to the top of the back: depth, height, and how much the sides are raised
    // (seat) and pulled forward (back) there.
    let profile: [(f64, f64, f64, f64); 8] = [
        (0.0, 60.0, 0.3, 0.0),
        (7.0, 68.0, 0.6, 0.0),
        (25.0, 67.0, 1.0, 0.0),
        (50.0, 64.0, 1.0, 0.2),
        (69.0, 70.0, 0.8, 0.5),
        (78.0, 90.0, 0.4, 0.8),
        (85.0, 122.0, 0.1, 1.0),
        (93.0, 152.0, 0.0, 1.0),
    ];
    let mut points = Vec::new();
    for (y, z, seat, back) in profile {
        for share in [-1.0f64, -0.6, 0.0, 0.6, 1.0] {
            let side = share * share;
            points.push(Vec3::new(share * HALF, y - wrap * back * side, z + 9.0 * seat * side));
        }
    }
    let along = Way::even(8, 0.0, 1.0, Ends::Open);
    let across = Way::even(5, 0.0, 1.0, Ends::Open);
    let net = SplineSurface::through_grid(&points, &along, &across).map_err(Error::broken)?;

    stage.step("Surface", "One smooth surface through 8 x 5 points: the seat hollow, the back wrapped around.");
    let whole = stitch_pieces(&mut stage.shapes, &[Piece::whole(net.clone())?], 1e-6, false)?.bodies.swap_remove(0);
    stage.before("Uncut surface", whole.clone())?;

    stage.step("Outline", "One curved outline, drawn on a slanted plane in front of the chair, cuts the surface.");
    // Seen from the sitter's side under 45 degrees, so that seat and back are both crossed once.
    let slant = Vec3::new(0.0, -1.0, 1.0);
    let place = Frame::new(Vec3::ZERO, slant, Vec3::X).ok_or_else(|| Error::broken("the sketch plane"))?;
    let chains = [vec![(0, outline(waist)?)]];
    let cutter = Cutter::Sketch { place: &place, chains: &chains };
    let sheet = trim(&mut stage.shapes, &whole, &[cutter], &Keep::Back)?;
    stage.before("Thin shell", sheet.clone())?;

    let side = values.choice("side")?;
    stage.step("Thicken", format!("A wall of {wall} mm, {side}. The rims stand square to the surface."));
    // The front of the surface looks down and back; `high` is how far the wall reaches that way.
    let (shell, high) = match side {
        "underneath" => (thicken(&mut stage.shapes, &sheet, wall, false)?, wall),
        "towards the sitter" => (thicken(&mut stage.shapes, &sheet, -wall, false)?, 0.0),
        _ => (thicken(&mut stage.shapes, &sheet, wall / 2.0, true)?, wall / 2.0),
    };
    let parts = topology(&stage.shapes, &sheet)?;
    let area = measure(&stage.shapes, &sheet)?.area;
    stage.note("Area of the thin shell", area, "mm²");
    stage.note("Volume of the shell divided by that area", measure(&stage.shapes, &shell)?.volume / area, "mm");
    stage.show("Shell", Look::Green, shell)?;
    // Short straight pieces along the border: a round pipe along the fitted curves takes many minutes.
    let mut pieces = Vec::new();
    for Edge { curve, .. } in &parts.edges {
        let at = |i: u32| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / 48.0);
        for i in 0..48 {
            pieces.push(line(at(i), at(i + 1))?);
        }
    }
    let rim = wires(&mut stage.shapes, &pieces, 1.1)?;
    stage.mark("Border of the thin surface", rim)?;

    stage.step("Legs", "Four steel legs, each with a rubber pad that touches the underside of the shell.");
    let mut legs = Vec::new();
    for (u, v) in [(0.17, 0.2), (0.17, 0.8), (0.47, 0.2), (0.47, 0.8)] {
        let down = net.normal(u, v).ok_or_else(|| Error::broken("a normal"))?;
        let top = net.point(u, v) + down * (high + 4.0);
        let front = if u < 0.3 { -14.0 } else { 16.0 };
        let foot = Vec3::new(top.x * 1.45, top.y + front, 3.4);
        legs.push(leg(stage, top, foot)?);
    }
    stage.show("Legs", Look::Steel, together(&legs)?)
}

/// The outline in the plane of the sketch: a smooth closed curve, wide at the seat and the back, narrow between.
fn outline(waist: f64) -> Result<Segment> {
    // The right half from the front to the top, then the same mirrored back down.
    let half =
        [(28.0, 48.0), (39.0, 56.0), (41.0, 72.0), (40.0 - waist, 101.0), (39.0, 134.0), (35.0, 157.0), (22.0, 166.0)];
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let mut ring = vec![at(0.0, 47.0)];
    ring.extend(half.iter().map(|&(x, y)| at(x, y)));
    ring.push(at(0.0, 168.0));
    ring.extend(half.iter().rev().map(|&(x, y)| at(-x, y)));
    ring.push(at(0.0, 47.0));
    let curve = Spline::through(&ring, Some(Vec3::X), Some(Vec3::X)).map_err(Error::broken)?;
    let end = curve.knots.last().copied().unwrap_or(0.0);
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start: 0.0, end })
}

/// A round bar with a ball at each end.
fn leg(stage: &mut Stage, top: Vec3, foot: Vec3) -> Result<Body> {
    let bar = rod(&mut stage.shapes, top, foot, 2.6)?;
    let pad = sphere(&mut stage.shapes, top, 4.0)?;
    let shoe = sphere(&mut stage.shapes, foot, 3.4)?;
    join(&stage.shapes, &[&bar, &pad, &shoe])
}
