// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Three cookie cutters: the blade and the grip are what lies between a shape and the shape grown outwards.

use super::moved_borders;
use crate::draw::{arc, at, border, level, line, polygon, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Matrix, Result, Vec2, Vec3,
    area::{area_of, cut},
    sketch::{Border, Corners},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "cookie_cutters",
    name: "Cookie cutters with sharp, round and bevelled rims",
    about: "Each cutter is drawn once, as the outline of its cookie. The blade is that shape grown by the thickness of \
            the metal, without the shape itself, and the grip on top is grown further. The icing on each cookie is the \
            shape shrunk inwards.",
    look_at: "The three grips show the three kinds of corner: the star keeps sharp points, the heart is round and the \
              fir tree is bevelled. Widen the grips; shrink the icing further and see it break into pieces.",
    variants: &["sharp, round and bevelled corners; areas that split or vanish; holes"],
    settings: &[
        Setting::length("grip", "Width of the grip", 5.0, 3.0, 7.0),
        Setting::length("blade", "Thickness of the metal", 1.5, 0.5, 2.5),
        Setting::length("inset", "Icing inside the cookie's edge", 4.0, 1.5, 11.0),
        Setting::length("lift", "Cutters above their cookies", 0.0, 0.0, 40.0),
    ],
    build,
};

const HIGH: f64 = 20.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (grip, blade, inset) = (values.number("grip")?, values.number("blade")?, values.number("inset")?);
    let lift = values.number("lift")?;

    stage.step("Shapes", "A star of ten sides, a heart of two arcs and two lines, and a fir tree.");
    let star: Vec<Vec3> = (0..10)
        .map(|i| {
            let angle = PI / 2.0 + PI * f64::from(i) / 5.0;
            let radius = if i % 2 == 0 { 36.0 } else { 17.0 };
            at(angle.cos() * radius, angle.sin() * radius)
        })
        .collect();
    let tree = [
        (-7.0, -40.0),
        (7.0, -40.0),
        (7.0, -28.0),
        (34.0, -28.0),
        (16.0, -8.0),
        (31.0, -8.0),
        (12.0, 12.0),
        (26.0, 12.0),
        (0.0, 40.0),
        (-26.0, 12.0),
        (-12.0, 12.0),
        (-31.0, -8.0),
        (-16.0, -8.0),
        (-34.0, -28.0),
        (-7.0, -28.0),
    ]
    .map(|(x, y)| at(x, y));
    let shapes = [
        ("Star", Look::Red, Corners::Sharp, polygon(&star)?, Some(&star[..])),
        ("Heart", Look::Blue, Corners::Round, heart()?, None),
        ("Fir tree", Look::Green, Corners::Cut, polygon(&tree)?, Some(&tree[..])),
    ];
    stage.step("Tray", "A baking tray under everything.");
    let tray = rounded_rectangle(at(-132.0, -92.0), at(132.0, 88.0), 10.0)?;
    let tray = raise(&mut stage.shapes, &level(-3.0), &[tray], 3.0)?;
    stage.show("Tray", Look::Aluminium, tray)?;

    for (number, (name, look, corners, shape, outline)) in shapes.into_iter().enumerate() {
        let x = 88.0 * (number as f64 - 1.0);
        stage.step(
            format!("{name} cutter"),
            "The shape grown outwards, once by the metal and once by the grip, each without the shape itself.",
        );
        let kind = match corners {
            Corners::Round => "round",
            Corners::Cut => "bevelled",
            _ => "sharp",
        };
        let mut rings = Vec::new();
        for (part, wide, from, to) in [("blade", blade, 0.0, HIGH), ("grip", grip, HIGH, HIGH + 2.5)] {
            let grown = moved_borders(std::slice::from_ref(&shape), wide, corners)?;
            let outer: Vec<Border> = grown.into_iter().flat_map(|area| area.borders).collect();
            let ring = cut(&outer, std::slice::from_ref(&shape))?;
            let [ring] = ring.as_slice() else { return Err(Error::broken("a rim in pieces")) };
            if let Some(points) = outline {
                // Each corner adds a piece that depends on how it turns; the sides add their length times the width.
                let found = grown_area(points, wide, corners) - grown_area(points, 0.0, corners);
                stage.proof(format!("{name}: {kind} {part}"), ring.size, "mm²", found);
            }
            let mut body = raise(&mut stage.shapes, &level(from + lift), &ring.borders, to - from)?;
            body = echoes_kernel::moved(&mut stage.shapes, &body, &shift(x, 36.0))?;
            rings.push(body);
        }
        let cutter = echoes_kernel::join(&stage.shapes, &[&rings[0], &rings[1]])?;
        stage.show(format!("{name} cutter"), look, cutter)?;

        stage.step(
            format!("{name} cookie"),
            "The shape as a cookie, with icing: the shape shrunk by the icing edge, corners as on its cutter.",
        );
        let cookie = raise(&mut stage.shapes, &level(0.0), std::slice::from_ref(&shape), 7.0)?;
        let cookie = echoes_kernel::moved(&mut stage.shapes, &cookie, &shift(x, -48.0))?;
        stage.show(format!("{name} cookie"), Look::Wood, cookie)?;
        for (piece, area) in moved_borders(std::slice::from_ref(&shape), -inset, corners)?.iter().enumerate() {
            let icing = raise(&mut stage.shapes, &level(7.0), &area.borders, 2.0)?;
            let icing = echoes_kernel::moved(&mut stage.shapes, &icing, &shift(x, -48.0))?;
            stage.show(format!("{name} icing {}", piece + 1), Look::White, icing)?;
        }
    }
    Ok(())
}

fn shift(x: f64, y: f64) -> Matrix {
    Matrix { origin: Vec3::new(x, y, 0.0), ..Matrix::IDENTITY }
}

/// Two arcs on top and two lines down to the tip.
fn heart() -> Result<Border> {
    let (side, up, radius, tip) = (16.0_f64, 9.0, 19.0_f64, at(0.0, -34.0));
    let notch = (radius * radius - side * side).sqrt().atan2(-side);
    // Where a line from the tip just touches the right circle.
    let to = at(side, up) - tip;
    let touch = (-to.y).atan2(-to.x) + (radius / to.length()).acos();
    let right = arc(at(side, up), radius, touch, notch);
    let left = arc(at(-side, up), radius, PI - notch, PI - touch);
    Ok(border([line(tip, right.start_point())?, right, left.clone(), line(left.end_point(), tip)?]))
}

/// The area of a polygon grown by a distance: its own area, its sides times the distance, and a piece per corner.
fn grown_area(points: &[Vec3], distance: f64, corners: Corners) -> f64 {
    let flat: Vec<Vec2> = points.iter().map(|p| Vec2::new(p.x, p.y)).collect();
    let count = points.len();
    let mut total = area_of(&flat);
    for i in 0..count {
        let (before, here, after) = (points[(i + count - 1) % count], points[i], points[(i + 1) % count]);
        let (one, other) = (here - before, after - here);
        total += other.length() * distance;
        let turn = (one.x * other.y - one.y * other.x).atan2(one.dot(other));
        // A corner that turns inwards only meets; one that points out is mitred, rounded or cut off.
        let piece = match corners {
            Corners::Round if turn > 0.0 => turn / 2.0,
            Corners::Cut if turn > 0.0 => 2.0 * (turn / 4.0).tan(),
            _ => (turn / 2.0).tan(),
        };
        total += distance * distance * piece;
    }
    total
}
