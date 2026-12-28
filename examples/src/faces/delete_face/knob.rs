// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A die-cast clamping knob that loses first its roundings and then its bevels: three stages side by side.

use crate::draw::{at, circle, level, polygon, raise, rod};
use crate::faces::history::pick::only;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Topology, Vec3,
    curve::Curve,
    cut,
    edge::{Bevel, BevelSize, Radius, Rounding, chamfer, fillet},
    face::delete_face,
    join, measure, moved, topology,
};
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "knob",
    name: "Die-cast clamping knob, simplified",
    about: "A star-shaped knob that a hand turns to clamp something. As a casting it has bevels on its upright edges and \
            on its hub, and roundings above and below. For a drawing or a simulation these are deleted in two goes: first \
            the roundings, then the bevels.",
    look_at: "Three stages from left to right: the knob with its roundings in red and its bevels in yellow, then without \
              roundings, then without bevels. Change the lobes and the sizes: the last knob only follows the lobes and the \
              thickness.",
    variants: &["roundings and bevels"],
    settings: &[
        Setting::count("lobes", "Number of lobes", 5, 4, 6),
        Setting::length("bevel", "Width of the bevels", 4.0, 3.0, 5.0),
        Setting::length("round", "Radius of the roundings", 2.5, 2.0, 3.0),
        Setting::length("thick", "Thickness of the star", 20.0, 16.0, 26.0),
    ],
    build,
};

/// From the axis to the tips of the lobes, and half the width of a lobe.
const TIP: f64 = 52.0;
const HALF: f64 = 16.0;
/// How far before the tip the end of a lobe begins to close.
const END: f64 = 10.0;
/// The radius of the hub on top, its height above the star, and the radius of the bore.
const HUB: f64 = 16.0;
const RISE: f64 = 16.0;
const BORE: f64 = 7.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let lobes = values.count("lobes")?;
    let (bevel, round, thick) = (values.number("bevel")?, values.number("round")?, values.number("thick")?);
    let top = thick + RISE;
    stage.step(
        "Plain shape",
        "A star with lobes that end in three flat facets, a round hub on top, and a bore through both.",
    );
    let outline = outline(lobes);
    let corners: Vec<Vec3> = outline.iter().map(|(x, y)| at(*x, *y)).collect();
    let star = raise(&mut stage.shapes, &level(0.0), &[polygon(&corners)?], thick)?;
    let hub = raise(&mut stage.shapes, &level(thick - 1.0), &[circle(Vec3::ZERO, HUB)], RISE + 1.0)?;
    let solid = join(&stage.shapes, &[&star, &hub])?;
    let bore = rod(&mut stage.shapes, Vec3::Z * -1.0, Vec3::Z * (top + 1.0), BORE)?;
    let plain = cut(&stage.shapes, &solid, &[&bore])?;

    stage.step("Bevels", "All upright edges of the star and the upper edge of the hub are bevelled.");
    let own = topology(&stage.shapes, &plain)?;
    let edges: Vec<u32> = (0..)
        .zip(&own.edges)
        .filter(|(_, edge)| upright(edge) || circle_at(edge, HUB, top))
        .map(|(number, _)| number)
        .collect();
    let bevelled = chamfer(&mut stage.shapes, &plain, &own, &[Bevel { edges, size: BevelSize::Equal(bevel) }])?;

    stage.step("Roundings", "The edges around the top and the bottom of the star and the foot of the hub are rounded.");
    let own = topology(&stage.shapes, &bevelled)?;
    let edges: Vec<u32> = (0..)
        .zip(&own.edges)
        .filter(|(_, edge)| {
            let straight = matches!(edge.curve.curve, Curve::Line { .. }) && !upright(edge) && level_at(edge, thick);
            straight || circle_at(edge, HUB, thick)
        })
        .map(|(number, _)| number)
        .collect();
    let rounding = Rounding { edges, radius: Radius::Constant(round), smooth: false };
    let full = fillet(&mut stage.shapes, &bevelled, &own, &[rounding], true)?;

    stage.step("Delete the roundings", "Every rounded face is deleted; the flat faces grow back to sharp edges.");
    let own = topology(&stage.shapes, &full)?;
    // A face that was not there before the roundings is one of them; one that was not there before the bevels is one.
    let [before_bevels, before_roundings] = [&plain, &bevelled].map(|body| surfaces(stage, body));
    let (before_bevels, before_roundings) = (before_bevels?, before_roundings?);
    let bent = new_faces(&own, &before_roundings);
    let sharp = delete_face(&mut stage.shapes, &full, &own, &bent)?;

    stage.step("Delete the bevels", "Then every bevel is deleted, and the corners are sharp again.");
    let middle = topology(&stage.shapes, &sharp)?;
    let slanted = new_faces(&middle, &before_bevels);
    let last = delete_face(&mut stage.shapes, &sharp, &middle, &slanted)?;

    let volume = measure(&stage.shapes, &sharp)?.volume;
    stage.proof("Volume with bevels only", volume, "mm³", measure(&stage.shapes, &bevelled)?.volume);
    // The star by the shoelace rule, less the bore, and the ring of the hub.
    let expected = (area(&outline) - PI * BORE * BORE) * thick + PI * (HUB * HUB - BORE * BORE) * RISE;
    stage.proof("Volume of the plain knob", measure(&stage.shapes, &last)?.volume, "mm³", expected);
    stage.note("Rounded faces deleted", bent.len() as f64, "");
    stage.note("Bevels deleted", slanted.len() as f64, "");

    stage.step("Side by side", "All three stages.");
    let old = new_faces(&own, &before_bevels).into_iter().filter(|face| !bent.contains(face)).collect::<Vec<_>>();
    painted(stage, "With all", &full, &own, -1.0, [&bent, &old])?;
    painted(stage, "No roundings", &sharp, &middle, 0.0, [&[], &slanted])?;
    stage.before("Knob with everything", full)?;
    let last = aside(stage, &last, 1.0)?;
    stage.show("Plain knob", Look::Blue, last)
}

/// The corners of the star, counter-clockwise: four at the blunt end of each lobe and one where it meets the next.
fn outline(lobes: u32) -> Vec<(f64, f64)> {
    let turn = TAU / f64::from(lobes);
    let mut corners = Vec::new();
    for lobe in 0..lobes {
        // One lobe points to the front.
        let angle = -TAU / 4.0 + turn * f64::from(lobe);
        let (sin, cos) = angle.sin_cos();
        for (out, side) in [(TIP - END, -HALF), (TIP, -HALF / 2.0), (TIP, HALF / 2.0), (TIP - END, HALF)] {
            corners.push((out * cos - side * sin, out * sin + side * cos));
        }
        let root = HALF / (turn / 2.0).sin();
        let (sin, cos) = (angle + turn / 2.0).sin_cos();
        corners.push((root * cos, root * sin));
    }
    corners
}

/// The area of a polygon by the shoelace rule.
fn area(corners: &[(f64, f64)]) -> f64 {
    let twice: f64 = corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
    twice.abs() / 2.0
}

fn upright(edge: &echoes_kernel::Edge) -> bool {
    let (a, b) = (edge.curve.start_point(), edge.curve.end_point());
    // Only the edges of the star: the seams of the hub and of the bore lie nearer to the axis.
    (a.z - b.z).abs() > 1.0 && a.x.hypot(a.y) > HUB + 1.0
}

fn level_at(edge: &echoes_kernel::Edge, thick: f64) -> bool {
    let z = edge.curve.start_point().z;
    (z - edge.curve.end_point().z).abs() < 1e-6 && (z.abs() < 1e-6 || (z - thick).abs() < 1e-6)
}

fn circle_at(edge: &echoes_kernel::Edge, wanted: f64, height: f64) -> bool {
    matches!(edge.curve.curve, Curve::Circle { radius, .. } if (radius - wanted).abs() < 1e-6)
        && (edge.curve.start_point().z - height).abs() < 1e-6
}

/// The surfaces on which the faces of a body lie.
fn surfaces(stage: &Stage, body: &Body) -> Result<BTreeSet<u32>> {
    Ok(topology(&stage.shapes, body)?.faces.iter().map(|face| face.surface).collect())
}

/// The faces that lie on none of these surfaces.
fn new_faces(own: &Topology, known: &BTreeSet<u32>) -> Vec<u32> {
    (0..own.faces.len() as u32).filter(|face| !known.contains(&own.faces[*face as usize].surface)).collect()
}

/// Moves a body along the line that runs level across the picture: -1 is the left place, 1 the right one.
fn aside(stage: &mut Stage, body: &Body, place: f64) -> Result<Body> {
    let way = Vec3::new(0.916, 0.401, 0.0) * (place * (2.0 * TIP + 8.0));
    moved(&mut stage.shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}

/// Shows one stage as sheets: roundings red, bevels yellow, all others calm.
fn painted(stage: &mut Stage, name: &str, body: &Body, own: &Topology, place: f64, sets: [&[u32]; 2]) -> Result<()> {
    let rest: Vec<u32> =
        (0..own.faces.len() as u32).filter(|face| !sets.iter().any(|set| set.contains(face))).collect();
    let all = [(&rest[..], Look::Aluminium, "other faces"), (sets[0], Look::Red, "roundings")];
    for (faces, look, what) in all.into_iter().chain([(sets[1], Look::Yellow, "bevels")]) {
        if faces.is_empty() {
            continue;
        }
        let sheet = only(body, own, faces)?;
        let sheet = aside(stage, &sheet, place)?;
        stage.show(format!("{name}: {what}"), look, sheet)?;
    }
    Ok(())
}
