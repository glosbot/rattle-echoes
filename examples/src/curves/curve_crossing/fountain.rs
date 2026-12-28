// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A fountain: each jet of water ends where its curve goes through the water or hits the sloping wall of the basin.

use crate::draw::{at, dots, polygon, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    curve::{
        Curve, Segment, Spline,
        crossing::{Area, Borders, curve_and_surface},
    },
    solid::{Revolve, revolve, torus},
    surface::Surface,
};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "fountain",
    name: "Fountain in a sloping basin",
    about: "Jets leave a nozzle on a column and fall in parabolas. Where each one lands is where its curve first goes \
            through a surface: the flat water or the cone of the basin wall. A splash ring is put there, lying on that \
            surface.",
    look_at: "Turn up the strength: the long jets leave the water and hit the sloping wall, and their rings tilt with \
              it. Raise the water and they land on it again.",
    variants: &["curve and surface"],
    settings: &[
        Setting::length("reach", "Strength of the long jets", 100.0, 60.0, 106.0),
        Setting::length("water", "Height of the water", 16.0, 8.0, 30.0),
        Setting::count("jets", "Jets of each kind", 7, 5, 9),
    ],
    build,
};

/// The wall of the basin: its radius at the floor, how much it widens per millimetre of height, and its height.
const FLOOR: f64 = 92.0;
const SLOPE: f64 = 1.25;
const RIM: f64 = 42.0;
/// Where the jets leave: height and distance from the axis.
const NOZZLE: (f64, f64) = (78.0, 13.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (reach, level) = (values.number("reach")?, values.number("water")?);
    let jets = values.count("jets")?;
    let (height, out) = NOZZLE;

    stage.step("Basin", "Turned from its outline: a floor, a wall that leans outwards, and a flat rim.");
    let wall = |z: f64| FLOOR + SLOPE * z;
    let outline = [
        at(0.0, -12.0),
        at(wall(0.0) + 8.0, -12.0),
        at(wall(RIM) + 14.0, RIM),
        at(wall(RIM), RIM),
        at(wall(0.0), 0.0),
        at(0.0, 0.0),
    ];
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turn = Revolve { place: upright, borders: &[polygon(&outline)?], axis, start: 0.0, end: TAU, solid: true };
    let basin = revolve(&mut stage.shapes, &turn)?;
    stage.show("Basin", Look::Grey, basin)?;
    let column = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (height - 6.0), 9.0)?;
    stage.show("Column", Look::Steel, column)?;
    let head = rod(&mut stage.shapes, Vec3::Z * (height - 6.0), Vec3::Z * height, out + 3.0)?;
    stage.show("Nozzle head", Look::Brass, head)?;

    stage.step("Water", "A sheet of water at the set height.");
    let pool = rod(&mut stage.shapes, Vec3::Z * (level - 1.0), Vec3::Z * level, wall(level) - 2.0)?;
    stage.show("Water", Look::Clear, pool)?;

    stage.step(
        "Jets",
        "Each jet is a parabola. It is searched against the water plane and against the cone of the wall; the first \
         place counts.",
    );
    let water = Area::whole(Surface::Plane { frame: Frame { origin: Vec3::Z * level, ..Frame::WORLD } });
    // The inner face of the basin: the cone, between the floor and the rim.
    let cone = Surface::Cone { frame: Frame::WORLD, radius: FLOOR, half_angle: SLOPE.atan() };
    let side = Area { surface: cone.clone(), borders: Borders::Window([-PI, PI, 0.0, RIM]) };
    let (mut hits, mut streams) = (Vec::new(), [Vec::new(), Vec::new()]);
    // Short and long jets: how high they rise, and how far they are out when they are back at nozzle height.
    for (kind, (rise, far)) in [(22.0_f64, 46.0), (42.0, reach)].into_iter().enumerate() {
        // Falling with 1 mm per unit of time squared.
        let up = (2.0 * rise).sqrt();
        let along = far / (2.0 * up);
        let time = up + (up * up + 2.0 * height).sqrt();
        for k in 0..jets {
            let angle = TAU * (f64::from(k) + 0.5 * kind as f64) / f64::from(jets) + 0.2;
            let way = Vec3::new(angle.cos(), angle.sin(), 0.0);
            let start = way * out + Vec3::Z * height;
            let speed = way * along + Vec3::Z * up;
            let points =
                vec![start, start + speed * (time / 2.0), start + speed * time - Vec3::Z * (time * time / 2.0)];
            let knots = vec![0.0, 0.0, 0.0, time, time, time];
            let spline = Spline { degree: 2, knots, points, weights: Vec::new() };
            let jet = Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: time };
            let on_water = curve_and_surface(&jet, &water).map_err(Error::refused)?;
            let on_wall = curve_and_surface(&jet, &side).map_err(Error::refused)?;
            let flat = |p: Vec3| p.x.hypot(p.y);
            let first = on_water
                .places
                .iter()
                .filter(|hit| flat(hit.point) <= wall(level))
                .map(|hit| (hit.t, hit.point, Vec3::Z, false))
                .chain(on_wall.places.iter().filter(|hit| hit.point.z >= level).map(|hit| {
                    let normal = cone.normal(hit.u, hit.v).unwrap_or(Vec3::Z);
                    (hit.t, hit.point, if normal.z > 0.0 { normal } else { -normal }, true)
                }))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let (t, point, normal, on_cone) = first.ok_or_else(|| Error::broken("a jet leaves the fountain"))?;
            if k == 0 {
                // The same time from the equation of the parabola with the plane or with the cone.
                let formula = if on_cone {
                    let (a, b, c) = (SLOPE / 2.0, along - SLOPE * up, out - FLOOR - SLOPE * height);
                    (-b + (b * b - 4.0 * a * c).sqrt()) / (2.0 * a)
                } else {
                    up + (up * up + 2.0 * (height - level)).sqrt()
                };
                let name = ["short", "long"][kind];
                stage.proof(
                    format!("Distance from the axis where a {name} jet lands"),
                    flat(point),
                    "mm",
                    out + along * formula,
                );
            }
            streams[kind].push(Segment { end: t, ..jet });
            hits.push((point, normal));
        }
    }
    for (name, list) in ["Short jets", "Long jets"].into_iter().zip(&streams) {
        let body = wires(&mut stage.shapes, list, 3.6)?;
        stage.show(name, Look::Blue, body)?;
    }

    stage.step("Splashes", "A ring on the surface where each jet lands.");
    for (k, &(point, normal)) in hits.iter().enumerate() {
        let body = torus(&mut stage.shapes, &Axis { origin: point, direction: normal }, 7.0, 1.4)?;
        stage.show(format!("Splash {}", k + 1), Look::White, body)?;
    }
    let places: Vec<Vec3> = hits.iter().map(|hit| hit.0).collect();
    let body = dots(&mut stage.shapes, &places, 5.0)?;
    stage.mark("Landing places", body)
}
