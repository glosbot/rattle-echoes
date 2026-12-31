// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pawn as Bezier patches: what a renderer or a milling machine takes that knows nothing else.

use super::{plate, shifted};
use crate::draw::{arc, at, border, dots, line, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    convert::{beziers, body, exact, recognised},
    measure,
    solid::{Revolve, revolve},
    surface::Surface,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pawn",
    name: "Pawn in Bezier patches",
    about: "A turned pawn has planes, cylinders, cones, rings and a ball. Drawing programs and older machines often know \
            one shape only: the Bezier patch, a small net of points that pulls a surface into form. Every face becomes \
            such patches, without any error.",
    look_at: "On the left the pawn as turned, in the middle its patches pulled apart, on the right the points that pull \
              them, joined to nets. No patch reaches further than a quarter around.",
    variants: &["all faces as NURBS or Bezier patches"],
    settings: &[
        Setting::length("head", "Radius of the head", 8.5, 7.0, 10.0),
        Setting::length("foot", "Radius of the foot", 15.0, 13.0, 17.0),
        Setting::length("open", "Patches pulled apart by", 3.0, 1.0, 6.0),
    ],
    build,
};

/// Heights: of the foot, of its slope, where the waist ends, of the collar and of the middle of the head.
const FOOT: f64 = 4.5;
const SLOPE: f64 = 7.5;
const WAIST: f64 = 26.0;
const COLLAR: f64 = 29.0;
/// Radii: where the waist begins and ends, and of the collar.
const LOW: f64 = 11.0;
const HIGH: f64 = 4.5;
const RIM: f64 = 9.5;
/// The hollow of the waist.
const HOLLOW: f64 = 21.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (head, foot, open) = (values.number("head")?, values.number("foot")?, values.number("open")?);

    stage.step("Pawn", "Lines and arcs, turned once around the axis.");
    // The waist: an arc through both of its ends whose centre lies outside
    let (a, b) = (at(LOW, SLOPE), at(HIGH, WAIST));
    let (way, middle) = (b - a, (a + b) * 0.5);
    let half = way.length() / 2.0;
    let across = Vec3::new(way.y, -way.x, 0.0) * (0.5 / half);
    let centre = middle + across * (HOLLOW * HOLLOW - half * half).sqrt();
    let angle = |p: Vec3| (p.y - centre.y).atan2(p.x - centre.x).rem_euclid(TAU);
    // The head sits on the collar with a neck of this radius
    let neck = 0.75 * head;
    let top = COLLAR + 2.0;
    let ball = at(0.0, top + (head * head - neck * neck).sqrt());
    let low = (top - ball.y).atan2(neck);
    let corners =
        [at(0.0, 0.0), at(foot, 0.0), at(foot, FOOT), a, b, at(RIM, WAIST + 1.0), at(RIM, COLLAR), at(neck, top)];
    let mut outline = vec![line(corners[0], corners[1])?, line(corners[1], corners[2])?, line(corners[2], a)?];
    outline.push(arc(centre, HOLLOW, angle(a), angle(b)));
    outline.extend([line(b, corners[5])?, line(corners[5], corners[6])?, line(corners[6], corners[7])?]);
    outline.push(arc(ball, head, low, FRAC_PI_2));
    outline.push(line(ball + Vec3::Y * head, corners[0])?);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [border(outline)];
    let turned = Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: true };
    let pawn = revolve(&mut stage.shapes, &turned)?;
    let apart = foot * 2.0 + open + 7.0;
    let left = shifted(&mut stage.shapes, &pawn, Vec3::X * -apart)?;
    stage.show("Pawn as turned", Look::White, left)?;

    stage.step("Patches", "Each face is one Bezier patch or several, each pulled away from the middle of the pawn.");
    let patches = beziers(&exact(&stage.shapes, &pawn)?)?.body;
    let same = body(&mut stage.shapes, &patches)?;
    let (old, new) = (measure(&stage.shapes, &pawn)?, measure(&stage.shapes, &same)?);
    stage.proof("Volume of the patches", new.volume, "mm³", old.volume);
    stage.proof("Area of the patches", new.area, "mm²", old.area);
    stage.note("Patches", patches.faces.len() as f64, "");
    // The plates to look at get their thickness from the simple surfaces of the same patches
    let known = recognised(&patches, 1e-6)?.body;
    let mut groups = [Vec::new(), Vec::new()];
    let (mut wire, mut knobs) = (Vec::new(), Vec::new());
    for (number, face) in patches.faces.iter().enumerate() {
        let Surface::Spline(net) = &face.surface else { return Err(Error::broken("a face that is no patch")) };
        let mid = net.point(0.5 * (net.domain_u().0 + net.domain_u().1), 0.5 * (net.domain_v().0 + net.domain_v().1));
        let quarter = (mid.y.atan2(mid.x) / FRAC_PI_2).floor() as i64;
        groups[(quarter + number as i64 / 4).rem_euclid(2) as usize].push(plate(
            &mut stage.shapes,
            &known,
            number,
            1.0,
            Vec3::Z * mid.z * 0.8,
            open,
        )?);
        // The nets of the front half and not of the flat bottom
        let columns = net.count_v();
        let points: Vec<Vec3> = net.points.iter().map(|p| *p + Vec3::X * apart).collect();
        if mid.y > 0.0 || mid.z < 1e-6 {
            continue;
        }
        for (k, p) in points.iter().enumerate() {
            let right = (k % columns + 1 < columns).then(|| points[k + 1]);
            for q in [right, points.get(k + columns).copied()].into_iter().flatten() {
                if (q - *p).length() > 0.5 {
                    wire.push(line(*p, q)?);
                }
            }
            if knobs.iter().all(|q: &Vec3| (*q - *p).length() > 1e-6) {
                knobs.push(*p);
            }
        }
    }
    for ((bodies, look), name) in groups.iter().zip([Look::Blue, Look::Yellow]).zip(["Patches", "Patches between them"])
    {
        stage.show(name, look, together(bodies)?)?;
    }

    stage.step("Nets", "The points of the patches on the front, joined in rows and columns.");
    let rods = wires(&mut stage.shapes, &wire, 0.3)?;
    stage.show("Nets", Look::Grey, rods)?;
    let balls = dots(&mut stage.shapes, &knobs, 1.2)?;
    stage.show("Points", Look::Red, balls)
}
