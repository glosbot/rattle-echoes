// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A forged crank throw: the smallest box, and the thinnest round bar and smallest ball it can be forged from.

use super::exact::cage;
use crate::draw::{arc, at, border, line, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    join,
    measures::{Least, LeastRound, Reach},
    solid::{End, cone},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "crank_throw",
    name: "Crank throw and its smallest stock",
    about: "A forged crank throw with its pin at any angle round the shaft. The smallest box turns with the pin, so it \
            keeps its size. The thinnest cylinder around the part is the bar it can be turned from, and the smallest \
            ball shows how much room it needs to tumble in a blasting drum.",
    look_at: "Turn the pin angle: the orange cage of the smallest box turns with the webs and stays as large. The \
              glassy bar and the three rings are the smallest cylinder and ball.",
    variants: &["the smallest box in any direction"],
    settings: &[
        Setting::angle("phase", "Angle of the pin", 40.0, 0.0, 180.0),
        Setting::length("throw", "Throw of the pin", 36.0, 24.0, 50.0),
        Setting::length("web", "Radius of the webs", 24.0, 20.0, 30.0),
        Setting::length("journal", "Length of a journal", 30.0, 20.0, 45.0),
    ],
    build,
};

/// Radius of the shaft and of the pin; thickness of a web; length of the pin between the webs.
const SHAFT: f64 = 16.0;
const PIN: f64 = 14.0;
const THICK: f64 = 14.0;
const BETWEEN: f64 = 30.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (phase, throw) = (values.angle("phase")?, values.number("throw")?);
    let (web, journal) = (values.number("web")?, values.number("journal")?);
    let length = BETWEEN + 2.0 * THICK + 2.0 * journal;

    stage.step("Crank throw", "Two journals on the shaft axis, two webs, and the pin between them.");
    let body = crank(&mut stage.shapes, phase, throw, web, journal)?;
    stage.show("Crank", Look::Steel, body.clone())?;

    stage.step("Smallest box", "The smallest box in any direction turns itself along the webs.");
    let (found, round, ball) = {
        let reach = Reach::new(&stage.shapes, &[&body])?;
        (reach.smallest_box(Least::Volume)?, reach.smallest_cylinder(LeastRound::Radius)?, reach.smallest_ball()?)
    };
    // The webs are two half circles of the same radius: the box is that stadium, over the length of the shaft.
    stage.proof("Length of the box", found.size.x, "mm", length.max(throw + 2.0 * web));
    stage.proof("Its second side", found.size.y, "mm", length.min(throw + 2.0 * web));
    stage.proof("Its third side, the width of a web", found.size.z, "mm", 2.0 * web);
    stage.proof("Radius of the thinnest bar", round.radius, "mm", throw / 2.0 + web);
    stage.proof("Length of the bar", round.height, "mm", length);
    stage.note("Radius of the smallest ball", ball.radius, "mm");
    let edges = cage(&mut stage.shapes, found.bounds(), &found.frame, 1.0)?;
    stage.mark("Smallest box", edges)?;

    stage.step("Bar stock", "The smallest cylinder, drawn as rings and lines just outside it.");
    let (centre, axis, x) = (round.frame.origin, round.frame.z, round.frame.x);
    let y = axis.cross(x);
    let radius = round.radius + 0.6;
    let half = axis * (round.height / 2.0);
    let mut lines = vec![ring(centre - half, axis, x, radius)?, ring(centre + half, axis, x, radius)?];
    for way in [x, y, -x, -y] {
        let from = centre - half + way * radius;
        lines.push(Segment { curve: Curve::Line { origin: from, direction: axis }, start: 0.0, end: round.height });
    }
    let bar = wires(&mut stage.shapes, &lines, 1.0)?;
    stage.show("Bar it is turned from", Look::Blue, bar)?;

    stage.step("Ball", "The smallest ball that holds it, drawn as three great circles.");
    let rings = [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)];
    let rings: Vec<Segment> =
        rings.iter().map(|&(n, x)| ring(ball.centre, n, x, ball.radius + 0.6)).collect::<Result<_>>()?;
    // Three separate wires: one body of them would cross itself.
    for (name, one) in ["Ball, across x", "Ball, across y", "Ball, across z"].into_iter().zip(&rings) {
        let wire = wires(&mut stage.shapes, [one], 0.8)?;
        stage.show(name, Look::Wood, wire)?;
    }
    Ok(())
}

/// A whole circle about a point, across the normal `n`, starting at `x`.
fn ring(centre: Vec3, n: Vec3, x: Vec3, radius: f64) -> Result<Segment> {
    let frame = Frame::new(centre, n, x).ok_or_else(|| Error::broken("no plane for a ring"))?;
    Ok(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })
}

/// The throw with its shaft along x, the pin turned by `phase` about it, the middle of the whole at x = 0.
fn crank(shapes: &mut Shapes, phase: f64, throw: f64, web: f64, journal: f64) -> Result<Body> {
    let (sin, cos) = phase.sin_cos();
    let out = Vec3::new(0.0, cos, sin);
    let inner = BETWEEN / 2.0;
    let end = inner + THICK + journal;
    let mut pieces = Vec::new();
    // The journals reach 2 mm into the webs, the pin 4 mm into each.
    for side in [-1.0, 1.0] {
        let from = Vec3::X * (side * (inner + THICK - 2.0));
        let to = Vec3::X * (side * end);
        pieces.push(cone(shapes, End { centre: from, radius: SHAFT }, End { centre: to, radius: SHAFT })?);
    }
    let pin = out * throw;
    pieces.push(rod(shapes, pin - Vec3::X * (inner + 4.0), pin + Vec3::X * (inner + 4.0), PIN)?);
    for low in [-inner - THICK, inner] {
        let place = Frame::new(Vec3::X * low, Vec3::X, out).ok_or_else(|| Error::broken("no plane"))?;
        // A stadium about the shaft axis and the pin axis.
        let outline = border([
            line(at(0.0, -web), at(throw, -web))?,
            arc(at(throw, 0.0), web, -FRAC_PI_2, FRAC_PI_2),
            line(at(throw, web), at(0.0, web))?,
            arc(at(0.0, 0.0), web, FRAC_PI_2, FRAC_PI_2 + PI),
        ]);
        pieces.push(raise(shapes, &place, &[outline], THICK)?);
    }
    join(shapes, &pieces.iter().collect::<Vec<_>>())
}
