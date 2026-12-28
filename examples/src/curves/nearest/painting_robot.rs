// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A painting robot over a car body: the nozzle points at the nearest place of the paintwork.

use crate::draw::{block, dots, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, DISTANCE, Error, Mesh, Result, Vec3,
    curve::{
        Curve, Segment, Spline,
        curve_tools::{Shape, near},
    },
    solid::{End, cone, sphere, torus},
    surface::{SplineSurface, Surface},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "painting_robot",
    name: "Painting robot over a car body",
    about: "A spray nozzle hangs over a car. To paint evenly it has to point straight at the paint, so the control asks \
            for the nearest place on the curved body and holds the nozzle along the line to it. A second line goes to \
            the nearest place on the sealing seam along the side.",
    look_at: "Move the nozzle over the car. The short orange line stays square to the body, and the arm follows. The \
              line to the black seam jumps along the seam and stays square to it.",
    variants: &["point and curve, point and surface"],
    settings: &[
        Setting::length("x", "Nozzle along the car", 20.0, -80.0, 100.0),
        Setting::length("y", "Nozzle across the car", -45.0, -100.0, 20.0),
        Setting::length("height", "Height of the nozzle", 165.0, 145.0, 195.0),
    ],
    build,
};

/// The side view of the body along its middle: places along the car and their heights.
const PROFILE: [(f64, f64); 12] = [
    (-150.0, 38.0),
    (-143.0, 68.0),
    (-108.0, 74.0),
    (-74.0, 78.0),
    (-42.0, 108.0),
    (-8.0, 118.0),
    (26.0, 115.0),
    (52.0, 100.0),
    (80.0, 78.0),
    (115.0, 70.0),
    (143.0, 58.0),
    (150.0, 38.0),
];
/// Across the car: how far from the middle, and which share of the height above the sill is left there.
const ACROSS: [(f64, f64); 7] =
    [(-62.0, 0.0), (-60.0, 0.6), (-46.0, 0.94), (0.0, 1.0), (46.0, 0.94), (60.0, 0.6), (62.0, 0.0)];
const SILL: f64 = 30.0;
/// The two links of the arm.
const LINK: f64 = 205.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let tip = Vec3::new(values.number("x")?, values.number("y")?, values.number("height")?);

    stage.step("Floor", "The floor of the paint shop.");
    let floor = block(&mut stage.shapes, Vec3::new(-270.0, -110.0, -10.0), Vec3::new(175.0, 100.0, 0.0))?;
    stage.show("Floor", Look::Grey, floor)?;

    stage.step("Car body", "One smooth surface through seven side views. Its windows are pieces of the same surface.");
    let row = |(y, share): (f64, f64)| {
        let narrow = |x: f64| 1.0 - 0.14 * (x / 150.0).powi(4);
        let points: Vec<Vec3> =
            PROFILE.iter().map(|&(x, z)| Vec3::new(x, y * narrow(x), SILL + (z - SILL) * share)).collect();
        Spline::through(&points, None, None).map_err(Error::refused)
    };
    let rows = ACROSS.iter().map(|&place| row(place)).collect::<Result<Vec<_>>>()?;
    let spline = SplineSurface::through(&rows, false, None, None).map_err(Error::refused)?;
    let (u, v) = (spline.domain_u(), spline.domain_v());
    let shell = Surface::Spline(Arc::new(spline));
    // Where windows begin along the car and across it, found on the surface.
    let along = |x: f64| shell.nearest(Vec3::new(x, 0.0, 130.0)).u;
    let cross = |y: f64, z: f64| shell.nearest(Vec3::new(0.0, y, z)).v;
    let us = [u.0, along(-72.0), along(-40.0), along(40.0), along(78.0), u.1];
    let vs = [v.0, cross(-64.0, 88.0), cross(-46.0, 116.0), cross(46.0, 116.0), cross(64.0, 88.0), v.1];
    let number = stage.shapes.surfaces.len() as u32;
    stage.shapes.surfaces.push(shell.clone());
    let (mut paint, mut glass) = (Vec::new(), Vec::new());
    for i in 0..5 {
        for j in 0..5 {
            let patch = shell.facets((us[i], us[i + 1]), (vs[j], vs[j + 1]), DISTANCE.max(0.008), (&[], &[]))?;
            let surfaces = vec![number; patch.triangles.len()];
            let mesh = Mesh { points: patch.points, triangles: patch.triangles, surfaces };
            let window = ((i == 1 || i == 3) && j == 2) || (i == 2 && (j == 1 || j == 3));
            if window { &mut glass } else { &mut paint }.push(Body { mesh, solid: false });
        }
    }
    stage.show("Paintwork", Look::Blue, together(&paint)?)?;
    stage.show("Windows", Look::Black, together(&glass)?)?;
    for (number, (x, y)) in [(-98.0, -66.0), (98.0, -66.0), (-98.0, 66.0), (98.0, 66.0)].into_iter().enumerate() {
        let axis = Axis { origin: Vec3::new(x, y, 28.0), direction: Vec3::Y };
        let tyre = torus(&mut stage.shapes, &axis, 19.0, 9.0)?;
        stage.show(format!("Tyre {}", number + 1), Look::Black, tyre)?;
        let hub = rod(&mut stage.shapes, axis.origin - Vec3::Y * 6.0, axis.origin + Vec3::Y * 6.0, 12.0)?;
        stage.show(format!("Wheel {}", number + 1), Look::Aluminium, hub)?;
    }

    stage.step("Seam", "A curve on the side of the body, where sealing paste goes.");
    let waist = cross(-70.0, 55.0);
    let points: Vec<Vec3> =
        [-135.0, -90.0, -45.0, 0.0, 45.0, 90.0, 135.0].iter().map(|&x| shell.point(along(x), waist)).collect();
    let spline = Spline::through(&points, None, None).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    let seam = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
    let body = wires(&mut stage.shapes, [&seam], 4.0)?;
    stage.show("Seam", Look::Black, body)?;

    stage.step("Nearest places", "From the nozzle tip to the paint, and from the nozzle tip to the seam.");
    let foot = shell.nearest(tip);
    let paint_at = shell.point(foot.u, foot.v);
    let away = (tip - paint_at).unit().ok_or_else(|| Error::refused("the nozzle touches the car"))?;
    let found = near(Shape::Point(tip), Shape::Surface(&shell, [u.0, u.1, v.0, v.1]))?;
    let second = found.nearest().ok_or_else(|| Error::broken("no nearest place"))?;
    stage.proof("Nozzle to paint", (tip - paint_at).length(), "mm", second.distance);
    let normal = shell.normal(foot.u, foot.v).ok_or_else(|| Error::broken("no normal"))?;
    stage.proof("Line along the normal of the paint (cosine)", normal.dot(away).abs(), "", 1.0);
    let t = seam.nearest(tip);
    let seam_at = seam.curve.point(t);
    let way = (tip - seam_at).unit().ok_or_else(|| Error::refused("the nozzle touches the seam"))?;
    let tangent = seam.curve.derivatives(t)[1].unit().ok_or_else(|| Error::broken("no direction"))?;
    stage.proof("Line square to the seam (sine)", way.cross(tangent).length(), "", 1.0);
    stage.note("Nozzle to seam", (tip - seam_at).length(), "mm");
    for (name, place, thick) in
        [("Shortest line to the paint", paint_at, 4.5), ("Shortest line to the seam", seam_at, 3.0)]
    {
        let body = rod(&mut stage.shapes, tip, place, thick / 2.0)?;
        stage.mark(name, body)?;
    }
    let body = dots(&mut stage.shapes, &[paint_at, seam_at], 9.0)?;
    stage.mark("Nearest places", body)?;

    stage.step("Robot arm", "Two links of 205 mm reach the wrist, and the nozzle looks along the shortest line.");
    let wrist = tip + away * 50.0;
    let shoulder = Vec3::new(-215.0, 30.0, 105.0);
    let reach = wrist - shoulder;
    let flat = Vec3::new(reach.x, reach.y, 0.0);
    let level = flat.unit().ok_or_else(|| Error::refused("the wrist is above the base"))?;
    let angle = reach.z.atan2(flat.length()) + (reach.length() / (2.0 * LINK)).acos();
    let elbow = shoulder + level * (LINK * angle.cos()) + Vec3::Z * (LINK * angle.sin());
    let base = Vec3::new(shoulder.x, shoulder.y, 0.0);
    let body = cone(&mut stage.shapes, End { centre: base, radius: 34.0 }, End { centre: shoulder, radius: 17.0 })?;
    stage.show("Base", Look::Yellow, body)?;
    for (name, from, to, thick) in [("Upper arm", shoulder, elbow, 12.0), ("Forearm", elbow, wrist, 9.0)] {
        let body = rod(&mut stage.shapes, from, to, thick)?;
        stage.show(name, Look::Yellow, body)?;
    }
    for (name, place, size) in [("Shoulder", shoulder, 18.0), ("Elbow", elbow, 16.0), ("Wrist", wrist, 13.0)] {
        let body = sphere(&mut stage.shapes, place, size)?;
        stage.show(name, Look::Steel, body)?;
    }
    let body = cone(&mut stage.shapes, End { centre: wrist, radius: 10.0 }, End { centre: tip, radius: 4.0 })?;
    stage.show("Nozzle", Look::Aluminium, body)
}
