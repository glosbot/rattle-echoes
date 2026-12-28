// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A board for cheese: an oval with a waisted handle of two splines, all corners rounded.

use super::{Corner, arcs_of, on_face, round};
use crate::draw::{at, circle, level, polygon, raise, rectangle, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3, curve, cut,
    sketch::{
        self, CurveKind, Drawing,
        shapes::{ellipse_swept, line},
    },
};

pub(super) const EXAMPLE: Example = Example {
    key: "serving_board",
    name: "Cheese board with a waisted handle",
    about: "A wooden board for cheese with a handle. The body is an ellipse and the two sides of the handle are smooth \
            curves through a few points. Where they cross, the sharp notch would splinter, so it is rounded; the two \
            corners at the end of the handle are rounded too.",
    look_at: "The orange pieces show the sharp corners that the sketch had, the yellow arcs what replaced them. Make \
              the neck radius larger to get a smoother run from the oval into the handle.",
    variants: &["beside ellipses and splines"],
    settings: &[
        Setting::length("neck", "Radius where the handle meets the oval", 20.0, 6.0, 26.0),
        Setting::length("end", "Radius at the end of the handle", 6.0, 2.0, 9.0),
        Setting::length("waist", "Half width in the middle of the handle", 10.0, 8.0, 14.0),
        Setting::length("long", "Length of the handle", 62.0, 50.0, 75.0),
    ],
    build,
};

/// Half axes of the oval, and its thickness.
const A: f64 = 56.0;
const B: f64 = 42.0;
const THICK: f64 = 11.0;
/// Half width of the handle at its end, and where its splines begin, inside the oval.
const WIDE: f64 = 14.0;
const FROM: f64 = 40.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (neck, end) = (values.number("neck")?, values.number("end")?);
    let (waist, long) = (values.number("waist")?, values.number("long")?);
    let tip = A + long;

    stage.step(
        "Draw the outline",
        format!("An oval of {} x {} mm and a handle of {long} mm whose sides are splines.", 2.0 * A, 2.0 * B),
    );
    let mut raw = Drawing::default();
    let oval = ellipse_swept(&mut raw, Vec3::ZERO, at(A, 0.0), B, 10f64.to_radians(), 340f64.to_radians())?;
    let mut sides = [0; 2];
    for (side, curve) in [1.0, -1.0].iter().zip(&mut sides) {
        let places = [
            at(FROM, side * (WIDE + 3.0)),
            at(A + 10.0, side * (waist + 2.0)),
            at(A + long * 0.55, side * waist),
            at(tip, side * WIDE),
        ];
        let points: Vec<u32> = places.iter().map(|p| raw.point(*p)).collect();
        *curve = raw.curves.len() as u32;
        let kind = CurveKind::Fitted { points, closed: false, directions: [None, None] };
        raw.curves.push(sketch::Curve { kind, construction: false, reference: false });
    }
    let close = line(&mut raw, at(tip, -WIDE), at(tip, WIDE))?;

    // The notches lie where the splines cross the oval: found on the curves as they were drawn.
    let flat_oval = raw.segment(oval)?;
    let mut notches = Vec::new();
    for (curve, side) in sides.iter().zip([1.0, -1.0]) {
        let spline = raw.segment(*curve)?;
        let meet = curve::crossing::curve_and_curve(&flat_oval, &spline).map_err(Error::refused)?;
        let place = meet.places.first().ok_or_else(|| Error::broken("a handle beside the oval"))?.point;
        notches.push(Corner {
            first: (oval, at(-A, side * 20.0)),
            second: (*curve, at(A + long * 0.5, side * waist)),
            at: place,
            radius: neck,
        });
    }
    let mut corners = notches.clone();
    for (curve, side) in sides.iter().zip([1.0, -1.0]) {
        let corner = at(tip, side * WIDE);
        corners.push(Corner {
            first: (*curve, at(A + long * 0.5, side * waist)),
            second: (close, corner),
            at: corner,
            radius: end,
        });
    }

    stage.step(
        "Round the corners",
        format!("{neck} mm between the oval and the splines, {end} mm at the end of the handle."),
    );
    let rounded = round(&raw, &corners)?;
    let mut drawing = rounded.drawing.clone();
    sketch::shapes::circle(&mut drawing, at(tip - 12.0, 0.0), 4.5)?;
    let found = sketch::areas(&drawing)?;
    let outline = found.iter().find(|area| area.borders.len() == 2).ok_or_else(|| Error::broken("no hole"))?;
    let outline = outline.clone();

    stage.step("Board", format!("The rounded outline as a board of {THICK} mm, with a hole to hang it up."));
    let board = raise(&mut stage.shapes, &Frame::WORLD, &outline.borders, THICK)?;
    stage.show("Board", Look::Wood, board)?;
    let top = level(THICK);
    let cut_off = on_face(&mut stage.shapes, &top, 0.05, &rounded.cut_off, 1.3)?;
    stage.mark("Sharp corners cut off", cut_off)?;
    let arcs = on_face(&mut stage.shapes, &top, 0.05, &arcs_of(&rounded)?, 2.0)?;
    stage.show("New arcs", Look::Yellow, arcs)?;

    stage.step("On the board", "A wedge and a round piece of cheese and a knife show how large it is.");
    let wedge = [at(-38.0, -4.0), at(-4.0, -10.0), at(-8.0, 16.0)];
    let wedge = raise(&mut stage.shapes, &level(THICK + 0.05), &[polygon(&wedge)?], 14.0)?;
    let holes: Vec<_> = [(-19.0, -1.0, 3.0), (-11.0, 5.0, 2.2), (-28.0, -1.0, 2.0)]
        .iter()
        .map(|&(x, y, r)| raise(&mut stage.shapes, &level(THICK + 6.0), &[circle(at(x, y), r)], 12.0))
        .collect::<Result<_>>()?;
    let wedge = cut(&stage.shapes, &wedge, &holes.iter().collect::<Vec<_>>())?;
    stage.show("Wedge of cheese", Look::Yellow, wedge)?;
    let round_one = raise(&mut stage.shapes, &level(THICK + 0.05), &[circle(at(12.0, 17.0), 13.0)], 12.0)?;
    stage.show("Round cheese", Look::White, round_one)?;
    let blade = rectangle(at(-14.0, -27.0), at(20.0, -21.0))?;
    let blade = raise(&mut stage.shapes, &level(THICK + 0.05), &[blade], 1.5)?;
    stage.show("Blade", Look::Steel, blade)?;
    let grip = rounded_rectangle(at(20.1, -28.0), at(40.0, -20.0), 3.0)?;
    let grip = raise(&mut stage.shapes, &level(THICK + 0.05), &[grip], 5.0)?;
    stage.show("Grip", Look::Black, grip)?;

    // The centre of an arc at a notch lies exactly its radius away from the oval, by the formula of the oval.
    let centre = rounded.arcs.first().and_then(|&arc| match rounded.drawing.curves.get(arc as usize) {
        Some(sketch::Curve { kind: CurveKind::Arc { centre, .. }, .. }) => {
            rounded.drawing.points.get(*centre as usize).copied()
        }
        _ => None,
    });
    let centre = centre.ok_or_else(|| Error::broken("an arc without a centre"))?;
    stage.proof("Distance of an arc's centre from the oval", off_oval(centre), "mm", neck);
    stage.note("Area of the outline", outline.size, "mm²");
    Ok(())
}

/// The shortest way from a place to the whole oval, by trying many places of it and then narrowing down.
fn off_oval(p: Vec3) -> f64 {
    let far = |t: f64| (at(A * t.cos(), B * t.sin()) - p).length();
    let step = std::f64::consts::TAU / 2000.0;
    let mut best = (0..2000).map(|k| f64::from(k) * step).fold(0.0, |b, t| if far(t) < far(b) { t } else { b });
    let mut width = step;
    for _ in 0..60 {
        width /= 2.0;
        for t in [best - width, best + width] {
            if far(t) < far(best) {
                best = t;
            }
        }
    }
    far(best)
}
