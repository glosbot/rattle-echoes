// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pair of pliers: one half is drawn, the other one is its mirror image.

use crate::draw::{arc, at, border, line, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Frame, Matrix, Result, Vec3, curve::Segment, cut, join, measure, mirror, moved, pattern::copies,
    sketch::Border, turn,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "pliers",
    name: "Pliers",
    about: "Both halves of a pair of pliers have the same outline, so only one is drawn. It is mirrored from left to \
            right, which gives the shape of the other. A second mirror, from front to back, moves the thinned joint to \
            the other side, so that the two halves lie into each other. Then both turn about the rivet.",
    look_at: "The yellow half is the one that is drawn. Switch on the image after the first mirror: its joint is thin \
              on the same side, and the two would collide. Open the jaws with the slider.",
    variants: &["bodies", "bodies at a plane"],
    settings: &[
        Setting::angle("open", "Each half turned open by", 7.0, 0.0, 14.0),
        Setting::length("thick", "Thickness", 11.0, 8.0, 16.0),
        Setting::length("rivet", "Diameter of the rivet", 11.0, 8.0, 14.0),
    ],
    build,
};

/// The radius of the round joint in which the two halves overlap.
const JOINT: f64 = 19.0;

/// A plane for outlines that faces the front, `front` millimetres behind the middle. Bodies grow to the front.
fn upright(front: f64) -> Frame {
    Frame { origin: Vec3::Y * front, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// A round piece from one point of the outline to the next, which bulges by `sag` to the right of the way, that is
/// outwards. A negative `sag` hollows the outline.
fn bow(from: (f64, f64), to: (f64, f64), sag: f64) -> Segment {
    let (from, to) = (at(from.0, from.1), at(to.0, to.1));
    let way = to - from;
    let length = way.length();
    let right = at(way.y, -way.x) * (1.0 / length);
    let radius = (length * length / 4.0 + sag * sag) / (2.0 * sag.abs());
    let centre = (from + to) * 0.5 - right * ((radius - sag.abs()) * sag.signum());
    let angle = |p: Vec3| (p.y - centre.y).atan2(p.x - centre.x);
    let (start, mut end) = (angle(from), angle(to));
    if sag > 0.0 && end < start {
        end += TAU;
    } else if sag < 0.0 && end > start {
        end -= TAU;
    }
    arc(centre, radius, start, end)
}

fn straight(points: &[(f64, f64)]) -> Result<Vec<Segment>> {
    points.windows(2).map(|two| line(at(two[0].0, two[0].1), at(two[1].0, two[1].1))).collect()
}

/// A point of the round joint, at an angle in degrees from the right.
fn rim(degrees: f64) -> (f64, f64) {
    let angle: f64 = degrees.to_radians();
    (JOINT * angle.cos(), JOINT * angle.sin())
}

fn round(from: f64, to: f64) -> Segment {
    arc(Vec3::ZERO, JOINT, from.to_radians(), to.to_radians())
}

/// The outline of the half that is drawn, counter-clockwise from the end of its handle.
fn half_outline() -> Result<Border> {
    let (heel, toe) = ((-36.0, -151.0), (-21.0, -153.0));
    let mut pieces = vec![bow(heel, toe, 6.0), bow(toe, rim(-105.0), -5.0), round(-105.0, 55.0)];
    // The back of the jaw and its rounded tip.
    pieces.extend([bow(rim(55.0), (8.0, 85.0), 6.0), bow((8.0, 85.0), (0.6, 87.0), 3.0)]);
    let mut teeth = vec![(0.6, 87.0), (0.6, 82.0)];
    for k in 0..4 {
        let z = 79.0 - 6.0 * f64::from(k);
        teeth.extend([(3.2, z), (0.6, z - 3.0)]);
    }
    pieces.extend(straight(&teeth)?);
    // The hollow that grips a pipe, then the cutting edge, which stands a little back from the other one.
    pieces.extend([line(at(0.6, 58.0), at(0.6, 54.0))?, bow((0.6, 54.0), (0.6, 36.0), -7.0)]);
    pieces.extend(straight(&[(0.6, 36.0), (0.6, 32.0), (3.4, 30.0), (0.4, 26.0), (0.4, 19.0), rim(100.0)])?);
    pieces.extend([round(100.0, 190.0), bow(rim(190.0), heel, 8.0)]);
    Ok(border(pieces))
}

/// A long rounded sleeve around the end of the handle.
fn grip_outline() -> Border {
    let (heel, toe, high, low) = ((-41.0, -153.0), (-15.0, -155.0), (-10.0, -80.0), (-39.0, -76.0));
    border([bow(heel, toe, 11.0), bow(toe, high, -5.0), bow(high, low, 12.0), bow(low, heel, 7.0)])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (open, thick) = (values.angle("open")?, values.number("thick")?);
    let rivet = values.number("rivet")? / 2.0;
    let half = thick / 2.0;

    stage
        .step("One half", "Jaw with a hollow and teeth up and to the right of the rivet, handle down and to the left.");
    let flat = raise(&mut stage.shapes, &upright(half), &[half_outline()?], thick)?;

    stage.step("Thinned joint", "The back half of the round joint is taken away, and a hole for the rivet drilled.");
    let room = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Y * (half + 1.0), JOINT + 0.3)?;
    let hole = rod(&mut stage.shapes, -Vec3::Y * (half + 1.0), Vec3::Y * (half + 1.0), rivet + 0.15)?;
    let drawn = cut(&stage.shapes, &flat, &[&room, &hole])?;
    let grip = raise(&mut stage.shapes, &upright(half + 2.0), &[grip_outline()], thick + 4.0)?;
    let grip = cut(&stage.shapes, &grip, &[&drawn])?;

    stage.step("Mirror to the other side", "At the plane that stands between the jaws: the other hand's shape.");
    let sideways = mirror(&Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X })?;
    let once = moved(&mut stage.shapes, &drawn, &sideways)?;
    stage.before("After the first mirror", once.clone())?;

    stage.step("Mirror front to back", "A second mirror, at the flat middle of the sheet, turns the joint around.");
    let flip = mirror(&Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: Vec3::Y })?;
    let other = copies(&mut stage.shapes, &once, &[flip])?.remove(0);
    let other_grip = copies(&mut stage.shapes, &grip, &[sideways.then(&flip)])?.remove(0);
    let (a, b) = (measure(&stage.shapes, &drawn)?, measure(&stage.shapes, &other)?);
    stage.proof("Volume of the mirrored half", b.volume, "mm³", a.volume);
    stage.proof("Middle of the mirrored half, left to right", b.centre.x, "mm", -a.centre.x);
    stage.proof("Middle of the mirrored half, front to back", b.centre.y, "mm", -a.centre.y);

    stage.step("Open the jaws", "Each half turns about the rivet, one to the right and its image to the left.");
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let (right, left) = (turn(&axis, open)?, turn(&axis, -open)?);
    // Everything lies aslant on a board, so that it fills the picture.
    let lift = Matrix { origin: Vec3::Z * 34.0, ..Matrix::IDENTITY };
    let aside = Matrix { origin: Vec3::X * 12.0, ..Matrix::IDENTITY };
    let lay = lift.then(&turn(&axis, 58.0_f64.to_radians())?).then(&aside);
    for (name, look, body, how) in [
        ("The half that is drawn", Look::Yellow, drawn, right),
        ("Its mirror image", Look::Steel, other, left),
        ("Grip", Look::Red, grip, right),
        ("Mirrored grip", Look::Red, other_grip, left),
    ] {
        let body = moved(&mut stage.shapes, &body, &how.then(&lay))?;
        stage.show(name, look, body)?;
    }

    stage.step("Rivet", "A pin through both holes, with a flat head on each side.");
    let pin = rod(&mut stage.shapes, -Vec3::Y * (half + 2.0), Vec3::Y * (half + 2.0), rivet)?;
    let front = rod(&mut stage.shapes, -Vec3::Y * (half + 3.0), -Vec3::Y * (half + 0.05), rivet * 1.5)?;
    let back = rod(&mut stage.shapes, Vec3::Y * (half + 0.05), Vec3::Y * (half + 3.0), rivet * 1.5)?;
    let pin = join(&stage.shapes, &[&pin, &front, &back])?;
    let pin = moved(&mut stage.shapes, &pin, &lay)?;
    stage.show("Rivet", Look::Brass, pin)?;

    stage.step("Board", "A wooden board behind the pliers.");
    let corner = at(140.0, 100.0);
    let outline = rounded_rectangle(-corner, corner, 16.0)?;
    let board = raise(&mut stage.shapes, &upright(half + 18.0), &[outline], 14.0)?;
    stage.show("Board", Look::Wood, board)
}
