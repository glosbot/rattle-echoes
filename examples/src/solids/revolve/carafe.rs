// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A carafe of wine on a turned tray: the glass wall is one outline that goes down to the axis and back.

use super::glass::{glass_at, pour, tray};
use super::{pappus, round, spline, turned};
use crate::draw::{arc, at, border, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    curve::{Curve, Segment},
    measure,
    sketch::Border,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "carafe",
    name: "Wine carafe and glasses",
    about: "A carafe with its stopper and two glasses on a wooden tray. Everything here is a flat outline turned around \
            an upright axis. The carafe is only turned part of the way, so that the wall, the raised bottom and the wine \
            show inside.",
    look_at: "Change the cut to open the carafe more or less, and the belly to make a fatter one: the wine follows its \
              wall.",
    variants: &[
        "full turn",
        "part of a turn, one or two sides",
        "outline that touches the axis",
        "outline with arcs",
        "outline with ellipses or splines beside the axis",
        "outline with ellipses or splines that reaches the axis",
        "thin walls",
    ],
    settings: &[
        Setting::angle("cut", "Cut away from the carafe", 100.0, 30.0, 180.0),
        Setting::length("belly", "Radius of the belly", 55.0, 48.0, 64.0),
        Setting::length("wine", "Height of the wine", 48.0, 20.0, 85.0),
        Setting::length("wall", "Wall of the glasses", 1.2, 0.8, 2.0),
    ],
    build,
};

/// Where the camera looks from, as an angle around the upright axis: the middle of what is cut away.
const FRONT: f64 = -66.0;
/// Where the carafe and the two glasses stand.
const CARAFE: Vec3 = Vec3::new(-32.0, 10.0, 0.0);
const GLASSES: [Vec3; 2] = [Vec3::new(68.0, -40.0, 0.0), Vec3::new(80.0, 36.0, 0.0)];
/// Of the carafe: wall, radius of the belly curve and its height, radius of the neck and of the curve into it.
const THICK: f64 = 3.0;
const ROUND: f64 = 30.0;
const NECK: f64 = 13.0;
const SWEEP: f64 = 50.0;
/// The places that the belly fixes: where the flat bottom ends, the angle at which the two curves of the wall pass into
/// each other, the height of the middle of the neck curve, and the top of the neck.
#[derive(Clone, Copy)]
struct Shape {
    base: f64,
    turn: f64,
    neck: f64,
    top: f64,
}

impl Shape {
    fn new(belly: f64) -> Shape {
        let base = belly - ROUND;
        let across = NECK + SWEEP - base;
        let up = ((ROUND + SWEEP).powi(2) - across * across).sqrt();
        Shape { base, turn: up.atan2(across), neck: ROUND + up, top: ROUND + up + 42.0 }
    }

    /// The raised bottom seen from outside, from the axis to where it lies flat.
    fn punt(&self) -> Result<Segment> {
        let b = self.base;
        spline(&[(0.0, 9.0), (0.35 * b, 7.6), (0.7 * b, 2.2), (b, 0.0)])
    }

    /// The same inside: a low dome, an arc from where it lies flat up to the axis.
    fn dome(&self) -> Segment {
        let low = (self.base * self.base - 135.0) / 18.0;
        arc(at(0.0, -low), 12.0 + low, (THICK + low).atan2(self.base), FRAC_PI_2)
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Tray", "A turned board with a rounded rim: one outline of lines and an arc, all the way round.");
    let tray = tray()?;
    let body = round(&mut stage.shapes, Vec3::ZERO, &tray)?;
    stage.proof("Volume of the tray", measure(&stage.shapes, &body)?.volume, "mm³", pappus(&tray, TAU));
    stage.show("Tray", Look::Wood, body)?;

    let cut = values.number("cut")?;
    stage.step(
        "Carafe",
        format!("The glass wall, 3 mm thick, is one outline of arcs and, under the bottom, a spline that reaches the axis. It is turned to both sides of its plane and leaves {cut} degrees open."),
    );
    let shape = Shape::new(values.number("belly")?);
    let glass = carafe(&shape)?;
    let (from, to) = (FRONT + cut / 2.0, FRONT - cut / 2.0 + 360.0);
    let angle = (to - from).to_radians();
    let body = turned(&mut stage.shapes, CARAFE, &glass, from, to)?;
    stage.proof("Volume of the glass", measure(&stage.shapes, &body)?.volume, "mm³", pappus(&glass, angle));
    stage.show("Carafe", Look::Clear, body)?;
    let level = values.number("wine")?;
    stage.step(
        "Wine",
        format!("The wine follows the inner side of the wall up to {level} mm and is turned just as far."),
    );
    let wine = wine(&shape, level)?;
    let body = turned(&mut stage.shapes, CARAFE, &wine, from, to)?;
    stage.note("Wine in a whole carafe", pappus(&wine, TAU), "mm³");
    stage.proof("Volume of the wine shown", measure(&stage.shapes, &body)?.volume, "mm³", pappus(&wine, angle));
    stage.show("Wine", Look::Red, body)?;

    stage.step("Collar", "An ellipse beside the axis, turned all the way, leaves a silver ring around the neck.");
    let frame = Frame { origin: at(NECK + 2.2, shape.neck + 22.0), x: Vec3::Y, y: -Vec3::X, z: Vec3::Z };
    let half = |start, end| Segment { curve: Curve::Ellipse { frame, major: 5.0, minor: 2.2 }, start, end };
    let oval = border([half(0.0, PI), half(PI, TAU)]);
    let body = round(&mut stage.shapes, CARAFE, &oval)?;
    stage.show("Collar", Look::Steel, body)?;

    stage.step("Stopper", "A tapered plug and a ball, drawn from the axis and back to it. It hangs above the neck.");
    let plug = stopper()?;
    let body = round(&mut stage.shapes, CARAFE + Vec3::Z * (shape.top + 24.0), &plug)?;
    stage.proof("Volume of the stopper", measure(&stage.shapes, &body)?.volume, "mm³", pappus(&plug, TAU));
    stage.show("Stopper", Look::Steel, body)?;

    let wall = values.number("wall")?;
    stage.step("Glasses", format!("The bowl is a thin wall of {wall} mm along an arc and a straight rim; the stem and foot are a solid outline."));
    for (number, place) in GLASSES.into_iter().enumerate() {
        glass_at(stage, place, wall, number + 1)?;
    }
    pour(stage, GLASSES[0])
}

fn back(piece: Segment) -> Segment {
    Segment { start: piece.end, end: piece.start, ..piece }
}

/// The outline of the glass wall: up the outside, over the lip, down the inside and along the axis.
fn carafe(s: &Shape) -> Result<Border> {
    let belly = at(s.base, ROUND);
    let neck = at(NECK + SWEEP, s.neck);
    let flare = at(NECK + 8.0, s.top);
    let open = 130f64.to_radians();
    let lip = flare + at(open.cos(), open.sin()) * 9.5;
    Ok(border([
        s.punt()?,
        arc(belly, ROUND, -FRAC_PI_2, s.turn),
        arc(neck, SWEEP, s.turn + PI, PI),
        line(at(NECK, s.neck), at(NECK, s.top))?,
        arc(flare, 8.0, PI, open),
        arc(lip, 1.5, open + PI, open + TAU),
        arc(flare, 8.0 + THICK, open, PI),
        line(at(NECK - THICK, s.top), at(NECK - THICK, s.neck))?,
        arc(neck, SWEEP + THICK, PI, s.turn + PI),
        arc(belly, ROUND - THICK, s.turn, -FRAC_PI_2),
        s.dome(),
        line(at(0.0, 9.0 + THICK), at(0.0, 9.0))?,
    ]))
}

/// The wine: the inside of the wall up to a height.
fn wine(s: &Shape, level: f64) -> Result<Border> {
    let inner = ROUND - THICK;
    let mut pieces = vec![back(s.dome())];
    let edge = if level <= ROUND + inner * s.turn.sin() {
        let rise = ((level - ROUND) / inner).asin();
        pieces.push(arc(at(s.base, ROUND), inner, -FRAC_PI_2, rise));
        s.base + inner * rise.cos()
    } else {
        let wide = SWEEP + THICK;
        let rise = ((s.neck - level) / wide).asin();
        pieces.push(arc(at(s.base, ROUND), inner, -FRAC_PI_2, s.turn));
        pieces.push(arc(at(NECK + SWEEP, s.neck), wide, s.turn + PI, PI + rise));
        NECK + SWEEP - wide * rise.cos()
    };
    pieces.push(line(at(edge, level), at(0.0, level))?);
    pieces.push(line(at(0.0, level), at(0.0, 9.0 + THICK))?);
    Ok(border(pieces))
}

fn stopper() -> Result<Border> {
    let (ball, low) = (13.0, (-65f64).to_radians());
    let joint = at(ball * low.cos(), 40.0 + ball * low.sin());
    Ok(border([
        line(at(0.0, 0.0), at(8.6, 0.0))?,
        line(at(8.6, 0.0), at(9.9, 18.0))?,
        line(at(9.9, 18.0), at(14.0, 19.5))?,
        line(at(14.0, 19.5), at(14.0, 22.5))?,
        line(at(14.0, 22.5), joint)?,
        arc(at(0.0, 40.0), ball, low, FRAC_PI_2),
        line(at(0.0, 53.0), at(0.0, 0.0))?,
    ]))
}
