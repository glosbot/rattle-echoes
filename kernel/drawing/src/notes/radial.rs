// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Radius, diameter and chamfer.

use super::arrow::{angle_of, head, left, reading, turn, unit};
use super::block::{Block, words};
use super::leader::shelf;
use super::measure::{Round, round_of};
use super::{Direction, Label, Style, TINY, linear, places};
use crate::ink::{Ink, Pen, arc};
use geom::Segment;
use num::{Error, Result, Vec2};
use std::f64::consts::{PI, TAU};

/// The angle of the way from the centre to `through`; the middle of the piece when `through` is the centre.
fn way(round: &Round, through: Vec2) -> f64 {
    let out = through - round.centre;
    if out.length() < TINY {
        if round.is_full() { PI / 4.0 } else { round.from + round.sweep / 2.0 }
    } else {
        angle_of(out)
    }
}

/// A thin arc that carries a piece of a circle on to the angle where its arrow stands.
fn carried_on(round: &Round, angle: f64) -> Ink {
    let mut ink = Ink::default();
    if !round.holds(angle) {
        let past = turn(angle - round.from - round.sweep);
        let short = turn(round.from - angle);
        let (from, to) = if past <= short {
            (round.from + round.sweep, round.from + round.sweep + past + 0.05)
        } else {
            (round.from - short - 0.05, round.from)
        };
        ink.draw(arc(round.centre, round.radius, from, to), Pen::Thin);
    }
    ink
}

/// An arrow from outside to the place of the circle at `angle`, with the words on a shelf.
fn from_outside(round: &Round, angle: f64, through: Vec2, block: Block, style: &Style) -> Result<Ink> {
    let out = unit(angle);
    let tip = round.centre + out * round.radius;
    let away = (through - round.centre).length();
    let elbow = if away > round.radius + style.arrow {
        through
    } else {
        round.centre + out * (round.radius + 2.0 * style.arrow)
    };
    shelf(tip, elbow, &[block], style.head, style)
}

/// The radius of a circle or of a piece of one. With `through` inside of the circle the dimension line runs from the
/// centre to the circle where there is room; otherwise a leader comes from outside, its elbow at `through`.
pub fn radius(piece: &Segment, through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[through])?;
    let round = round_of(piece)?;
    let block = words("R", round.radius / style.scale, "", label, style)?;
    let angle = way(&round, through);
    let out = unit(angle);
    let mut ink = carried_on(&round, angle);
    let inside = (through - round.centre).length() < round.radius - TINY;
    if inside && round.radius >= block.width + style.arrow + 2.0 {
        let tip = round.centre + out * round.radius;
        ink.line(round.centre, tip, Pen::Thin);
        ink.add(head(tip, out, style));
        let read = reading(angle);
        let middle = round.centre + out * ((round.radius - style.arrow) / 2.0);
        ink.add(block.centred(middle + left(unit(read)) * (style.text_gap - block.bottom), read)?);
    } else {
        ink.add(from_outside(&round, angle, through, block, style)?);
    }
    Ok(ink)
}

/// The diameter of a circle. With `through` inside of the circle and room in it the dimension line goes across, through
/// the centre and `through`, with the words beside `through`; otherwise a leader comes from outside.
pub fn diameter(circle: &Segment, through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[through])?;
    let round = round_of(circle)?;
    let block = words("⌀", 2.0 * round.radius / style.scale, "", label, style)?;
    let angle = way(&round, through);
    let out = unit(angle);
    let inside = (through - round.centre).length() < round.radius - TINY;
    let need = block.width + 2.0 * style.arrow + 2.0;
    if inside && 2.0 * round.radius >= need {
        let (a, b) = (round.centre - out * round.radius, round.centre + out * round.radius);
        let mut ink = carried_on(&round, angle);
        ink.add(carried_on(&round, angle + PI));
        ink.line(a, b, Pen::Thin);
        ink.add(head(a, -out, style));
        ink.add(head(b, out, style));
        let read = reading(angle);
        // Where along the line the words stand: beside `through`, but clear of both arrows
        let room = round.radius - style.arrow - 1.0 - block.width / 2.0;
        let at = (through - round.centre).dot(out).clamp(-room, room);
        let base = round.centre + out * at + left(unit(read)) * (style.text_gap - block.bottom);
        ink.add(block.centred(base, read)?);
        Ok(ink)
    } else {
        let mut ink = carried_on(&round, angle);
        ink.add(from_outside(&round, angle, through, block, style)?);
        Ok(ink)
    }
}

/// The diameter as a linear dimension across a circle in the given direction, with extension lines: ⌀ before the number.
pub fn diameter_linear(
    circle: &Segment,
    direction: Direction,
    through: Vec2,
    label: &Label,
    style: &Style,
) -> Result<Ink> {
    let round = round_of(circle)?;
    let u = match direction {
        Direction::Horizontal => Vec2::new(1.0, 0.0),
        Direction::Vertical => Vec2::new(0.0, 1.0),
        Direction::Angle(a) if a.is_finite() => unit(a),
        _ => return Err(Error::argument("a diameter across needs a direction of its own")),
    };
    let label = Label { prefix: format!("{}⌀", label.prefix), ..label.clone() };
    let half = u * round.radius;
    linear(round.centre - half, round.centre + half, direction, through, &label, style)
}

/// The note of a chamfer seen from its side: a leader to the middle of its line. `axis` is the angle of the edge from
/// which the chamfer's angle is counted, in radians; the number is the length of the chamfer along that edge. With
/// `short` it is written as C and the length, which only a chamfer of 45 degrees allows, else as "2 x 45°".
pub fn chamfer(from: Vec2, to: Vec2, axis: f64, short: bool, elbow: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[from, to, elbow])?;
    if !axis.is_finite() {
        return Err(Error::argument("the axis of a chamfer is an angle"));
    }
    let e = unit(axis);
    let (along, across) = ((to - from).dot(e).abs(), (to - from).dot(left(e)).abs());
    if along < TINY || across < TINY {
        return Err(Error::argument("a chamfer slants against its axis"));
    }
    let angle = turn(across.atan2(along)).rem_euclid(TAU) * 180.0 / PI;
    let block = if short {
        if (angle - 45.0).abs() > 1e-6 {
            return Err(Error::refused("only a chamfer of 45 degrees is written as C"));
        }
        words("C", along / style.scale, "", label, style)?
    } else {
        let degrees = super::number(angle, style.decimals, style.comma);
        let label = Label { suffix: format!(" x {degrees}°{}", label.suffix), ..label.clone() };
        words("", along / style.scale, "", &label, style)?
    };
    shelf((from + to) / 2.0, elbow, &[block], style.head, style)
}
