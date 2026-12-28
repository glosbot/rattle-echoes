// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A trammel: two sliders in crossed grooves lead a pencil along an ellipse. The drawn line is a piece of it.

use crate::draw::{arc, at, border, level, line, raise, rod, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Matrix, Result, Vec3, cut, join, measure,
    sketch::{
        Drawing,
        shapes::{ellipse_between, ellipse_swept},
    },
    solid::{End, cone},
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "trammel",
    name: "Ellipse trammel",
    about: "A drawing tool for ovals: two sliders run in grooves at right angles, and one rod holds both of them and a \
            pencil. Whatever the angle of the rod, the pencil stays on the same ellipse. The part already drawn is a \
            piece of the ellipse up to the pencil.",
    look_at: "Turn the rod with the first setting. The thick orange line grows from the right end to the pencil, the thin line \
              is still to draw. Change the two half axes to move the pencil farther out or the sliders apart.",
    variants: &["a piece by angles, a piece by its ends"],
    settings: &[
        Setting::angle("turn", "Angle of the rod", 125.0, 10.0, 350.0),
        Setting::length("long", "Half the long axis", 115.0, 100.0, 125.0),
        Setting::length("short", "Half the short axis", 70.0, 55.0, 75.0),
    ],
    build,
};

/// Half the width of a groove and its depth, and the radius of a slider.
const HALF: f64 = 8.0;
const DEEP: f64 = 8.0;
const SLIDER: f64 = 7.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let turn = values.angle("turn")?;
    let (a, b) = (values.number("long")?, values.number("short")?);
    // The pencil and the two sliders for this angle of the rod. The sliders stay on their grooves.
    let way = at(turn.cos(), turn.sin());
    let pencil = at(a * turn.cos(), b * turn.sin());
    let on_x = at((a - b) * turn.cos(), 0.0);
    let on_y = at(0.0, (b - a) * turn.sin());
    // The angle of the pencil as one sees it from the middle.
    let seen = pencil.y.atan2(pencil.x).rem_euclid(TAU);

    stage.step("Board", "A wooden board with two grooves, 16 mm wide and 8 mm deep, that cross at right angles.");
    let (wide, high) = (a + 14.0, b.max(a - b) + 16.0);
    let board = crate::draw::block(&mut stage.shapes, Vec3::new(-wide, -high, -14.0), Vec3::new(wide, high, 0.0))?;
    let groove = a - b + 14.0;
    let along_x =
        crate::draw::block(&mut stage.shapes, Vec3::new(-groove, -HALF, -DEEP), Vec3::new(groove, HALF, 4.0))?;
    let along_y =
        crate::draw::block(&mut stage.shapes, Vec3::new(-HALF, -groove, -DEEP), Vec3::new(HALF, groove, 4.0))?;
    stage.before("Board without grooves", board.clone())?;
    let board = cut(&stage.shapes, &board, &[&along_x, &along_y])?;
    stage.show("Board", Look::Wood, board)?;

    stage.step(
        "The ellipse drawn so far",
        format!(
            "A piece by angles: it starts at the long axis and turns by {:.0} degrees, to the pencil.",
            seen.to_degrees()
        ),
    );
    let mut sketch = Drawing::default();
    let drawn = ellipse_swept(&mut sketch, Vec3::ZERO, at(a, 0.0), b, 0.0, seen)?;
    let rest = ellipse_between(&mut sketch, Vec3::ZERO, at(a, 0.0), b, [pencil, at(a, 0.0)])?;
    let drawn = sketch.segment(drawn)?;
    let rest = sketch.segment(rest)?;
    let reach = (drawn.end_point() - on_x).length();
    stage.proof("From the slider on x to the end of the drawn line", reach, "mm", b);
    let lift = crate::draw::level(1.2);
    let done = wires(&mut stage.shapes, &[drawn], 2.4)?;
    let todo = wires(&mut stage.shapes, &[rest], 0.9)?;
    let shift = echoes_kernel::Matrix { origin: lift.origin, ..Matrix::IDENTITY };
    let done = echoes_kernel::moved(&mut stage.shapes, &done, &shift)?;
    let todo = echoes_kernel::moved(&mut stage.shapes, &todo, &shift)?;
    stage.mark("Line drawn so far", done)?;

    stage.step("Still to draw", "A piece by its ends: from the pencil on, counter-clockwise, back to the start.");
    stage.mark("Line still to draw", todo)?;

    stage.step("Sliders", "A round slider runs in each groove. Its pin carries the rod.");
    for (name, look, centre) in [("Slider on x", Look::Blue, on_x), ("Slider on y", Look::Red, on_y)] {
        let puck = rod(&mut stage.shapes, centre - Vec3::Z * (DEEP - 0.1), centre + Vec3::Z * 3.0, SLIDER)?;
        let pin = rod(&mut stage.shapes, centre + Vec3::Z * 3.0, centre + Vec3::Z * 16.0, 4.0)?;
        let body = join(&stage.shapes, &[&puck, &pin])?;
        stage.show(name, look, body)?;
    }

    stage.step("Rod", "A flat rod of 6 mm, with a hole for each pin and one for the pencil.");
    let side = at(-way.y, way.x) * 9.0;
    let outline = border([
        line(on_y - side, pencil - side)?,
        arc(pencil, 9.0, turn - FRAC_PI_2, turn + FRAC_PI_2),
        line(pencil + side, on_y + side)?,
        arc(on_y, 9.0, turn + FRAC_PI_2, turn + 3.0 * FRAC_PI_2),
    ]);
    let holes = [outline, round_hole(on_y, 4.05), round_hole(on_x, 4.05), round_hole(pencil, 4.6)];
    let arm = raise(&mut stage.shapes, &level(5.0), &holes, 6.0)?;
    let measured = measure(&stage.shapes, &arm)?.volume;
    let length = (pencil - on_y).length();
    let area = 18.0 * length + std::f64::consts::PI * (81.0 - 2.0 * 4.05_f64.powi(2) - 4.6_f64.powi(2));
    stage.proof("Volume of the rod", measured, "mm³", area * 6.0);
    stage.show("Rod", Look::Aluminium, arm)?;

    stage.step("Pencil", "It stands in the last hole, with its point on the board exactly on the ellipse.");
    let tip = cone(
        &mut stage.shapes,
        End { centre: pencil + Vec3::Z * 1.0, radius: 0.0 },
        End { centre: pencil + Vec3::Z * 12.0, radius: 4.5 },
    )?;
    stage.show("Pencil point", Look::Black, tip)?;
    let body = rod(&mut stage.shapes, pencil + Vec3::Z * 12.0, pencil + Vec3::Z * 62.0, 4.5)?;
    stage.show("Pencil", Look::Yellow, body)?;
    let rubber = rod(&mut stage.shapes, pencil + Vec3::Z * 62.0, pencil + Vec3::Z * 70.0, 4.6)?;
    stage.show("Rubber", Look::Red, rubber)
}
