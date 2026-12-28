// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small wooden boat with two skins: the inner lining is the hull moved inwards, and the frames fit between them.

use super::hull::{HIGH, LONG, across, back_part, cross_section, section, surface_of};
use crate::draw::{border, line, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Vec3,
    curve::Segment,
    measure,
    solid::{Loft, Section, loft},
    surface::offset,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "rowing_boat",
    name: "Rowing boat with two skins",
    about: "A wooden boat whose hull is a freely curved surface through four cross sections. The inner lining is that \
            surface moved inwards, so the space between the two has the same width everywhere. The frames stand in \
            this space.",
    look_at: "The lining is only fitted in the back part, so that you see the frames in front of it. Change the space \
              between the skins: the lining moves and the frames grow with it.",
    variants: &["spline faces"],
    settings: &[
        Setting::length("space", "Space between hull and lining", 5.0, 3.0, 7.0),
        Setting::length("beam", "Width of the boat", 76.0, 64.0, 90.0),
        Setting::count("frames", "Frames", 6, 3, 8),
        Setting::factor("fitted", "Share of the lining already fitted", 0.5, 0.2, 0.8),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (space, beam) = (values.number("space")?, values.number("beam")?);
    let (frames, fitted) = (values.count("frames")?, values.number("fitted")?);

    stage.step("Hull", "A surface through four cross sections, wide in the middle and narrow at the bow.");
    let shares = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
    let outlines = shares.iter().map(|s| Ok([border([section(beam, *s)?])])).collect::<Result<Vec<_>>>()?;
    let sections: Vec<Section> =
        shares.iter().zip(&outlines).map(|(s, borders)| Section { place: across(s * LONG), borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: false };
    let hull = loft(&mut stage.shapes, &step)?;
    stage.show("Hull", Look::Red, hull.clone())?;

    stage.step("Back part", "The same curved surface once more, but only as far as the lining will be fitted today.");
    let part = back_part(&mut stage.shapes, &hull, LONG * fitted)?;
    stage.tool("Back part of the hull", part.clone())?;

    stage.step("Lining", format!("That part moved {space} mm inwards. It is a surface of its own."));
    let faces = topology(&stage.shapes, &part)?;
    let all: Vec<u32> = (0..faces.faces.len() as u32).collect();
    let lining = offset(&mut stage.shapes, &part, &faces, &all, space)?;
    let distance = farthest_from(stage, &hull, &lining, space)?;
    stage.proof("Space between hull and lining", distance, "mm", space);
    stage.show("Lining", Look::Wood, lining)?;

    stage.step("Frames", format!("{frames} curved frames of 3 mm stand in the space between hull and lining."));
    let mut ribs = Vec::new();
    for number in 0..frames {
        let x = LONG * (0.07 + 0.86 * f64::from(number) / f64::from(frames - 1));
        ribs.push(frame(stage, &hull, x, space)?);
    }
    stage.show("Frames", Look::Brass, crate::draw::together(&ribs)?)?;

    stage.step("Ends, rails and seats", "A board closes each end, a rail runs along each side, two seats lie across.");
    for (name, share, x) in [("Stern board", 0.0, -3.0), ("Bow board", 1.0, LONG)] {
        let side = section(beam, share)?;
        // The other way round, from left to right: the area is then on the left of the way
        let side = Segment { start: side.end, end: side.start, ..side };
        let flat = line(side.end_point(), side.start_point())?;
        let board = raise(&mut stage.shapes, &across(x), &[border([side, flat])], 3.0)?;
        stage.show(name, Look::Wood, board)?;
    }
    let rails = rails(stage, &hull)?;
    stage.show("Rails", Look::Black, rails)?;
    let mut seats = Vec::new();
    for share in [0.28, 0.62] {
        seats.push(seat(stage, &hull, LONG * share, space)?);
    }
    stage.show("Seats", Look::Wood, crate::draw::together(&seats)?)?;
    stage.note("Area of the hull", measure(&stage.shapes, &hull)?.area, "mm²");
    Ok(())
}

/// The distance from the hull to the corners of the inner skin, measured on the exact hull surface: of all of them the
/// one that differs most from `d`.
fn farthest_from(stage: &Stage, hull: &Body, inner: &Body, d: f64) -> Result<f64> {
    let surface = surface_of(&stage.shapes, hull)?;
    let mut worst = d;
    for point in inner.mesh.points.iter().step_by(97) {
        let found = surface.nearest(*point).distance;
        if (found - d).abs() > (worst - d).abs() {
            worst = found;
        }
    }
    Ok(worst)
}

/// A curve moved inwards, towards the middle of the boat, in its own plane.
fn inwards(curve: &Segment, by: f64) -> Result<Segment> {
    let middle = |segment: &Segment| segment.curve.point((segment.start + segment.end) / 2.0);
    let moved = curve.offset(Vec3::Z, by, 1e-6)?;
    if middle(&moved).y > middle(curve).y { Ok(moved) } else { curve.offset(Vec3::Z, -by, 1e-6) }
}

/// One frame: the band between the hull and the lining, a little clear of both.
fn frame(stage: &mut Stage, hull: &Body, x: f64, space: f64) -> Result<Body> {
    let skin = cross_section(&stage.shapes, hull, x)?;
    let (outer, inner) = (inwards(&skin, 0.5)?, inwards(&skin, space - 0.5)?);
    let top = line(outer.end_point(), inner.end_point())?;
    let back = Segment { start: inner.end, end: inner.start, ..inner.clone() };
    let close = line(inner.start_point(), outer.start_point())?;
    raise(&mut stage.shapes, &across(x - 1.5), &[border([outer, top, back, close])], 3.0)
}

/// A round rail on each upper edge of the hull.
fn rails(stage: &mut Stage, hull: &Body) -> Result<Body> {
    let parts = topology(&stage.shapes, hull)?;
    let lift = Vec3::Z * 1.7;
    let mut curves = Vec::new();
    for edge in &parts.edges {
        let curve = &edge.curve;
        let middle = curve.curve.point((curve.start + curve.end) / 2.0);
        // The edges across the ends also end up there, but dip down between
        if [curve.start_point(), middle, curve.end_point()].iter().all(|p| (p.z - HIGH).abs() < 1e-6) {
            let matrix = echoes_kernel::Matrix { origin: lift, ..Matrix::IDENTITY };
            curves.push(curve.moved(&matrix).ok_or_else(|| Error::broken("a rail without a curve"))?);
        }
    }
    wires(&mut stage.shapes, &curves, 3.2)
}

/// A plank across the boat that stops short of the lining.
fn seat(stage: &mut Stage, hull: &Body, x: f64, space: f64) -> Result<Body> {
    let skin = cross_section(&stage.shapes, hull, x)?;
    let height = 0.6 * HIGH;
    // The half width of the hull at the height of the seat, found along the curve
    let (mut low, mut high) = (skin.start, (skin.start + skin.end) / 2.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if skin.curve.point(middle).y > height {
            low = middle;
        } else {
            high = middle;
        }
    }
    let half = -skin.curve.point(low).x - space * 1.3 - 1.0;
    crate::draw::block(&mut stage.shapes, Vec3::new(x - 5.0, -half, height - 2.5), Vec3::new(x + 5.0, half, height))
}
