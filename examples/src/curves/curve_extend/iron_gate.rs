// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A garden gate of wrought iron: short bars are led up into the arch, and drawn bends are curled into scrolls.

use crate::draw::{line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline, crossing::Area, curve_tools::Extend},
    solid::{PathCorners, Pipe, PipeSection, pipe, sphere, torus},
    surface::{SplineSurface, Surface},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "iron_gate",
    name: "Iron garden gate with scrolls",
    about: "A gate with an arched top, forged from round iron. Every bar is first only a short stub on the bottom rail, \
            and every scroll only a short bend. The operation leads each bar straight up until it meets the arch, and \
            curls each bend further into a scroll. The red iron is what it added.",
    look_at: "See how every bar stops exactly under the arch, each at its own height. Change the height of the arch, \
              the length of the curls, or whether the curls stay on a circle or go on as they bend.",
    variants: &["straight, round, as it bends, up to a point"],
    settings: &[
        Setting::choice("curl", "How the scrolls go on", &["on a circle", "as they bend"]),
        Setting::length("length", "Length of each curl", 55.0, 20.0, 62.0),
        Setting::length("peak", "Height of the arch in the middle", 215.0, 195.0, 240.0),
        Setting::count("bars", "Bars on each side", 3, 2, 4),
    ],
    build,
};

/// The posts stand at this distance from the middle, the arch leaves them at this height, and the thickness of the iron.
const POST: f64 = 120.0;
const SPRING: f64 = 150.0;
const RAIL: f64 = 5.0;
const BAR: f64 = 3.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, peak, count) = (values.number("length")?, values.number("peak")?, values.count("bars")?);
    let how = if values.choice("curl")? == "as they bend" { Extend::Natural } else { Extend::Round };

    stage.step("Frame", "Two posts, a bottom rail and an arch of round iron, 240 mm wide.");
    let arch = parabola(peak, 0.0);
    for (name, from, to) in [
        ("Left post", at(-POST, 0.0), at(-POST, SPRING)),
        ("Right post", at(POST, 0.0), at(POST, SPRING)),
        ("Bottom rail", at(-POST, 18.0), at(POST, 18.0)),
    ] {
        let body = rod(&mut stage.shapes, from, to, RAIL)?;
        stage.show(name, Look::Black, body)?;
    }
    let body = iron(&mut stage.shapes, &arch, RAIL)?;
    stage.show("Arch", Look::Black, body)?;
    let knobs = [-POST, POST].map(|x| sphere(&mut stage.shapes, at(x, SPRING), 9.0));
    let knobs = knobs.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Post knobs", Look::Brass, together(&knobs)?)?;

    stage.step("Stubs and bends", "The same stub of 40 mm for every bar, and four short bends for the scrolls.");
    let mut places = vec![0.0];
    for number in 0..count {
        let x = 60.0 + 44.0 * f64::from(number) / f64::from(count - 1);
        places.extend([-x, x]);
    }
    let stubs = places.iter().map(|x| line(at(*x, 18.0), at(*x, 58.0))).collect::<Result<Vec<_>>>()?;
    // Two bends at each side of the middle bar: one rooted in the bottom rail, one welded to the bar higher up.
    let bends = [(1.0, 0.0), (-1.0, 0.0), (1.0, 88.0), (-1.0, 88.0)].map(|(side, up)| bend(side, up));
    for (number, stub) in stubs.iter().enumerate() {
        let body = rod(&mut stage.shapes, stub.start_point(), stub.end_point(), BAR)?;
        stage.show(format!("Stub {}", number + 1), Look::Black, body)?;
    }
    for (number, curve) in bends.iter().enumerate() {
        let body = iron(&mut stage.shapes, curve, BAR)?;
        stage.show(format!("Bend {}", number + 1), Look::Black, body)?;
    }

    let collars =
        [27.0, 112.0].map(|z| torus(&mut stage.shapes, &Axis { origin: at(0.0, z), direction: Vec3::Z }, 12.5, 2.5));
    let collars = collars.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Collars", Look::Brass, together(&collars)?)?;

    stage.step("Bars up to the arch", "Each stub goes straight on until it meets the underside of the arch.");
    // The underside of the arch as a surface: its curve, lowered by the radius of the rail, and drawn out front to back.
    let under = under_side(peak)?;
    let area = Area::whole(under.clone());
    let mut tops = Vec::new();
    for (number, (stub, x)) in stubs.iter().zip(&places).enumerate() {
        let whole = stub.extended_until(true, 300.0, Extend::Straight, &area)?;
        let added = Segment { start: stub.end, ..whole };
        let t = (x + POST) / (2.0 * POST);
        let expected = SPRING + 4.0 * (peak - SPRING) * t * (1.0 - t) - RAIL;
        if number % 2 == 0 {
            stage.proof(format!("Bar {}: height under the arch", number + 1), added.end_point().z, "mm", expected);
        }
        let body = rod(&mut stage.shapes, added.start_point(), added.end_point(), BAR)?;
        tops.push(body);
    }
    stage.show("Added to the bars", Look::Red, together(&tops)?)?;
    let shown = iron(&mut stage.shapes, &parabola(peak, -RAIL), 1.0)?;
    stage.tool("Underside of the arch", shown)?;

    stage.step(
        "Scrolls",
        format!(
            "Each bend goes on for {length} mm: on the circle that it has at its end, or as the curve itself bends."
        ),
    );
    let (mut curls, mut beads) = (Vec::new(), Vec::new());
    for (number, curve) in bends.iter().enumerate() {
        let added = curve.extension(true, length, how)?;
        if number == 0 {
            stage.proof("Length of a curl", added.length(), "mm", length);
            if let Curve::Circle { radius, .. } = &added.curve {
                // Two thirds of the height of the curve's third point over its last edge, over that edge squared.
                let Curve::Spline(spline) = &curve.curve else { return Err(Error::broken("a bend is a spline")) };
                let p = &spline.points;
                let edge = p[3] - p[2];
                let bend = 2.0 / 3.0 * edge.cross(p[2] - p[1]).length() / edge.length().powi(3);
                stage.proof("Radius of a curl", *radius, "mm", 1.0 / bend);
            }
        }
        beads.push(sphere(&mut stage.shapes, added.end_point(), BAR * 1.5)?);
        curls.push(iron(&mut stage.shapes, &added, BAR)?);
    }
    stage.show("Added curls", Look::Red, together(&curls)?)?;
    stage.show("Beads on the ends", Look::Brass, together(&beads)?)?;
    Ok(())
}

/// A point of the gate, which stands upright and looks to the front.
fn at(x: f64, z: f64) -> Vec3 {
    Vec3::new(x, 0.0, z)
}

/// A curve from its points, from parameter 0 to 1.
fn bezier(points: Vec<Vec3>) -> Segment {
    let degree = points.len() - 1;
    let mut knots = vec![0.0; degree + 1];
    knots.extend(vec![1.0; degree + 1]);
    let spline = Spline { degree, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// The arch: a parabola from post to post with its highest point at `peak`, moved up by `shift`.
fn parabola(peak: f64, shift: f64) -> Segment {
    let top = 2.0 * peak - SPRING;
    bezier(vec![at(-POST, SPRING + shift), at(0.0, top + shift), at(POST, SPRING + shift)])
}

/// The surface below the arch at which the bars end.
fn under_side(peak: f64) -> Result<Surface> {
    let Curve::Spline(curve) = parabola(peak, -RAIL).curve else { return Err(Error::broken("the arch is a spline")) };
    let front = curve.moved(&echoes_kernel::Matrix { origin: Vec3::Y * -20.0, ..Matrix::IDENTITY });
    Ok(Surface::Spline(Arc::new(SplineSurface::extruded(&front, Vec3::Y * 40.0))))
}

/// A short bend beside the middle bar, on the right (`side` 1) or left, as far `up` as asked.
fn bend(side: f64, up: f64) -> Segment {
    let points = [(6.5, 18.0), (6.5, 68.0), (20.0, 90.0), (32.0, 80.0)];
    bezier(points.iter().map(|&(x, z)| at(side * x, z + up)).collect())
}

/// Round iron along a curve.
fn iron(shapes: &mut Shapes, path: &Segment, radius: f64) -> Result<Body> {
    let wire = Pipe {
        path: std::slice::from_ref(path),
        section: PipeSection::Round,
        size: 2.0 * radius,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    pipe(shapes, &wire)
}
