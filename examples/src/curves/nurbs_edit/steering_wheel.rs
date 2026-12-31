// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A steering wheel whose rim is one spline surface that goes around the wheel and around the tube, without a seam.

use super::sheet;
use crate::draw::{at, border, level, line, polygon, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Mesh, Result, Vec3,
    curve::{Curve, Periodic, Segment},
    solid::sphere,
    surface::{PeriodicSurface, Surface},
};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "steering_wheel",
    name: "Steering wheel with a seamless rim",
    about: "The whole rim is one spline surface that knows that it goes around, both around the wheel and around the \
            tube. Its finger waves, its flat bottom and the two thumb rests are only moved points; one thumb rest lies \
            right where the surface begins, and still no crease appears there. The hub cover is a closed curve of the \
            same kind.",
    look_at: "Above the wheel floats the net of the points of the rim; the red beads are the ones beside the place where \
              the surface begins. Move the thumb rest and the waves.",
    variants: &["periodic curves and surfaces as such"],
    settings: &[
        Setting::length("thumb", "How far the thumb rests stand out", 7.0, 0.0, 10.0),
        Setting::length("waves_deep", "Depth of the finger waves", 2.8, 0.0, 3.2),
        Setting::count("waves", "Finger waves around the rim", 12, 10, 14),
        Setting::length("flat", "How much the bottom is flattened", 24.0, 0.0, 34.0),
    ],
    build,
};

/// The radius of the rim to the middle of the tube, the radius of the tube and the number of points around the tube.
const BIG: f64 = 150.0;
const TUBE: f64 = 15.0;
const ROUND: usize = 8;
/// Where the surface begins: under the right thumb.
const FIRST: f64 = PI / 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (thumb, deep) = (values.number("thumb")?, values.number("waves_deep")?);
    let (waves, flat) = (values.count("waves")? as usize, values.number("flat")?);
    let around = 4 * waves;

    stage.step("Points", format!("{around} rings of {ROUND} points; a wave is four rings."));
    let points = rim_points(around, thumb, deep, flat);
    let knots = |count: usize| (0..=count).map(|i| i as f64).collect::<Vec<_>>();
    let rim = PeriodicSurface {
        degree_u: 3,
        degree_v: 3,
        closed_u: true,
        closed_v: true,
        knots_u: knots(around),
        knots_v: knots(ROUND),
        points: points.clone(),
        weights: None,
    };
    rim.check()?;

    stage.step("Rim", "The surface is opened, and the points along its two rims are the same, so they close the body.");
    let body = closed(stage, &rim)?;
    stage.show("Rim", Look::Wood, body)?;

    stage.step("Spokes and hub", "Three flat spokes and a round hub hold the rim.");
    let mut spokes = Vec::new();
    for (angle, reach) in [(0.0, BIG), (PI, BIG), (1.5 * PI, BIG - flat)] {
        let way = Vec3::new(f64::cos(angle), f64::sin(angle), 0.0);
        let side = Vec3::new(-way.y, way.x, 0.0);
        let corners =
            [way * 40.0 - side * 26.0, way * reach - side * 13.0, way * reach + side * 13.0, way * 40.0 + side * 26.0];
        spokes.push(raise(&mut stage.shapes, &level(-5.0), &[polygon(&corners)?], 10.0)?);
    }
    stage.show("Spokes", Look::Aluminium, together(&spokes)?)?;
    let hub = rod(&mut stage.shapes, Vec3::Z * -26.0, Vec3::Z * 6.0, 48.0)?;
    stage.show("Hub", Look::Steel, hub)?;

    stage.step("Hub cover", "Its outline is a closed spline without a seam: nine points around, three lobes.");
    let cover: Vec<Vec3> = (0..9)
        .map(|i| {
            let angle = -PI / 2.0 + TAU * f64::from(i) / 9.0;
            let reach = if i % 3 == 0 { 72.0 } else { 52.0 };
            at(reach * angle.cos(), reach * angle.sin())
        })
        .collect();
    let outline = Periodic { degree: 3, knots: knots(9), points: cover.clone(), weights: None };
    outline.check()?;
    let open = outline.opened();
    let (start, end) = open.domain();
    let whole = Segment { curve: Curve::Spline(Arc::new(open)), start, end };
    let pad = raise(&mut stage.shapes, &level(6.0), &[border([whole.clone()])], 9.0)?;
    stage.show("Hub cover", Look::Red, pad)?;

    stage.step("Net of points", "The points of the rim, joined to their neighbours, drawn above the wheel.");
    let up = Vec3::Z * 190.0;
    let mut lines = Vec::new();
    let mut beads = Vec::new();
    for i in 0..around {
        for j in 0..ROUND {
            let here = points[i * ROUND + j] + up;
            lines.push(line(here, points[(i + 1) % around * ROUND + j] + up)?);
            lines.push(line(here, points[i * ROUND + (j + 1) % ROUND] + up)?);
            if [around - 1, 0, 1].contains(&i) {
                beads.push(sphere(&mut stage.shapes, here, 3.6)?);
            }
        }
    }
    let lines = wires(&mut stage.shapes, &lines, 0.9)?;
    stage.mark("Net of the rim", lines)?;
    stage.show("Points beside the seam", Look::Red, together(&beads)?)?;

    // Across the place where the surface begins: the same direction and the same slope on both sides.
    let surface = Surface::Spline(Arc::new(rim.opened()));
    let mut kink: f64 = 0.0;
    let mut gap: f64 = 0.0;
    for k in 0..=64 {
        let v = ROUND as f64 * f64::from(k) / 64.0;
        let (before, after) = (normal(&surface, around as f64, v)?, normal(&surface, 0.0, v)?);
        kink = kink.max(before.cross(after).length().atan2(before.dot(after)));
        gap = gap.max((rim.point(around as f64 + 0.3, v) - rim.point(0.3, v)).length());
    }
    stage.proof("Largest angle between the two sides of the seam", kink.to_degrees(), "deg", 0.0);
    stage.proof("A round later the surface is at the same point", gap, "mm", 0.0);
    let second = (0..=60)
        .map(|k| {
            let v = ROUND as f64 * f64::from(k) / 60.0;
            let [_, one, _] = outline.derivatives(v);
            let [_, two, _] = outline.derivatives(v + outline.period());
            (one - two).length()
        })
        .fold(0.0, f64::max);
    stage.proof("The hub cover outline a round later, difference of its direction", second, "mm", 0.0);
    stage.note("Points of the rim", points.len() as f64, "");
    stage.note("Derivatives that agree where the outline begins", outline.smoothness() as f64, "");
    stage.note("Length of the hub cover outline", whole.length(), "mm");
    Ok(())
}

/// The body inside a surface that goes around in both directions: its facets, the points along the first and the last
/// u and v welded, which are the same.
fn closed(stage: &mut Stage, rim: &PeriodicSurface) -> Result<Body> {
    let sheet = sheet(&mut stage.shapes, rim.opened(), 0.002)?;
    let mut places: HashMap<[i64; 3], u32> = HashMap::new();
    let mut mesh = Mesh { points: Vec::new(), ..sheet.mesh.clone() };
    let numbers: Vec<u32> = sheet
        .mesh
        .points
        .iter()
        .map(|p| {
            let key = [p.x, p.y, p.z].map(|value| (value * 1e6).round() as i64);
            *places.entry(key).or_insert_with(|| {
                mesh.points.push(*p);
                mesh.points.len() as u32 - 1
            })
        })
        .collect();
    for triangle in &mut mesh.triangles {
        *triangle = triangle.map(|corner| numbers[corner as usize]);
    }
    Ok(Body { mesh, solid: true })
}

/// The unit normal of the surface at u and v.
fn normal(surface: &Surface, u: f64, v: f64) -> Result<Vec3> {
    surface.normal(u, v).ok_or_else(|| Error::broken("the rim has no direction here"))
}

/// The points that pull the rim, ring after ring, the rings along the wheel.
fn rim_points(around: usize, thumb: f64, deep: f64, flat: f64) -> Vec<Vec3> {
    // A cubic spline runs a little inside its points; these factors bring it back to the wanted radius.
    let grow = |count: usize| 6.0 / (4.0 + 2.0 * (TAU / count as f64).cos());
    let (big, tube) = (BIG * grow(around), TUBE * grow(ROUND));
    let mut points = Vec::with_capacity(around * ROUND);
    for i in 0..around {
        let angle = FIRST + TAU * i as f64 / around as f64;
        // The bottom is pressed to a straight edge.
        let low = -angle.sin();
        let radius = if low > 0.0 { big.min((big - flat) / low) } else { big };
        // Where the thumbs rest: the first ring of the surface and its neighbours, and the same on the left.
        let left = around / 3;
        let rest = match i {
            _ if i == 0 || i == left => 1.0,
            _ if i == 1 || i == around - 1 || i == left - 1 || i == left + 1 => 0.5,
            _ => 0.0,
        };
        for j in 0..ROUND {
            let turn = TAU * j as f64 / ROUND as f64;
            let inward = (-turn.cos()).max(0.0);
            let wave = deep * grow(ROUND) * (TAU * i as f64 / 4.0).cos() * inward;
            let bump = thumb * rest * inward;
            let reach = tube + wave;
            let out = radius + reach * turn.cos() - bump;
            let lift = reach * turn.sin() + bump * 0.6;
            points.push(Vec3::new(out * angle.cos(), out * angle.sin(), lift));
        }
    }
    points
}
