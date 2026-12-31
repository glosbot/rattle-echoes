// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Dimensions on an arc: the angle between two sides and the length of an arc.

use super::arrow::{angle_of, head, is_long, left, reading, turn, unit};
use super::block::{Block, words};
use super::measure::{round_of, straight_of};
use super::{Label, Style, TINY, places};
use crate::ink::{Ink, Pen, arc};
use geom::Segment;
use num::{Error, Result, Vec2};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A dimension line along an arc from the angle `from` over `sweep` (counter-clockwise) with its ends and words.
fn arc_line(centre: Vec2, radius: f64, from: f64, sweep: f64, block: &Block, style: &Style) -> Result<Ink> {
    let at = |angle: f64, r: f64| centre + unit(angle) * r;
    let length = radius * sweep;
    let arrow = style.arrow;
    let long = is_long(style);
    let inside = length >= 2.0 * arrow + 1.0 || !long;
    let mut ink = Ink::default();
    for (end, sign) in [(from, -1.0), (from + sweep, 1.0)] {
        // The angle that an arrow takes: it lies along the chord from its base to its tip
        let spread = (arrow / radius).min(FRAC_PI_2);
        let base = end + if inside { -sign * spread } else { sign * spread };
        if let Some(way) = (at(end, radius) - at(base, radius)).unit() {
            ink.add(head(at(end, radius), way, style));
        }
    }
    let tail = if inside { 0.0 } else { 2.0 * arrow / radius };
    let (mut low, mut high) = (from - tail, from + sweep + tail);
    // Where the words stand around the arc at a middle angle: their reading way, the radius of their baseline and half
    // of the angle that they take, seen from the centre at their nearer edge
    let place = |middle: f64| {
        let angle = reading(middle + FRAC_PI_2);
        let outward = left(unit(angle)).dot(unit(middle)) >= 0.0;
        // Inside of the arc, the corners of the words have to stay under it
        let room = (radius - style.text_gap).max(0.0).powi(2) - (block.width / 2.0).powi(2);
        let inner = room.max(0.0).sqrt() + block.bottom;
        let (rho, near) = if outward {
            let rho = radius + style.text_gap - block.bottom;
            (rho, rho + block.bottom)
        } else if room > 0.0 && inner - block.top > 0.0 {
            (inner, inner - block.top)
        } else {
            let rho = radius + style.text_gap + block.top;
            (rho, rho - block.top)
        };
        (angle, rho, ((block.width / 2.0 + 0.5) / near).atan())
    };
    let mut middle = from + sweep / 2.0;
    let fits = length >= block.width + 1.0 && 2.0 * place(middle).2 <= sweep;
    if !fits {
        let off = if inside { (arrow / 2.0).max(1.0) } else { arrow + 0.5 };
        middle = from + sweep + (off + block.width / 2.0) / radius;
        middle = from + sweep + (middle - from - sweep).max(place(middle).2);
        high = high.max(middle + block.width / 2.0 / radius);
    }
    if high - low > TAU {
        (low, high) = (from, from + TAU);
    }
    ink.draw(arc(centre, radius, low, high), Pen::Thin);
    let (angle, rho, _) = place(middle);
    ink.add(block.centred(at(middle, rho), angle)?);
    Ok(ink)
}

/// The angle at `vertex` between the sides to `from` and to `to`, on an arc through `through`. The angle that holds
/// `through` is measured, so one beyond the straight line gives the reflex angle. A side that ends short of the arc gets
/// an extension line.
pub fn angular(vertex: Vec2, from: Vec2, to: Vec2, through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[vertex, from, to, through])?;
    let sides = [from - vertex, to - vertex];
    let radius = (through - vertex).length();
    if sides.iter().any(|s| s.length() < TINY) || radius < TINY {
        return Err(Error::argument("an angle needs a vertex and three other points"));
    }
    let [a, b] = sides.map(angle_of);
    let forward = turn(b - a);
    if forward < 1e-9 {
        return Err(Error::argument("the two sides of an angle run the same way"));
    }
    let holds = turn(angle_of(through - vertex) - a) <= forward;
    let (start, sweep) = if holds { (a, forward) } else { (b, TAU - forward) };
    let block = words("", sweep * 180.0 / PI, "°", label, style)?;
    let mut ink = Ink::default();
    for side in sides {
        let (reach, way) = (side.length(), side / side.length());
        if radius > reach + style.gap {
            ink.line(vertex + way * (reach + style.gap), vertex + way * (radius + style.overshoot), Pen::Thin);
        }
    }
    ink.add(arc_line(vertex, radius, start, sweep, &block, style)?);
    Ok(ink)
}

/// The angle between two straight lines of a view, in the sector that holds `through`. Parallel lines have none.
pub fn angle_between(one: &Segment, two: &Segment, through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    let [p, q] = straight_of(one)?;
    let [s, t] = straight_of(two)?;
    let (u, v) = ((q - p).unit(), (t - s).unit());
    let (Some(u), Some(v)) = (u, v) else {
        return Err(Error::argument("an angle needs two lines that have a length"));
    };
    if u.cross(v).abs() < 1e-9 {
        return Err(Error::argument("parallel lines have no angle"));
    }
    let vertex = p + u * ((s - p).cross(v) / u.cross(v));
    let w = through - vertex;
    // The sides of the sector that holds the point: w = a u + b v, each side turned to where w has a positive share
    let (a, b) = (w.cross(v) / u.cross(v), u.cross(w) / u.cross(v));
    if a.abs() < TINY || b.abs() < TINY {
        return Err(Error::argument("the point of an angle lies inside of one of its four sectors, not on a line"));
    }
    // How far each line reaches along its side
    let side = |way: Vec2, ends: [Vec2; 2]| {
        let reach = ends.map(|e| (e - vertex).dot(way)).into_iter().fold(0.0, f64::max);
        vertex + way * if reach > TINY { reach } else { TINY * 10.0 }
    };
    let from = side(u * a.signum(), [p, q]);
    let to = side(v * b.signum(), [s, t]);
    angular(vertex, from, to, through, label, style)
}

/// The length of an arc of a circle, on an arc through `through` around the same centre, with radial extension lines.
/// The sign ⌒ stands before the number (ISO 129-1).
pub fn arc_length(piece: &Segment, through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[through])?;
    let round = round_of(piece)?;
    let radius = (through - round.centre).length();
    if radius < TINY || round.sweep * round.radius < TINY {
        return Err(Error::argument("the length of an arc needs a piece of a circle and a point beside its centre"));
    }
    let block = words("⌒", round.radius * round.sweep / style.scale, "", label, style)?;
    let mut ink = Ink::default();
    let ends = [round.from, round.from + round.sweep];
    if !round.is_full() {
        for angle in ends {
            let sign = if radius > round.radius { 1.0 } else { -1.0 };
            if (radius - round.radius).abs() > style.gap {
                let from = round.centre + unit(angle) * (round.radius + sign * style.gap);
                ink.line(from, round.centre + unit(angle) * (radius + sign * style.overshoot), Pen::Thin);
            }
        }
    }
    ink.add(arc_line(round.centre, radius, round.from, round.sweep, &block, style)?);
    Ok(ink)
}
