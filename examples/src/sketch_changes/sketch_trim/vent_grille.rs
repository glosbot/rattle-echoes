// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ventilation grille: short strokes reach to the next curve, and a strut is broken where it crosses the others.

use super::{BREAK, EXTEND, curves, distance, on_face, outside};
use crate::draw::{at, circle, line, polygon, raise, rectangle, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::Segment,
    sketch::{
        Drawing,
        edit::{break_up, extend, extend_to},
        shapes::{circle as whole, line as stroke, outline},
        solver::Entity,
    },
};

pub(super) const EXAMPLE: Example = Example {
    key: "vent_grille",
    name: "Ventilation grille with a badge",
    about: "The front of a small fan. Every slat was drawn as one short stroke and then extended to the next curve in \
            its way, the frame or the round badge. One slat stops at a chosen point, where its lever sits. A strut was \
            drawn right across and broken at every crossing; only its pieces between badge and frame are kept.",
    look_at: "The orange lines are the short strokes and the pieces of the strut that were thrown away; the yellow \
              lines are what extending added. Make the badge larger: the slats find it by themselves.",
    variants: &[EXTEND, BREAK],
    settings: &[
        Setting::count("slats", "Slats", 7, 4, 10),
        Setting::length("badge", "Radius of the badge", 20.0, 12.0, 25.0),
        Setting::length("wide", "Width of the opening", 120.0, 100.0, 140.0),
        Setting::length("lever", "Distance of the lever from the frame", 14.0, 10.0, 18.0),
    ],
    build,
};

/// Height of the opening, width of the frame and of a slat.
const HIGH: f64 = 80.0;
const FRAME: f64 = 10.0;
const SLAT: f64 = 3.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slats, badge) = (values.count("slats")?, values.number("badge")?);
    let (wide, lever) = (values.number("wide")?, values.number("lever")?);
    let (x, y) = (wide / 2.0, HIGH / 2.0);
    let heights: Vec<f64> = (0..slats).map(|k| -y + HIGH * (f64::from(k) + 0.5) / f64::from(slats)).collect();

    stage.step("Draw", "The edge of the opening, the badge, one short stroke for each slat and one long strut.");
    let mut drawing = Drawing::default();
    outline(&mut drawing, &[at(-x, -y), at(x, -y), at(x, y), at(-x, y)], true)?;
    whole(&mut drawing, Vec3::ZERO, badge)?;
    let split = |h: f64| h.abs() < badge - 0.5;
    let mut strokes = Vec::new();
    for &h in &heights {
        let (near, far) = (badge + 2.0, badge + 6.0);
        let spans: &[(f64, f64)] = if split(h) { &[(-far, -near), (near, far)] } else { &[(-6.0, 6.0)] };
        for &(from, to) in spans {
            strokes.push((stroke(&mut drawing, at(from, h), at(to, h))?, from, to, h));
        }
    }
    let strut = stroke(&mut drawing, at(0.0, -y - 6.0), at(0.0, y + 6.0))?;
    let raw = drawing.clone();

    stage.step("Extend the strokes", "Both ends of every stroke go on to the next curve: the frame or the badge.");
    // The slat that carries the lever is the one on the right that lies nearest to the middle.
    let with_lever = strokes.iter().filter(|s| s.1 > 0.0).min_by(|a, b| a.3.abs().total_cmp(&b.3.abs()));
    let with_lever = with_lever.map_or(strokes.first().map_or(0, |s| s.0), |s| s.0);
    let knob = strokes.iter().find(|s| s.0 == with_lever).map_or(0.0, |s| s.3);
    for &(curve, from, to, h) in &strokes {
        extend(&mut drawing, curve, at(from, h))?;
        if curve == with_lever {
            extend_to(&mut drawing, curve, at(x - lever, h))?;
        } else {
            extend(&mut drawing, curve, at(to, h))?;
        }
    }
    let extended = drawing.clone();

    stage.step("Break the strut", "The strut is broken wherever it crosses or touches; what hangs over is removed.");
    let pieces = break_up(&mut drawing, strut)?.pieces;
    let mut kept = Vec::new();
    for piece in pieces {
        let segment = drawing.segment(piece)?;
        let middle = segment.curve.point((segment.start + segment.end) / 2.0);
        if middle.length() > badge && middle.y.abs() < y {
            kept.push(segment);
        } else {
            drawing.erase(Entity::Curve(piece as usize), &[])?;
        }
    }

    // What one reads off the sketch: each slat reaches from the badge or the frame to the frame.
    let mut expected = 0.0;
    let mut length = 0.0;
    let mut bars = Vec::new();
    for &(curve, _, _, h) in &strokes {
        let segment = drawing.segment(curve)?;
        length += segment.length();
        let end = if split(h) { x - (badge * badge - h * h).sqrt() } else { wide };
        expected += if curve == with_lever { end - lever } else { end };
        bars.push(segment);
    }
    stage.proof("Length of all slats together", length, "mm", expected);

    // The drawing stands upright and faces the front.
    let wall = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("a wall"))?;
    let depth = |d: f64| Frame { origin: Vec3::new(0.0, -d, 0.0), ..wall };
    stage.step("Slats and strut", "Each line becomes a bar; the strut lies behind the slats.");
    let solid: Vec<_> = bars.iter().map(|s| bar(&mut stage.shapes, &depth(3.0), s, 3.0)).collect::<Result<_>>()?;
    stage.show("Slats", Look::Aluminium, together(&solid)?)?;
    let solid: Vec<_> = kept.iter().map(|s| bar(&mut stage.shapes, &depth(0.0), s, 2.9)).collect::<Result<_>>()?;
    stage.show("Strut", Look::Grey, together(&solid)?)?;

    stage.step("Frame, badge and lever", "The frame and the badge close the ends of the bars.");
    let edge = at(x + FRAME, y + FRAME);
    let ring = [rounded_rectangle(-edge, edge, 8.0)?, polygon(&[at(-x, -y), at(-x, y), at(x, y), at(x, -y)])?];
    let frame = raise(&mut stage.shapes, &depth(0.0), &ring, 9.0)?;
    stage.show("Frame", Look::Black, frame)?;
    let disc = raise(&mut stage.shapes, &depth(6.05), &[circle(Vec3::ZERO, badge - 0.1)], 4.0)?;
    stage.show("Badge", Look::Blue, disc)?;
    let grip = raise(&mut stage.shapes, &depth(6.05), &[circle(at(x - lever, knob), 3.5)], 8.0)?;
    stage.show("Lever", Look::Red, grip)?;
    let empty = rectangle(at(-x, -y), at(x, y))?;
    let window = raise(&mut stage.shapes, &depth(-3.0), &[empty], 1.0)?;
    stage.before("Open window", window)?;

    let gone = outside(&curves(&extended)?, &curves(&drawing)?);
    let short: Vec<Segment> =
        strokes.iter().map(|&(_, from, to, h)| line(at(from, h), at(to, h))).collect::<Result<_>>()?;
    let added: Vec<Segment> = outside(&bars, &curves(&raw)?);
    let added = on_face(&mut stage.shapes, &depth(6.0), 0.02, &added, 0.9)?;
    stage.show("Added by extending", Look::Yellow, added)?;
    let strokes_drawn = on_face(&mut stage.shapes, &depth(6.0), 0.02, &short, 1.3)?;
    stage.mark("Short strokes as drawn", strokes_drawn)?;
    let over = |s: &Segment| distance(s, Vec3::ZERO) >= badge - 0.1;
    let (outer, inner): (Vec<Segment>, Vec<Segment>) = gone.into_iter().partition(over);
    for (name, pieces, height) in
        [("Strut pieces on the frame", outer, 9.0), ("Strut piece on the badge", inner, 10.05)]
    {
        if !pieces.is_empty() {
            let marks = on_face(&mut stage.shapes, &depth(height), 0.05, &pieces, 1.3)?;
            stage.mark(name, marks)?;
        }
    }
    Ok(())
}

/// A flat bar along a line of the sketch, a little short of its ends so that it does not run into what closes it.
fn bar(shapes: &mut echoes_kernel::Shapes, place: &Frame, piece: &Segment, thick: f64) -> Result<echoes_kernel::Body> {
    let (a, b) = (piece.start_point(), piece.end_point());
    let along = (b - a).unit().ok_or_else(|| Error::broken("a bar without length"))?;
    let side = at(-along.y, along.x) * (SLAT / 2.0);
    let (a, b) = (a + along * 0.25, b - along * 0.25);
    raise(shapes, place, &[polygon(&[a - side, b - side, b + side, a + side])?], thick)
}
