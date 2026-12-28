// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ball bearing with an inner ring off centre: every ball has its own size, and yet the chain closes.

use crate::draw::{arc, at, circle, dots, level, line, raise, rod, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    curve::{self, Segment},
    sketch::shapes::touch::{Demand, Round, centres, circles},
    solid::sphere,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "eccentric_bearing",
    name: "Ball bearing with its inner ring off centre",
    about: "Every ball touches the outer ring, the inner ring and the ball before it: a circle that touches three \
            circles. Because the inner ring sits off centre, every ball has another size. The size of the inner ring is \
            chosen so that the last ball touches the first one again.",
    look_at: "Turn the chain: the balls run around, grow and shrink, and the chain stays closed at every angle. The \
              orange oval is the curve on which the centres of all circles lie that touch both rings; the dots on it are the \
              ball centres, lifted above the balls.",
    variants: &[
        "circles touching two or three curves, with a radius or a centre on a curve; all answers",
        "curves on which the centres of all touching circles lie",
    ],
    settings: &[
        Setting::count("balls", "Balls", 7, 5, 9),
        Setting::length("off", "How far the inner ring is off centre", 13.0, 0.0, 14.0),
        Setting::angle("turn", "Turn of the chain", 25.0, 0.0, 360.0),
    ],
    build,
};

/// Inside radius of the outer ring, height of both rings, radius of the shaft.
const OUTER: f64 = 100.0;
const HEIGHT: f64 = 22.0;
const SHAFT: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (balls, off) = (values.count("balls")?, values.number("off")?);
    // Jakob Steiner's condition for a chain of this many circles that closes.
    let s = (PI / f64::from(balls)).sin();
    let delta = (1.0 + s * s) / (1.0 - s * s);
    let inner = OUTER * delta - (OUTER * OUTER * (delta * delta - 1.0) + off * off).sqrt();
    let off_centre = at(-off, 0.0);
    let outside = arc(Vec3::ZERO, OUTER, 0.0, TAU);
    let inside = arc(off_centre, inner, 0.0, TAU);
    // In the ring: inside the outer circle and outside the inner one.
    let between = |ball: &Round| {
        ((ball.centre.length() + ball.radius) - OUTER).abs() < 1e-6
            && ((ball.centre - off_centre).length() - ball.radius - inner).abs() < 1e-6
    };

    stage.step("Rings", "The outer ring and, off centre inside of it, the inner ring on its shaft.");
    let ring = [circle(Vec3::ZERO, OUTER + 14.0), round_hole(Vec3::ZERO, OUTER)];
    let body = raise(&mut stage.shapes, &level(-HEIGHT / 2.0), &ring, HEIGHT)?;
    stage.show("Outer ring", Look::Steel, body)?;
    let ring = [circle(off_centre, inner), round_hole(Vec3::ZERO, SHAFT)];
    let body = raise(&mut stage.shapes, &level(-HEIGHT / 2.0), &ring, HEIGHT)?;
    stage.show("Inner ring", Look::Brass, body)?;
    let body = rod(&mut stage.shapes, Vec3::Z * -40.0, Vec3::Z * 48.0, SHAFT)?;
    stage.show("Shaft", Look::Aluminium, body)?;

    stage.step("First ball", "It touches both rings, and its centre lies on a ray from the middle of the inner ring.");
    let turn = values.angle("turn")?;
    let towards = at(turn.cos(), turn.sin());
    let ray = line(off_centre, off_centre + towards * OUTER)?;
    let found = circles(&[Demand::Touches(&outside), Demand::Touches(&inside), Demand::CentreOn(&ray)])?;
    let first = found.iter().find(|ball| between(ball) && (ball.centre - off_centre).dot(towards) > 0.0);
    let mut chain = vec![first.ok_or_else(|| Error::broken("no first ball"))?.clone()];

    stage.step(
        "The others",
        "Each next ball touches both rings and the ball before it. There are several such circles; the chain takes the \
         one inside the ring that goes on counter-clockwise.",
    );
    let mut answers = Vec::new();
    for number in 1..balls as usize {
        let before = chain[number - 1].clone();
        let last = arc(before.centre, before.radius, 0.0, TAU);
        let found = circles(&[Demand::Touches(&outside), Demand::Touches(&inside), Demand::Touches(&last)])?;
        let next = found.iter().find(|ball| {
            between(ball)
                && ((ball.centre - before.centre).length() - ball.radius - before.radius).abs() < 1e-6
                && (before.centre - off_centre).cross(ball.centre - off_centre).z > 0.0
        });
        chain.push(next.ok_or_else(|| Error::broken("the chain ends"))?.clone());
        if number == 1 {
            answers = found;
        }
    }
    for (number, ball) in chain.iter().enumerate() {
        let body = sphere(&mut stage.shapes, ball.centre, ball.radius)?;
        let look = if number == 0 { Look::Red } else { Look::Aluminium };
        stage.show(format!("Ball {}", number + 1), look, body)?;
    }
    let (first, last) = (&chain[0], &chain[chain.len() - 1]);
    let gap = (first.centre - last.centre).length();
    stage.proof("Last ball to first ball, centre to centre", gap, "mm", first.radius + last.radius);
    stage.note("Smallest ball, radius", chain.iter().map(|b| b.radius).fold(OUTER, f64::min), "mm");
    stage.note("Largest ball, radius", chain.iter().map(|b| b.radius).fold(0.0, f64::max), "mm");
    stage.note("Circles that touch both rings and ball 1", answers.len() as f64, "");

    stage.step("Curve of the centres", "All circles that touch both rings from between have their centre on one oval.");
    let ovals = centres(&Demand::Touches(&outside), &Demand::Touches(&inside), OUTER)?;
    let from_both = |piece: &Segment| {
        let p = piece.curve.point(0.5 * (piece.start + piece.end));
        p.length() + (p - off_centre).length()
    };
    let oval = ovals.iter().find(|piece| (from_both(piece) - OUTER - inner).abs() < 1e-6);
    let mut oval = oval.ok_or_else(|| Error::broken("no oval of centres"))?.clone();
    let sums: f64 = chain.iter().map(|b| b.centre.length() + (b.centre - off_centre).length()).sum();
    stage.proof("Distances of a centre to both ring middles", sums / f64::from(balls), "mm", OUTER + inner);
    let height = chain.iter().map(|ball| ball.radius).fold(0.0, f64::max) + 1.0;
    if let curve::Curve::Circle { frame, .. } | curve::Curve::Ellipse { frame, .. } = &mut oval.curve {
        frame.origin.z = height;
    }
    let body = wires(&mut stage.shapes, [&oval], 1.8)?;
    stage.mark("Curve of the centres", body)?;
    let above: Vec<Vec3> = chain.iter().map(|ball| ball.centre + Vec3::Z * height).collect();
    let body = dots(&mut stage.shapes, &above, 7.0)?;
    stage.mark("Centres of the balls, lifted", body)?;

    // All answers for the second ball, above everything.
    let rounds: Vec<Segment> =
        answers.iter().map(|a| arc(a.centre + Vec3::Z * (height + 6.0), a.radius, 0.0, TAU)).collect();
    for (number, round) in rounds.iter().enumerate() {
        let body = wires(&mut stage.shapes, [round], 1.4)?;
        stage.tool(format!("Answer {} for ball 2", number + 1), body)?;
    }
    Ok(())
}
