// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A biscuit cutter shaped like a fish, with the iced biscuit that it cuts.

use super::{OUTSIDE, nearest, plate};
use crate::draw::{at, raise, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    measure,
    sketch::{
        Corners, Drawing, offset_with,
        shapes::{arc, circle, line},
    },
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "cookie_cutter",
    name: "Fish biscuit cutter and biscuit",
    about: "One drawing of a fish, made of two arcs, four lines and a circle for the eye, gives everything here. The \
            thin cutting wall, the wide grip rim and the icing of the biscuit are all curves at a distance from it.",
    look_at: "The card behind shows the drawing in orange and every curve beside it in black: the wall and rim \
              outside, the icing inside. Change the corners of the rim and watch the tips of the tail.",
    variants: &[
        "closed outline of lines, arcs and circles, sharp corners",
        "round corners",
        "sharp corners",
        "corners that are cut",
    ],
    settings: &[
        Setting::length("wall", "Thickness of the cutting wall", 1.0, 0.5, 2.0),
        Setting::length("rim", "Width of the grip rim", 4.0, 2.5, 6.0),
        Setting::length("edge", "Bare edge around the icing", 2.5, 1.0, 4.0),
        Setting::choice("corners", "Corners of the rim", &["round", "sharp", "cut"]),
    ],
    build,
};

/// Where the biscuit and the cutter lie.
const BISCUIT: f64 = -34.0;
const CUTTER: f64 = 36.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, rim, edge) = (values.number("wall")?, values.number("rim")?, values.number("edge")?);
    let corners = match values.choice("corners")? {
        "round" => Corners::Round,
        "sharp" => Corners::Sharp,
        _ => Corners::Cut,
    };

    stage.step("Drawing", "A fish of 58 mm: two arcs for the body, four lines for the tail and a circle for the eye.");
    let mut drawing = Drawing::default();
    let (biscuit, eye) = fish(&mut drawing, BISCUIT)?;
    let (cutter, eye_of_cutter) = fish(&mut drawing, CUTTER)?;

    stage.step("Biscuit", "The fish itself, 5 mm thick. The eye is a circle of the drawing, offset to make a raisin.");
    let dough = plate(&mut stage.shapes, &drawing, &biscuit, [0.0, 5.0])?;
    stage.show("Biscuit", Look::Wood, dough)?;

    stage.step("Icing", format!("A curve {edge} mm inside the drawing, and another around the eye, bound the icing."));
    let inner = offset_with(&mut drawing, &biscuit, OUTSIDE, -edge, Corners::Round)?;
    let around = offset_with(&mut drawing, &[eye], OUTSIDE, 2.0, Corners::Sharp)?;
    let icing = plate(&mut stage.shapes, &drawing, &[inner.clone(), around.clone()].concat(), [5.0, 6.2])?;
    stage.proof("Icing stays this far from the edge", nearest(&drawing, &biscuit, &inner)?, "mm", edge);
    stage.show("Icing", Look::Blue, icing)?;
    let raisin = plate(&mut stage.shapes, &drawing, &[eye], [5.0, 7.0])?;
    stage.proof("Raisin of radius 2.2 mm", measure(&stage.shapes, &raisin)?.volume, "mm³", PI * 2.2 * 2.2 * 2.0);
    stage.show("Eye", Look::Black, raisin)?;

    stage.step(
        "Cutting wall",
        format!("A second curve {wall} mm outside the drawing. Wall between the two, 14 mm high."),
    );
    let outer = offset_with(&mut drawing, &cutter, OUTSIDE, wall, Corners::Sharp)?;
    stage.proof("Thickness of the cutting wall", nearest(&drawing, &cutter, &outer)?, "mm", wall);
    let blade = plate(&mut stage.shapes, &drawing, &[cutter.clone(), outer.clone()].concat(), [0.0, 12.0])?;
    stage.show("Cutting wall", Look::Aluminium, blade)?;

    stage.step("Grip rim", format!("A third curve {rim} mm outside, with the chosen corners, gives the rim on top."));
    let far = offset_with(&mut drawing, &cutter, OUTSIDE, rim, corners)?;
    stage.proof("Width of the rim", nearest(&drawing, &cutter, &far)?, "mm", rim);
    let grip = plate(&mut stage.shapes, &drawing, &[cutter.clone(), far.clone()].concat(), [12.0, 15.0])?;
    stage.show("Grip rim", Look::Red, grip)?;

    stage.step("Card", "All the curves of one fish, flat on a card behind: drawn in orange, the offsets in black.");
    let place = Frame { origin: Vec3::new(-6.0, 34.0, 32.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let paper = rounded_rectangle(at(-38.0, -28.0), at(52.0, 28.0), 4.0)?;
    let paper = raise(&mut stage.shapes, &place, &[paper], -1.5)?;
    stage.show("Card", Look::White, paper)?;
    let stand =
        |x: f64| Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin - place.x * x + place.z * 0.4 };
    let moved = |curves: &[u32], x: f64| -> Result<Vec<Segment>> {
        let all = curves.iter().map(|&curve| {
            drawing.segment(curve)?.moved(&stand(x)).ok_or_else(|| Error::broken("a card without a plane"))
        });
        all.collect()
    };
    let red = moved(&[cutter.clone(), vec![eye_of_cutter]].concat(), CUTTER)?;
    let mut black = moved(&far, CUTTER)?;
    black.extend(moved(&outer, CUTTER)?);
    black.extend(moved(&inner, BISCUIT)?);
    black.extend(moved(&around, BISCUIT)?);
    let drawn = wires(&mut stage.shapes, &red, 0.8)?;
    stage.mark("Drawing on the card", drawn)?;
    let offsets = wires(&mut stage.shapes, &black, 0.5)?;
    stage.show("Curves at a distance", Look::Black, offsets)
}

/// The fish with its nose to the left, around a place on the x axis: the outline and the circle of the eye.
fn fish(drawing: &mut Drawing, x: f64) -> Result<(Vec<u32>, u32)> {
    let p = |a: f64, b: f64| at(x + a, b);
    let nose = p(-28.0, 0.0);
    let corners: [Vec3; 5] = [p(12.0, -5.0), p(28.0, -15.0), p(22.0, 0.0), p(28.0, 15.0), p(12.0, 5.0)];
    let mut outline = vec![arc(drawing, nose, p(-9.0, -15.0), corners[0])?];
    for pair in corners.windows(2) {
        outline.push(line(drawing, pair[0], pair[1])?);
    }
    outline.push(arc(drawing, corners[4], p(-9.0, 15.0), nose)?);
    let eye = circle(drawing, p(-16.0, 3.5), 2.2)?;
    Ok((outline, eye))
}
