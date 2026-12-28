// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A propeller: the section of its blades is made of two splines of degree 5, swept outwards with a twist.

use super::{draw_curve, net, shifted, thin, x_dy};
use crate::draw::{at, line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3, cut, join, measure, moved,
    pattern::circle,
    sketch::{CurveKind, Drawing, areas},
    solid::{Revolve, Sweep, revolve, sweep},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "propeller",
    name: "Propeller",
    about: "A propeller for a small fan drive. The section of a blade is drawn with two splines of degree 5, each pulled \
            by seven points: round at the nose, thin at the back. The section is swept outwards, turns on its way and \
            gets smaller. The nose cap of the hub is a degree 5 spline, too.",
    look_at: "The orange line on the left is the bare section, drawn three times as large, with the points that pull it. \
              Change the thickness or the curve of the blade and see which points move.",
    variants: &["degree 3 and 5, open"],
    settings: &[
        Setting::length("thick", "Thickness of the section", 4.0, 2.5, 6.0),
        Setting::length("camber", "How far the section is bent", 2.0, 0.0, 4.0),
        Setting::count("blades", "Number of blades", 4, 3, 6),
        Setting::angle("twist", "Twist of a blade", 26.0, 10.0, 36.0),
    ],
    build,
};

/// The width of the section at the root, the radius where a blade begins inside the hub and where it ends.
const CHORD: f64 = 24.0;
const ROOT: f64 = 10.0;
const TIP: f64 = 80.0;
/// The share of the size of the section that is left at the tip.
const SMALL: f64 = 0.6;
/// The radius and half the length of the hub.
const HUB: f64 = 16.0;
const HALF: f64 = 12.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (thick, camber) = (values.number("thick")?, values.number("camber")?);
    let (blades, twist) = (values.count("blades")?, values.angle("twist")?);

    stage.step("Section", "Two splines of degree 5 from the nose to the back, and a short line that closes the back.");
    // Each point as its share of the width, its share of the thickness and its share of the bend.
    let shape = |parts: [f64; 3]| at(CHORD * (parts[0] - 0.4), thick * parts[1] + camber * parts[2]);
    let upper = [
        [0.0, 0.0, 0.0],
        [0.0, 0.55, 0.0],
        [0.12, 0.85, 0.45],
        [0.35, 0.85, 1.25],
        [0.55, 0.6, 1.35],
        [0.8, 0.28, 0.75],
        [1.0, 0.08, 0.0],
    ]
    .map(shape);
    let lower = [
        [1.0, -0.08, 0.0],
        [0.8, -0.14, 0.55],
        [0.55, -0.24, 0.9],
        [0.35, -0.36, 0.8],
        [0.12, -0.44, 0.2],
        [0.0, -0.4, 0.0],
        [0.0, 0.0, 0.0],
    ]
    .map(shape);
    let mut sketch = Drawing::default();
    let top: Vec<u32> = upper.iter().map(|p| sketch.point(*p)).collect();
    let mut bottom: Vec<u32> = lower[..6].iter().map(|p| sketch.point(*p)).collect();
    bottom.push(top[0]);
    let ends = [top[6], bottom[0]];
    for points in [top, bottom] {
        let kind = CurveKind::Control { points, degree: 5, closed: false };
        draw_curve(&mut sketch, kind);
    }
    let kind = CurveKind::Line { start: ends[0], end: ends[1] };
    draw_curve(&mut sketch, kind);
    let area = areas(&sketch)?.into_iter().next().ok_or_else(|| Error::broken("the section is not closed"))?;
    // Green's theorem: the two splines and the short line at the back.
    let back = (upper[6].x + lower[0].x) / 2.0 * (lower[0].y - upper[6].y);
    let second_way = (x_dy(&upper, 5) + back + x_dy(&lower, 5)).abs();
    stage.proof("Area of the section", area.size, "mm²", second_way);

    // The bare section, three times as large, with its points.
    let large = |p: Vec3| Vec3::new(3.0 * p.x - 145.0, 0.0, 3.0 * p.y);
    let mut wired = Vec::new();
    for number in 0..3 {
        let curve = shifted(&sketch.segment(number)?, &large)?;
        wired.push(thin(&mut stage.shapes, &curve, 1.2)?);
    }
    stage.mark("Bare section", together(&wired)?)?;
    net(stage, &[upper.map(large).to_vec(), lower.map(large).to_vec()], 0.5, 3.0)?;

    stage.step("Blade", format!("The section is swept outwards. It turns by {:.0}° and shrinks.", twist.to_degrees()));
    // At the root the section stands at 50 degrees to the plane in which the propeller turns.
    let steep = 50.0f64.to_radians();
    let across = Vec3::new(0.0, steep.sin(), steep.cos());
    let place = Frame { origin: Vec3::X * ROOT, x: across, y: Vec3::X.cross(across), z: Vec3::X };
    let path = line(Vec3::X * ROOT, Vec3::X * TIP)?;
    let step = Sweep {
        place,
        borders: &area.borders,
        path: std::slice::from_ref(&path),
        keeps_direction: false,
        twist,
        scale: SMALL,
        solid: true,
    };
    let blade = sweep(&mut stage.shapes, &step)?;
    // The size falls evenly from 1 to SMALL, so the area falls with its square. A twist takes nothing away.
    let volume = second_way * (TIP - ROOT) * (1.0 + SMALL + SMALL * SMALL) / 3.0;
    stage.proof("Volume of a blade", measure(&stage.shapes, &blade)?.volume, "mm³", volume);
    stage.tool("One blade alone", blade.clone())?;

    stage.step("Hub", format!("{blades} copies of the blade around the hub, joined to it, and a hole for the shaft."));
    let axis = Axis { origin: Vec3::ZERO, direction: -Vec3::Y };
    let mut hub = rod(&mut stage.shapes, Vec3::Y * HALF, -Vec3::Y * HALF, HUB)?;
    for matrix in circle(&axis, blades, TAU, false)? {
        let copy = moved(&mut stage.shapes, &blade, &matrix)?;
        hub = join(&stage.shapes, &[&hub, &copy])?;
    }
    let bore = rod(&mut stage.shapes, Vec3::Y * (HALF + 1.0), -Vec3::Y * (HALF + 1.0), 4.0)?;
    let hub = cut(&stage.shapes, &hub, &[&bore])?;
    stage.show("Propeller", Look::Blue, hub)?;
    let shaft = rod(&mut stage.shapes, Vec3::Y * 34.0, -Vec3::Y * HALF, 4.0)?;
    stage.show("Shaft", Look::Steel, shaft)?;

    stage.step("Nose cap", "A degree 5 spline from the tip to the rim, turned about the axis.");
    let mut cap = Drawing::default();
    let profile = [at(0.0, 18.0), at(6.0, 18.0), at(11.0, 16.0), at(14.0, 11.0), at(HUB, 6.0), at(HUB, 0.0)];
    let points: Vec<u32> = profile.iter().map(|p| cap.point(*p)).collect();
    let middle = cap.point(at(0.0, 0.0));
    let (tip, rim) = (points[0], points[points.len() - 1]);
    for kind in [
        CurveKind::Control { points, degree: 5, closed: false },
        CurveKind::Line { start: rim, end: middle },
        CurveKind::Line { start: middle, end: tip },
    ] {
        draw_curve(&mut cap, kind);
    }
    let cap = areas(&cap)?.into_iter().next().ok_or_else(|| Error::broken("the cap is not closed"))?;
    // The sketch of the cap: x away from the axis, y to the front.
    let lying = Frame { origin: -Vec3::Y * HALF, x: Vec3::X, y: -Vec3::Y, z: Vec3::X.cross(-Vec3::Y) };
    let step = Revolve {
        place: lying,
        borders: &cap.borders,
        axis: Axis { origin: -Vec3::Y * HALF, direction: -Vec3::Y },
        start: 0.0,
        end: TAU,
        solid: true,
    };
    let cap = revolve(&mut stage.shapes, &step)?;
    stage.show("Nose cap", Look::Aluminium, cap)?;
    stage.note("Angle of the section at the tip", steep.to_degrees() - twist.to_degrees(), "deg");
    Ok(())
}
