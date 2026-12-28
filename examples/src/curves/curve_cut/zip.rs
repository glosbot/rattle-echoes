// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A zip half closed: one line in the middle below the slider and two curves above it, cut into ranges for the teeth.

use crate::draw::{block, polygon, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    solid::{Stand, Sweep, Ways, sweep_by},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "zip",
    name: "Zip, half closed",
    about: "Below the slider the two sides of a zip lie on one line; above it each side follows its own curve. The \
            operation cuts that middle line off at the slider, and finds places at even lengths on all curves, where \
            the teeth sit. The two sides are half a step apart, so that their teeth mesh.",
    look_at: "Follow the brass teeth and the copper teeth: apart on the open side of the slider, in turn \
              on the closed side. Pull the slider along, open the end wider, or make the teeth finer.",
    variants: &["at places along it, a range, turned around, begun elsewhere"],
    settings: &[
        Setting::factor("closed", "How far the zip is closed", 0.5, 0.2, 0.7),
        Setting::length("spread", "How wide the open end stands apart, on each side", 45.0, 20.0, 60.0),
        Setting::length("pitch", "From one tooth to the next on one side", 10.0, 8.0, 14.0),
    ],
    build,
};

/// The ends of the zip.
const LOW: f64 = -150.0;
const HIGH: f64 = 150.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (closed, spread, pitch) = (values.number("closed")?, values.number("spread")?, values.number("pitch")?);
    let slider = LOW + (HIGH - LOW) * closed;

    stage.step("Middle line", "A straight line from one end of the zip to the other, 300 mm long.");
    let middle = bezier(vec![Vec3::new(LOW, 0.0, 0.0), Vec3::new(HIGH, 0.0, 0.0)]);
    let line = crate::draw::wires(&mut stage.shapes, [&middle], 0.8)?;
    stage.tool("Middle line", line)?;

    stage.step("Closed part", "The range of the middle line from the lower end up to the slider is cut out of it.");
    let together_part = middle.cut(middle.start, middle.at_length(slider - LOW)?)?;
    stage.proof("Length of the closed part", together_part.length(), "mm", slider - LOW);

    stage.step("Open part", "From the slider each side bends away to its own side, mirrored.");
    let room = HIGH - slider;
    let side = |sign: f64| {
        let points = [(0.0, 0.0), (0.35, 0.0), (0.55, 0.9), (1.0, 1.0)];
        bezier(points.map(|(x, y)| Vec3::new(slider + room * x, sign * spread * y, 0.0)).to_vec())
    };
    let open = [side(1.0), side(-1.0)];
    for (number, name) in ["One side", "Other side"].into_iter().enumerate() {
        let sign = if number == 0 { 1.0 } else { -1.0 };
        let cloth = [&together_part, &open[number]].map(|path| tape(&mut stage.shapes, path, sign));
        let cloth = cloth.into_iter().collect::<Result<Vec<_>>>()?;
        stage.show(format!("{name}: cloth"), Look::Blue, together(&cloth)?)?;
    }

    stage.step("Teeth", format!("Every {pitch} mm along each side a tooth; the other side is half a step further on."));
    let below = slider - LOW;
    for (number, (name, look)) in [("One side", Look::Brass), ("Other side", Look::Copper)].into_iter().enumerate() {
        let whole = below + open[number].length();
        let mut teeth = Vec::new();
        let mut far = pitch * 0.25 + pitch * 0.5 * number as f64;
        while far < whole - pitch * 0.5 {
            // Before the slider the place is on the middle line, behind it on the side's own curve.
            let (path, along) = if far < below { (&together_part, far) } else { (&open[number], far - below) };
            // No tooth where the slider sits.
            if (far - below).abs() > 16.0 {
                let sign = if number == 0 { 1.0 } else { -1.0 };
                teeth.push(tooth(&mut stage.shapes, path, path.at_length(along)?, sign, pitch)?);
            }
            far += pitch;
        }
        stage.note(format!("{name}: teeth"), teeth.len() as f64, "");
        stage.show(format!("{name}: teeth"), look, together(&teeth)?)?;
    }

    stage.step("Slider and stops", "The slider sits where the range ends, and a stop holds each end.");
    let outline = rounded_rectangle(Vec3::new(slider - 13.0, -11.0, 0.0), Vec3::new(slider + 13.0, 11.0, 0.0), 6.0)?;
    let body = raise(&mut stage.shapes, &Frame { origin: Vec3::Z * 5.0, ..Frame::WORLD }, &[outline], 5.0)?;
    stage.show("Slider", Look::Steel, body)?;
    let knob = rod(&mut stage.shapes, Vec3::new(slider - 4.0, 0.0, 10.0), Vec3::new(slider - 4.0, 0.0, 13.0), 4.0)?;
    stage.show("Slider pin", Look::Steel, knob)?;
    let tab = polygon(&[
        Vec3::new(slider - 48.0, -6.0, 0.0),
        Vec3::new(slider - 4.0, -3.0, 0.0),
        Vec3::new(slider - 4.0, 3.0, 0.0),
        Vec3::new(slider - 48.0, 6.0, 0.0),
    ])?;
    let body = raise(&mut stage.shapes, &Frame { origin: Vec3::Z * 13.0, ..Frame::WORLD }, &[tab], 2.5)?;
    stage.show("Pull tab", Look::Steel, body)?;
    let stop = block(&mut stage.shapes, Vec3::new(LOW - 6.0, -5.0, 1.5), Vec3::new(LOW - 0.5, 5.0, 6.0))?;
    stage.show("Lower stop", Look::Steel, stop)?;
    Ok(())
}

/// A curve from its points, from parameter 0 to 1.
fn bezier(points: Vec<Vec3>) -> Segment {
    let degree = points.len() - 1;
    let mut knots = vec![0.0; degree + 1];
    knots.extend(vec![1.0; degree + 1]);
    let spline = Spline { degree, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// One tooth, across the line at a parameter: it reaches a little over to the other side.
fn tooth(shapes: &mut Shapes, path: &Segment, t: f64, side: f64, pitch: f64) -> Result<Body> {
    let way = path.curve.tangent(t).ok_or_else(|| Error::broken("no direction"))?;
    let across = Vec3::Z.cross(way) * side;
    let point = path.curve.point(t);
    let (long, inner, outer) = (way * (pitch * 0.21), across * -3.5, across * 6.0);
    let corners = [point + inner - long, point + outer - long, point + outer + long, point + inner + long];
    let mut corners = corners.to_vec();
    if side > 0.0 {
        corners.reverse();
    }
    let outline = polygon(&corners)?;
    raise(shapes, &Frame { origin: Vec3::Z * 1.5, ..Frame::WORLD }, &[outline], 3.0)
}

/// The woven strip that carries the teeth, beside the line.
fn tape(shapes: &mut Shapes, path: &Segment, side: f64) -> Result<Body> {
    let way = path.curve.tangent(path.start).ok_or_else(|| Error::broken("no direction"))?;
    let across = Vec3::Z.cross(way);
    let place = Frame::new(path.start_point(), way, across).ok_or_else(|| Error::broken("no plane across"))?;
    let up = place.y.z.signum();
    let flat = |x: f64, y: f64| Vec3::new(x * side, y * up, 0.0);
    let mut corners = [flat(0.1, 0.0), flat(20.0, 0.0), flat(20.0, 1.5), flat(0.1, 1.5)];
    if up * side < 0.0 {
        corners.reverse();
    }
    let borders = [polygon(&corners)?];
    let sweep = Sweep {
        place,
        borders: &borders,
        path: std::slice::from_ref(path),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    sweep_by(shapes, &sweep, &Ways { stand: Stand::Upright(Vec3::Z), ..Ways::default() })
}
