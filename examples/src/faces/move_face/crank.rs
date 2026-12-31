// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bell crank whose slot and pin eye are moved as whole sets of faces.

use super::paint;
use crate::draw::{arc, at, border, circle, level, raise, rod};
use crate::faces::history::pick::{Seen, chosen};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut,
    edge::{Radius, Rounding, fillet},
    face::move_face,
    join, measure, topology, turn,
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "crank",
    name: "Bell crank with a moved slot and eye",
    about: "A bell crank carries a push from one rod to another. To change how far it moves, the slot in one arm is \
            shifted and turned, and the eye with its boss on the other arm is shifted, without drawing the crank again.",
    look_at: "Left the crank as it was, right the changed one. In red are the faces that were moved: the four walls of \
              the slot and the three faces of the eye. The metal around them closes up by itself.",
    variants: &["faces shifted or turned, neighbours follow"],
    settings: &[
        Setting::length("slide", "Slot shifted along its arm by", 9.0, -8.0, 12.0),
        Setting::angle("swing", "Slot turned by", 18.0, -20.0, 20.0),
        Setting::length("eye", "Eye shifted along its arm by", -14.0, -16.0, 5.0),
    ],
    build,
};

const THICK: f64 = 10.0;
/// The middle of the slot, half its length, its half width, and the middle of the eye.
const SLOT: f64 = 62.0;
const REACH: f64 = 15.0;
const NARROW: f64 = 5.0;
const EYE: f64 = 66.0;

/// The crank with the slot around (`slot`, 0), turned by `swing`, and the eye at (0, `eye`).
fn crank(shapes: &mut Shapes, slot: f64, swing: f64, eye: f64) -> Result<Body> {
    // One outline for both arms, with tangent arcs at all corners
    let line = |a: (f64, f64), b: (f64, f64)| crate::draw::line(at(a.0, a.1), at(b.0, b.1));
    let turn = |x: f64, y: f64, from: f64, to: f64| arc(at(x, y), 14.0, from * FRAC_PI_2, to * FRAC_PI_2);
    let outline = border([
        turn(-1.0, -1.0, 2.0, 3.0),
        line((-1.0, -15.0), (91.0, -15.0))?,
        turn(91.0, -1.0, 3.0, 4.0),
        line((105.0, -1.0), (105.0, 1.0))?,
        turn(91.0, 1.0, 0.0, 1.0),
        line((91.0, 15.0), (29.0, 15.0))?,
        turn(29.0, 29.0, 3.0, 2.0),
        line((15.0, 29.0), (15.0, 72.0))?,
        turn(1.0, 72.0, 0.0, 1.0),
        line((1.0, 86.0), (-1.0, 86.0))?,
        turn(-1.0, 72.0, 1.0, 2.0),
        line((-15.0, 72.0), (-15.0, -1.0))?,
    ]);
    let flat = raise(shapes, &level(0.0), &[outline], THICK)?;
    let own = topology(shapes, &flat)?;
    let around = |edge: &echoes_kernel::Edge| {
        (edge.curve.start_point().z - THICK).abs() < 1e-6 && (edge.curve.end_point().z - THICK).abs() < 1e-6
    };
    let edges = (0..).zip(&own.edges).filter(|(_, edge)| around(edge)).map(|(number, _)| number).collect();
    let soft = fillet(shapes, &flat, &own, &[Rounding { edges, radius: Radius::Constant(2.0), smooth: false }], true)?;
    let pivot = raise(shapes, &level(THICK - 1.0), &[circle(Vec3::ZERO, 11.0)], 7.0)?;
    let boss = raise(shapes, &level(THICK - 1.0), &[circle(at(0.0, eye), 10.0)], 5.0)?;
    let whole = join(shapes, &[&soft, &pivot, &boss])?;
    // Two sides and two half circles. A rounded rectangle would leave a straight piece at each end.
    let groove = border([
        line((-REACH, -NARROW), (REACH, -NARROW))?,
        arc(at(REACH, 0.0), NARROW, -FRAC_PI_2, FRAC_PI_2),
        line((REACH, NARROW), (-REACH, NARROW))?,
        arc(at(-REACH, 0.0), NARROW, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ]);
    let place = echoes_kernel::Frame {
        origin: Vec3::new(slot, 0.0, -2.0),
        x: Vec3::new(swing.cos(), swing.sin(), 0.0),
        y: Vec3::new(-swing.sin(), swing.cos(), 0.0),
        z: Vec3::Z,
    };
    let groove = raise(shapes, &place, &[groove], THICK + 8.0)?;
    let pin = rod(shapes, Vec3::Z * -2.0, Vec3::Z * 25.0, 6.0)?;
    let bore = rod(shapes, Vec3::new(0.0, eye, -2.0), Vec3::new(0.0, eye, 25.0), 5.0)?;
    cut(shapes, &whole, &[&groove, &pin, &bore])
}

/// The walls of the slot around (`slot`, 0): upright faces close to its middle line.
fn in_slot(face: &Seen, slot: f64, swing: f64) -> bool {
    let from = face.centre - Vec3::new(slot, 0.0, 0.0);
    let along = from.x * swing.cos() + from.y * swing.sin();
    let beside = from.y * swing.cos() - from.x * swing.sin();
    face.out.z.abs() < 0.5 && along.abs() < REACH + NARROW + 0.5 && beside.abs() < NARROW + 0.5
}

/// The boss of the eye, its top and its bore.
fn in_eye(face: &Seen, eye: f64) -> bool {
    (face.centre.x.hypot(face.centre.y - eye)) < 10.5
        && face.centre.z > 1.0
        && (face.is_wall(10.0) || face.is_wall(5.0) || (face.looks(Vec3::Z) && face.centre.z > THICK + 1.0))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slide, swing, shift) = (values.number("slide")?, values.angle("swing")?, values.number("eye")?);

    stage.step("Crank as made", "Two arms of 10 mm plate with a pivot boss, a slot in one and an eye in the other.");
    let old = crank(&mut stage.shapes, SLOT, 0.0, EYE)?;
    let own = topology(&stage.shapes, &old)?;
    let slot = chosen(&stage.shapes, &own, |face| in_slot(face, SLOT, 0.0))?;
    let eye = chosen(&stage.shapes, &own, |face| in_eye(face, EYE))?;

    stage.step(
        "Move the slot",
        format!(
            "Its four walls turn by {} degrees around its middle and go {slide} mm along the arm.",
            values.number("swing")?
        ),
    );
    let spin = turn(&Axis { origin: Vec3::new(SLOT, 0.0, 0.0), direction: Vec3::Z }, swing)?;
    let go = Matrix { origin: spin.origin + Vec3::X * slide, ..spin };
    let halfway = move_face(&mut stage.shapes, &old, &own, &slot, &go)?;

    stage.step("Move the eye", format!("The boss, its top and its bore go {shift} mm along the other arm."));
    let own = topology(&stage.shapes, &halfway)?;
    let eye_now = chosen(&stage.shapes, &own, |face| in_eye(face, EYE))?;
    let go = Matrix { origin: Vec3::Y * shift, ..Matrix::IDENTITY };
    let new = move_face(&mut stage.shapes, &halfway, &own, &eye_now, &go)?;

    stage.step("Side by side", "The crank before on the left, after on the right; the moved faces in red.");
    let left = Vec3::X * -150.0;
    let looks = [Look::Red, Look::Aluminium];
    paint(stage, "Before", &old, &[&slot[..], &eye].concat(), looks, left)?;
    let own = topology(&stage.shapes, &new)?;
    let mut now = chosen(&stage.shapes, &own, |face| in_slot(face, SLOT + slide, swing))?;
    now.extend(chosen(&stage.shapes, &own, |face| in_eye(face, EYE + shift))?);
    paint(stage, "After", &new, &now, looks, Vec3::ZERO)?;

    let end = Vec3::new(SLOT + slide + REACH * swing.cos(), REACH * swing.sin(), 0.0);
    let old_end = Vec3::new(SLOT + REACH, 0.0, 0.0);
    for (name, pin, eye, by) in [("before", old_end, EYE, left), ("after", end, EYE + shift, Vec3::ZERO)] {
        for (what, place, radius) in
            [("Pivot pin", Vec3::ZERO, 5.8), ("Slot pin", pin, 4.8), ("Eye pin", at(0.0, eye), 4.8)]
        {
            let shank = rod(&mut stage.shapes, place + by - Vec3::Z * 12.0, place + by + Vec3::Z * 22.0, radius)?;
            let head = rod(&mut stage.shapes, place + by + Vec3::Z * 21.0, place + by + Vec3::Z * 25.0, radius + 2.5)?;
            let body = join(&stage.shapes, &[&shank, &head])?;
            stage.show(format!("{what} {name}"), Look::Steel, body)?;
        }
    }

    let [was, is] = [&old, &new].map(|body| measure(&stage.shapes, body).map(|sizes| sizes.volume));
    // Nothing but places changed: the slot and the eye keep their sizes, and the plate around them its thickness
    stage.proof("Volume after moving, against the volume before", is?, "mm³", was?);
    Ok(())
}
