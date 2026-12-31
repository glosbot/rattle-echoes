// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A remote control: the rim of its upper face is rounded so that the bend grows from nothing, without a jump.

use super::{corner, edges, same};
use crate::draw::{at, border, level, raise, rod, rounded_rectangle, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3,
    curve::Segment,
    cut,
    edge::{Radius, Rounding, fillet},
    intersect, measure, moved, topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "remote",
    name: "Remote control with a smooth rim",
    about: "Two cases of a remote control. The rim of the upper face, straight lines and arcs that go on into each \
            other, is rounded on both. On the left one the rounding has the same bend as its neighbours where it meets \
            them: light runs over it without a sharp line. On the right one it is the ordinary arc of a circle, whose \
            bend begins all at once.",
    look_at: "Look at the two combs in front: each shows the cross-section of the rim, much enlarged, with a hair for \
              how much it bends at each place. On the ordinary one all hairs are equally long and stop suddenly. On the \
              smooth one they grow from nothing to one top in the middle and shrink to nothing again.",
    variants: &["same bend as the neighbours (G2)"],
    settings: &[
        Setting::length("radius", "Radius of the rounding", 5.0, 2.0, 6.5),
        Setting::length("corner", "Radius of the corners in the outline", 16.0, 8.0, 22.0),
        Setting::length("height", "Height of the case", 16.0, 12.0, 22.0),
    ],
    build,
};

/// Width and length of a case, and how far the two stand from the middle.
const WIDE: f64 = 48.0;
const LONG: f64 = 170.0;
const APART: f64 = 37.0;

/// What the smooth rounding takes from a square edge: the area of the cross-section and how far its middle lies from
/// both faces. The curve has, along one face, the points 1, 1 - a, 1 - 2a, 0, 0, 0 of a Bezier curve of degree 5 (in
/// radii), and along the other the same from its other end, with a = 42 / (81 + sqrt(1024 + 1512 cot² 45)).
fn smooth_corner(radius: f64) -> (f64, f64) {
    let a = 42.0 / (81.0 + 2536f64.sqrt());
    let points = [1.0, 1.0 - a, 1.0 - 2.0 * a, 0.0, 0.0, 0.0];
    let times = [1.0, 5.0, 10.0, 10.0, 5.0, 1.0];
    let f =
        |t: f64| (0..6).map(|i| times[i] * points[i] * t.powi(i as i32) * (1.0 - t).powi(5 - i as i32)).sum::<f64>();
    // Simpson's rule over t: the area between the curve and one face, and its moment about the other face
    let steps = 400;
    let (mut area, mut moment) = (0.0, 0.0);
    for k in 0..=steps {
        let t = f64::from(k) / f64::from(steps);
        let slope = (f((t - 1e-6).max(0.0)) - f((t + 1e-6).min(1.0))) / ((t + 1e-6).min(1.0) - (t - 1e-6).max(0.0));
        let weight = if k == 0 || k == steps { 1.0 } else { f64::from(2 + 2 * (k % 2)) };
        let part = weight / (3.0 * f64::from(steps)) * slope * f(1.0 - t);
        area += part;
        moment += part * f(t);
    }
    (area * radius * radius, moment / area * radius)
}

/// Sinks the buttons into the upper face and returns the case; the buttons are shown as parts of their own.
fn buttons(stage: &mut Stage, body: &Body, height: f64, x: f64, side: &str) -> Result<Body> {
    let mut holes = Vec::new();
    let mut knobs = Vec::new();
    // Power, the large ring and twelve number keys: across, along, radius
    let keys = (0..12).map(|k| (f64::from(k % 3) * 12.0 - 12.0, 12.0 - 13.0 * f64::from(k / 3), 4.5));
    for (across, along, size) in [(-10.0, 68.0, 4.0), (0.0, 43.0, 13.0)].into_iter().chain(keys) {
        let low = Vec3::new(x + across, along, height - 2.0);
        holes.push(rod(&mut stage.shapes, low, low + Vec3::Z * 3.0, size)?);
        knobs.push(rod(&mut stage.shapes, low, low + Vec3::Z * 3.2, size - 0.5)?);
    }
    let body = cut(&stage.shapes, body, &holes.iter().collect::<Vec<_>>())?;
    stage.show(format!("Buttons of the {side} one"), Look::Black, together(&knobs)?)?;
    Ok(body)
}

/// The curve of the rounding where a slice of the long straight side shows it, on the side x > 0.
fn section(stage: &mut Stage, body: &Body, height: f64, radius: f64) -> Result<Segment> {
    let low = Vec3::new(0.0, -1.0, -1.0);
    let slab = crate::draw::block(&mut stage.shapes, low, Vec3::new(WIDE, 0.0, height + 1.0))?;
    let slice = intersect(&stage.shapes, body, &slab)?;
    let faces = topology(&stage.shapes, &slice)?;
    let found = faces.edges.iter().find(|edge| {
        let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
        same(middle.y, 0.0) && middle.z > height - radius && middle.x > WIDE / 2.0 - radius && middle.z < height - 1e-3
    });
    let found = found.ok_or_else(|| echoes_kernel::Error::broken("no cross-section of the rounding"))?;
    Ok(found.curve.clone())
}

/// The place, the direction out of the body and the bend at a share of the way along the cross-section.
fn bend(curve: &Segment, share: f64) -> (Vec3, Vec3, f64) {
    let [p, one, two] = curve.curve.derivatives(curve.start + (curve.end - curve.start) * share);
    let speed = one.length();
    // In the plane y = 0 the normal out of the rounded corner points up and outwards
    let out = Vec3::new(one.z, 0.0, -one.x) / speed;
    let out = if out.x + out.z < 0.0 { -out } else { out };
    (p, out, one.cross(two).length() / speed.powi(3))
}

/// The cross-section much enlarged, with its comb of bends, standing in front of a case.
fn comb(stage: &mut Stage, curve: &Segment, height: f64, radius: f64, x: f64, name: &str) -> Result<()> {
    let times = 36.0 / radius;
    // The corner of the two faces goes to this place
    let corner = Vec3::new(WIDE / 2.0, 0.0, height);
    let to = Vec3::new(x + 14.0, -LONG / 2.0 - 55.0, 40.0);
    let large = |p: Vec3| to + (p - corner) * times;
    let mut tips = Vec::new();
    let downward = bend(curve, 0.0).0.z > bend(curve, 1.0).0.z;
    let mut hairs = Vec::new();
    for step in 0..=24 {
        let share = f64::from(step) / 24.0;
        let (p, out, much) = bend(curve, if downward { share } else { 1.0 - share });
        let start = large(p);
        // A hair as long as 20 mm for the bend of a circle with the radius of the rounding
        let tip = start + out * (much * radius * 20.0);
        if (tip - start).length() > 0.4 {
            hairs.push(crate::draw::line(start, tip)?);
        }
        tips.push(tip);
    }
    for pair in tips.windows(2).filter(|pair| (pair[1] - pair[0]).length() > 0.05) {
        hairs.push(crate::draw::line(pair[0], pair[1])?);
    }
    // The profile as one flat band: the two faces and the very curve of the body, and the same 1.4 mm further in. It
    // is drawn in a plane that looks along y, mirrored, so that the outline runs counter-clockwise there.
    let curve = if downward { curve.clone() } else { curve.reversed() };
    let put = |shift: f64| Matrix {
        origin: Vec3::new(times * corner.x - to.x + shift, to.z - times * corner.z - shift, 0.0),
        x: Vec3::X * -times,
        y: Vec3::Z * times,
        z: Vec3::Y * times,
    };
    let moved = |shift: f64| curve.moved(&put(shift)).ok_or_else(|| echoes_kernel::Error::broken("an uneven scale"));
    let (outer, inner) = (moved(0.0)?, moved(1.4)?);
    let [top, side] = [corner - Vec3::X * (1.6 * radius), corner - Vec3::Z * (1.6 * radius)].map(|p| put(0.0).point(p));
    let (deep, down) = (Vec3::X * 1.4, Vec3::Y * -1.4);
    let line = crate::draw::line;
    let outline = border([
        line(top, outer.start_point())?,
        outer.clone(),
        line(outer.end_point(), side)?,
        line(side, side + deep)?,
        line(side + deep, inner.end_point())?,
        inner.reversed(),
        line(inner.start_point(), top + down)?,
        line(top + down, top)?,
    ]);
    let front = Frame { origin: Vec3::Y * to.y, x: -Vec3::X, y: Vec3::Z, z: Vec3::Y };
    let body = raise(&mut stage.shapes, &front, &[outline], 1.4)?;
    stage.show(format!("Cross-section of the {name} one"), Look::Blue, body)?;
    // Wires that cross would make a body that is not sound: each hair is a part of the mark by itself
    let mut all = Vec::new();
    for hair in &hairs {
        all.push(wires(&mut stage.shapes, [hair], 0.5)?);
    }
    stage.mark(format!("Comb of the {name} one"), together(&all)?)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, turn) = (values.number("radius")?, values.number("corner")?);
    let height = values.number("height")?;

    stage.step("Outline", format!("A flat case of 48 x 170 x {height} mm with corners of {turn} mm in its outline."));
    let outline = rounded_rectangle(at(-WIDE / 2.0, -LONG / 2.0), at(WIDE / 2.0, LONG / 2.0), turn)?;
    let sharp = raise(&mut stage.shapes, &level(0.0), &[outline], height)?;
    stage.before("Case with a sharp rim", sharp.clone())?;
    let around = 2.0 * (WIDE - 2.0 * turn) + 2.0 * (LONG - 2.0 * turn);

    let faces = topology(&stage.shapes, &sharp)?;
    let upper = edges(&faces, |p| same(p.z, height));
    for (smooth, x, name) in [(true, -APART, "smooth"), (false, APART, "ordinary")] {
        stage.step(
            format!("The {name} rim"),
            format!(
                "{radius} mm all around the upper face, {}.",
                if smooth { "with the bend of the faces beside it" } else { "as the arc of a circle" }
            ),
        );
        let rounding = Rounding { edges: upper.clone(), radius: Radius::Constant(radius), smooth };
        let soft = fillet(&mut stage.shapes, &sharp, &faces, &[rounding], true)?;
        // By hand: the cross-section goes along the straight sides and, around the corners, the way of its middle
        let (area, middle) = if smooth { smooth_corner(radius) } else { corner(radius) };
        let taken = measure(&stage.shapes, &sharp)?.volume - measure(&stage.shapes, &soft)?.volume;
        let by_hand = area * (around + TAU * (turn - middle));
        stage.proof(format!("Material that the {name} rim takes away"), taken, "mm³", by_hand);
        let curve = section(stage, &soft, height, radius)?;
        let ends = bend(&curve, 0.0).2.max(bend(&curve, 1.0).2);
        stage.note(format!("Bend of the {name} rounding where it meets a flat face"), ends, "1/mm");
        stage.note(format!("Bend of the {name} rounding in its middle"), bend(&curve, 0.5).2, "1/mm");
        let aside = Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY };
        let body = moved(&mut stage.shapes, &soft, &aside)?;
        let body = buttons(stage, &body, height, x, name)?;
        stage.show(format!("The {name} case"), Look::Aluminium, body)?;
        comb(stage, &curve, height, radius, x, name)?;
    }
    Ok(())
}
