// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cam with a comb that shows how much its outline bends at every place.

use crate::draw::{arc, at, block, circle, line, raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "cam_comb",
    name: "Cam with its comb of bends",
    about: "A cam lifts a flat tappet: a round base circle, two straight flanks and a narrow round nose. Teeth stand \
            square on the outline at equal steps of its length, each as long as the outline bends there: the sharper \
            the bend, the longer the tooth.",
    look_at: "Long teeth at the nose, even ones around the base circle and none on the straight flanks. Turn the cam: \
              the tappet always rests on the highest place, where the outline runs level.",
    variants: &[
        "point, direction, normal, length",
        "bend of a curve and of a surface (curvature, both main directions)",
    ],
    settings: &[
        Setting::angle("turn", "Turn of the camshaft", 40.0, 0.0, 360.0),
        Setting::length("lift", "Lift of the nose", 26.0, 15.0, 30.0),
        Setting::length("nose", "Radius of the nose", 9.0, 7.0, 15.0),
        Setting::count("teeth", "Teeth of the comb", 80, 40, 120),
    ],
    build,
};

/// The radius of the base circle, the thickness of the cam, and the length of a tooth for a bend of 1 per mm.
const BASE: f64 = 40.0;
const THICK: f64 = 22.0;
const COMB: f64 = 270.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, lift) = (values.angle("turn")?, values.number("lift")?);
    let nose = values.number("nose")?;
    // The drawing stands upright: x stays, y becomes the height.
    let face = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let upright = |p: Vec3, front: f64| Vec3::new(p.x, -front, p.y);

    stage.step("Outline", "The base circle, the nose circle and the two straight lines that touch both.");
    let far = BASE + lift - nose;
    let centre = at(turn.cos(), turn.sin()) * far;
    // The angle, from the way to the nose, at which the flanks touch both circles.
    let half = ((BASE - nose) / far).acos();
    let on = |middle: Vec3, radius: f64, angle: f64| middle + at(angle.cos(), angle.sin()) * radius;
    let pieces = [
        arc(Vec3::ZERO, BASE, turn + half, turn - half + TAU),
        line(on(Vec3::ZERO, BASE, turn - half), on(centre, nose, turn - half))?,
        arc(centre, nose, turn - half, turn + half),
        line(on(centre, nose, turn + half), on(Vec3::ZERO, BASE, turn + half))?,
    ];
    let lengths: Vec<f64> = pieces
        .iter()
        .map(|piece| match piece.curve {
            Curve::Circle { radius, .. } => radius * (piece.end - piece.start),
            _ => piece.end - piece.start,
        })
        .collect();
    let length: f64 = lengths.iter().sum();
    let flank = (far * far - (BASE - nose).powi(2)).sqrt();
    stage.proof("Length of the outline", length, "mm", 2.0 * flank + BASE * (TAU - 2.0 * half) + nose * 2.0 * half);

    stage.step("Cam", "The outline pushed out to 22 mm, with a hole for the shaft.");
    let border = (0..).zip(pieces.iter().cloned()).collect();
    let body = raise(&mut stage.shapes, &face, &[border, round_hole(Vec3::ZERO, 14.0)], THICK)?;
    stage.show("Cam", Look::Steel, body)?;
    let body = rod(&mut stage.shapes, upright(Vec3::ZERO, -30.0), upright(Vec3::ZERO, THICK + 12.0), 14.0)?;
    stage.show("Camshaft", Look::Brass, body)?;
    let ring = [circle(Vec3::ZERO, 24.0), round_hole(Vec3::ZERO, 14.0)];
    let body = raise(&mut stage.shapes, &Frame { origin: Vec3::Y * 26.0, ..face }, &ring, 16.0)?;
    stage.show("Bearing", Look::Grey, body)?;

    stage.step("Comb", "At equal steps of length a tooth along the normal, as long as the bend there.");
    let count = values.count("teeth")?;
    let mut teeth = Vec::new();
    for k in 0..count {
        // Half a step on, so that no tooth stands where one piece ends and the next begins.
        let mut left = length * (f64::from(k) + 0.5) / f64::from(count);
        let mut number = 0;
        while left > lengths[number] && number + 1 < pieces.len() {
            left -= lengths[number];
            number += 1;
        }
        let piece: &Segment = &pieces[number];
        let bend = piece.curve.bend(piece.at_length(left)?)?;
        // To the right of the way around the cam, which is outwards. The lines run towards their ends, too.
        let out = at(bend.tangent.y, -bend.tangent.x);
        let tip = bend.point + out * (COMB * bend.curvature);
        if bend.curvature > 0.0 {
            teeth.push(rod(&mut stage.shapes, upright(bend.point, THICK + 1.0), upright(tip, THICK + 1.0), 0.9)?);
        }
    }
    stage.mark("Teeth of the comb", together(&teeth)?)?;
    let tips = [
        arc(Vec3::ZERO, BASE + COMB / BASE, turn + half, turn - half + TAU),
        arc(centre, nose + COMB / nose, turn - half, turn + half),
    ];
    let tips = tips.map(|piece| match piece.curve {
        Curve::Circle { frame, radius } => {
            let origin = upright(frame.origin, THICK + 1.0);
            Segment { curve: Curve::Circle { frame: Frame { origin, ..face }, radius }, ..piece }
        }
        _ => piece,
    });
    let body = wires(&mut stage.shapes, &tips, 2.0)?;
    stage.mark("Tips of the comb", body)?;

    stage.step("Tappet", "A flat tappet in a guide. It rests where the outline is highest and runs level.");
    // The highest place of each piece is the one nearest to a place very far up.
    let above = Vec3::Y * 1.0e7;
    let highest = |piece: &Segment| piece.curve.point(piece.nearest(above));
    let number = (0..pieces.len()).max_by(|&a, &b| highest(&pieces[a]).y.total_cmp(&highest(&pieces[b]).y));
    let piece = &pieces[number.ok_or_else(|| Error::broken("a cam without an outline"))?];
    let top = piece.curve.bend(piece.nearest(above))?;
    let y = top.point.y;
    let formula = (far * turn.sin() + nose).max(BASE);
    stage.proof("Height of the tappet above the shaft", y, "mm", formula);
    stage.proof("The outline is level where the tappet rests", top.tangent.x.abs(), "", 1.0);
    let middle = upright(Vec3::ZERO, THICK / 2.0);
    // The face is a bar no thicker than the cam, so that the comb stands in front of it.
    let bar = block(&mut stage.shapes, Vec3::new(-44.0, -THICK, y), Vec3::new(44.0, 0.0, y + 12.0))?;
    stage.show("Tappet face", Look::Red, bar)?;
    let body = rod(&mut stage.shapes, middle + Vec3::Z * (y + 12.0), middle + Vec3::Z * (y + 80.0), 9.0)?;
    stage.show("Tappet stem", Look::Aluminium, body)?;
    let guide = [circle(Vec3::ZERO, 20.0), round_hole(Vec3::ZERO, 9.0)];
    let plane = Frame { origin: middle + Vec3::Z * (BASE + lift + 36.0), ..Frame::WORLD };
    let body = raise(&mut stage.shapes, &plane, &guide, 20.0)?;
    stage.show("Guide", Look::Grey, body)?;

    stage.step("Proof", "The bend of the nose again, from the circle through three places close together.");
    let tip = &pieces[2];
    let near = 1e-3;
    let [a, b, c] = [turn - near, turn, turn + near].map(|t| tip.curve.point(t));
    let through = 2.0 * (b - a).cross(c - a).length() / ((b - a).length() * (c - b).length() * (c - a).length());
    stage.proof("Bend of the nose", tip.curve.bend(turn)?.curvature, "1/mm", through);
    Ok(())
}
