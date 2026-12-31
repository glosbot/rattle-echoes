// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From two outlines to the parts of the surface between them.

use super::{LoftStyle, LoftedFlange, Part, Round, heading};
use crate::flat::{NEAR, down};
use area2d::Border;
use geom::{Curve, Segment};
use num::{Error, Result, Vec2};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Directions nearer to each other are one, in radians.
const SAME: f64 = 1e-9;

/// A piece of an outline: a side, or a turn to the left along an arc or in a corner.
#[derive(Clone, Copy, Debug)]
enum Item {
    Side { turn: f64, ends: [Vec2; 2] },
    Turn { turn: [f64; 2], round: Round },
}

struct Outline {
    items: Vec<Item>,
    closed: bool,
}

/// The surface: its parts one after the other.
pub(super) struct Chain {
    pub parts: Vec<Part>,
    pub closed: bool,
}

fn both_ways() -> Error {
    Error::missing("a lofted flange whose outline turns both ways", "sheet")
}

/// The pieces of an outline that turns to the left; one that turns to the right is walked from its other end.
fn outline(border: &Border) -> Result<Outline> {
    let mut pieces: Vec<Segment> = Vec::new();
    for (_, piece) in border {
        let piece = crate::flat::upright(piece.clone());
        if (piece.start_point() - piece.end_point()).length() > NEAR || !matches!(piece.curve, Curve::Line { .. }) {
            pieces.push(piece);
        }
    }
    let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
        return Err(Error::refused("an outline without pieces"));
    };
    let on_plane = |piece: &Segment| {
        let ends = [piece.start_point(), piece.end_point()];
        ends.iter().all(|p| p.is_finite() && p.z.abs() < 1e-6)
    };
    if !pieces.iter().all(on_plane) {
        return Err(Error::refused("the outlines of a lofted flange have to lie in the plane z = 0"));
    }
    let closed = (first.start_point() - last.end_point()).length() < NEAR;
    if pieces.windows(2).any(|pair| (pair[0].end_point() - pair[1].start_point()).length() > NEAR) {
        return Err(Error::refused("the pieces of the outline do not follow each other"));
    }
    // Which way it turns in all
    let ways = |piece: &Segment| -> Result<[f64; 2]> {
        match &piece.curve {
            Curve::Line { .. } => {
                let way = down(piece.end_point()) - down(piece.start_point());
                Ok([way.y.atan2(way.x); 2])
            }
            Curve::Circle { .. } => {
                let side = if piece.end > piece.start { FRAC_PI_2 } else { -FRAC_PI_2 };
                let Curve::Circle { frame, .. } = &piece.curve else { return Err(both_ways()) };
                let start = frame.x.y.atan2(frame.x.x);
                Ok([start + piece.start + side, start + piece.end + side])
            }
            _ => Err(Error::missing("a lofted flange between outlines of other curves than lines and arcs", "sheet")),
        }
    };
    let bend = |from: f64, to: f64| (to - from + PI).rem_euclid(TAU) - PI;
    let mut all = Vec::new();
    for piece in &pieces {
        all.push(ways(piece)?);
    }
    let pairs = all.windows(2).map(|pair| bend(pair[0][1], pair[1][0]));
    let mut whole: f64 = pairs.sum::<f64>() + all.iter().map(|way| way[1] - way[0]).sum::<f64>();
    let closing = if closed { bend(all[all.len() - 1][1], all[0][0]) } else { 0.0 };
    whole += closing;
    if whole < 0.0 {
        pieces.reverse();
        pieces.iter_mut().for_each(|piece| *piece = piece.reversed());
        all = pieces.iter().map(ways).collect::<Result<_>>()?;
    }
    if closed && (whole.abs() - TAU).abs() > 1e-6 {
        return Err(Error::refused("a closed outline has to turn once"));
    }
    let mut items: Vec<Item> = Vec::new();
    let mut now = all[0][0].rem_euclid(TAU);
    let count = pieces.len();
    for (i, piece) in pieces.iter().enumerate() {
        match &piece.curve {
            Curve::Circle { frame, radius } => {
                let by = piece.end - piece.start;
                if by < 0.0 {
                    return Err(both_ways());
                }
                items.push(Item::Turn {
                    turn: [now, now + by],
                    round: Round { centre: down(frame.origin), radius: *radius },
                });
                now += by;
            }
            _ => {
                let ends = [down(piece.start_point()), down(piece.end_point())];
                match items.last_mut() {
                    Some(Item::Side { turn, ends: before }) if (*turn - now).abs() < SAME => before[1] = ends[1],
                    _ => items.push(Item::Side { turn: now, ends }),
                }
            }
        }
        if i + 1 < count || closed {
            let by = bend(all[i][1], all[(i + 1) % count][0]);
            if by < -1e-7 {
                return Err(both_ways());
            }
            if by.abs() > PI - 1e-6 {
                return Err(Error::refused("an outline that turns back in a corner"));
            }
            if by > SAME {
                let round = Round { centre: down(piece.end_point()), radius: 0.0 };
                items.push(Item::Turn { turn: [now, now + by], round });
                now += by;
            }
        }
    }
    Ok(Outline { items, closed })
}

fn ends(items: &[Item]) -> Result<[f64; 2]> {
    let turn = |item: &Item| match item {
        Item::Side { turn, .. } => [*turn; 2],
        Item::Turn { turn, .. } => *turn,
    };
    match (items.first(), items.last()) {
        (Some(first), Some(last)) => Ok([turn(first)[0], turn(last)[1]]),
        _ => Err(Error::broken("an outline without pieces")),
    }
}

/// The closed upper outline from this direction on, once round. A side that runs there is divided at `share`, as that of the
/// lower one is.
fn turned_to(items: &[Item], start: f64, share: f64) -> Result<Vec<Item>> {
    let [own, _] = ends(items)?;
    let shift = -((own - start) / TAU).ceil() * TAU;
    let mut found = Vec::new();
    // Twice round holds the whole turn from there on
    for i in 0..3 {
        for item in items {
            let by = shift + f64::from(i) * TAU;
            match *item {
                Item::Side { turn, ends: [a, b] } => {
                    let turn = turn + by;
                    let middle = a + (b - a) * share;
                    if (turn - start).abs() < 1e-7 {
                        // The two halves of a side in which the outline begins follow each other: each its own part
                        found.push(Item::Side { turn: start, ends: [middle, b] });
                    } else if (turn - start - TAU).abs() < 1e-7 {
                        if share > 0.0 {
                            found.push(Item::Side { turn: start + TAU, ends: [a, middle] });
                        }
                    } else if turn > start && turn < start + TAU {
                        found.push(Item::Side { turn, ends: [a, b] });
                    }
                }
                Item::Turn { turn, round } => {
                    let near = |x: f64| {
                        if (x - start).abs() < 1e-7 {
                            start
                        } else if (x - start - TAU).abs() < 1e-7 {
                            start + TAU
                        } else {
                            x
                        }
                    };
                    let turn = [near(turn[0] + by).max(start), near(turn[1] + by).min(start + TAU)];
                    if turn[1] - turn[0] > SAME {
                        found.push(Item::Turn { turn, round });
                    }
                }
            }
        }
    }
    Ok(found)
}

/// One side of the closed outline that is given in two halves, because it begins in the middle, becomes whole again.
fn whole(mut items: Vec<Item>) -> (Vec<Item>, f64) {
    if let [Item::Side { turn: a, ends: one }, .., Item::Side { turn: b, ends: two }] = items[..]
        && (b - a - TAU).abs() < 1e-7
    {
        let (first, last) = ((one[1] - one[0]).length(), (two[1] - two[0]).length());
        items.pop();
        items[0] = Item::Side { turn: a, ends: [two[0], one[1]] };
        return (items, last / (first + last));
    }
    (items, 0.0)
}

/// The parts between two outlines of the same turns.
fn matched(lower: &[Item], upper: &[Item]) -> Result<Vec<Part>> {
    let mut parts = Vec::new();
    let (mut i, mut j) = (0, 0);
    let mut now = ends(lower)?[0].min(ends(upper)?[0]);
    let mut last = [None, None];
    let place = |item: Option<&Item>, now: f64, last: Option<Vec2>| match item {
        Some(Item::Side { ends, .. }) => Some(ends[0]),
        Some(Item::Turn { round, .. }) => Some(round.at(now)),
        None => last,
    };
    // Every step ends a piece of one of the two
    for _ in 0..=2 * (lower.len() + upper.len()) {
        let (a, b) = (lower.get(i), upper.get(j));
        let here = [place(a, now, last[0]), place(b, now, last[1])];
        let [Some(p), Some(q)] = here else { return Err(Error::broken("an outline without a place")) };
        let side = |item: Option<&Item>, at: Vec2| match item {
            Some(Item::Side { turn, ends }) if (*turn - now).abs() < 1e-6 => (true, *ends),
            _ => (false, [at; 2]),
        };
        let ((one, lower_ends), (two, upper_ends)) = (side(a, p), side(b, q));
        if one || two {
            parts.push(Part::Flat { turn: now, lower: lower_ends, upper: upper_ends });
            i += usize::from(one);
            j += usize::from(two);
            last = [Some(lower_ends[1]), Some(upper_ends[1])];
            continue;
        }
        match (a, b) {
            (Some(Item::Turn { turn: s, round: one }), Some(Item::Turn { turn: t, round: two })) => {
                let next = s[1].min(t[1]);
                // Two corners that differ by a rounding error of their directions
                if next - now > 1e-8 {
                    parts.push(Part::Round { turn: [now, next], lower: *one, upper: *two });
                }
                last = [Some(one.at(s[1])), Some(two.at(t[1]))];
                i += usize::from(s[1] - next < 1e-8);
                j += usize::from(t[1] - next < 1e-8);
                now = next;
            }
            (None, None) => return Ok(parts),
            _ => break,
        }
    }
    Err(Error::broken("two outlines that do not turn alike"))
}

impl LoftedFlange {
    /// The parts of the surface between the outlines, without the gap at the seam.
    pub(super) fn chain(&self) -> Result<Chain> {
        self.check()?;
        let (lower, upper) = (outline(&self.lower)?, outline(&self.upper)?);
        if lower.closed != upper.closed {
            return Err(Error::refused("one outline of the lofted flange is closed and the other one open"));
        }
        let (mut one, mut two) = (lower.items, upper.items);
        if lower.closed {
            let (whole_one, share) = whole(one.clone());
            let start = ends(&whole_one)?[0];
            (one, two) = (turned_to(&whole_one, start, share)?, turned_to(&whole(two).0, start, share)?);
        } else {
            // At its ends an open outline stands still while the other one turns on
            let (a, b) = (ends(&one)?, ends(&two)?);
            let shift = ((a[0] - b[0]) / TAU).round() * TAU;
            for item in &mut two {
                match item {
                    Item::Side { turn, .. } => *turn += shift,
                    Item::Turn { turn, .. } => *turn = turn.map(|x| x + shift),
                }
            }
            let b = b.map(|x| x + shift);
            let range = [a[0].min(b[0]), a[1].max(b[1])];
            if range[1] - range[0] > TAU - 1e-6 || (a[0] - b[0]).abs() > FRAC_PI_2 || (a[1] - b[1]).abs() > PI {
                return Err(Error::refused("the two open outlines do not run the same way"));
            }
            for items in [&mut one, &mut two] {
                let own = ends(items)?;
                let at = |item: &Item, end: usize| match item {
                    Item::Side { ends, .. } => ends[end],
                    Item::Turn { turn, round } => round.at(turn[end]),
                };
                let places = [at(&items[0], 0), at(&items[items.len() - 1], 1)];
                let stay = |centre: Vec2, turn: [f64; 2]| Item::Turn { turn, round: Round { centre, radius: 0.0 } };
                if own[0] - range[0] > SAME {
                    items.insert(0, stay(places[0], [range[0], own[0]]));
                }
                if range[1] - own[1] > SAME {
                    items.push(stay(places[1], [own[1], range[1]]));
                }
            }
        }
        let mut parts = matched(&one, &two)?;
        if let LoftStyle::Facets(angle) = self.style {
            parts = faceted(&parts, angle);
        }
        if lower.closed && self.gap > 0.0 {
            let last = parts.len() - 1;
            parts[0] = shortened(&parts[0], self.gap / 2.0, true)?;
            parts[last] = shortened(&parts[last], self.gap / 2.0, false)?;
        }
        Ok(Chain { parts, closed: lower.closed })
    }
}

/// Chords in place of arcs. Around a line between two corners there is nothing to fill: it becomes a crease.
fn faceted(parts: &[Part], angle: f64) -> Vec<Part> {
    let mut found = Vec::new();
    for part in parts {
        match *part {
            Part::Flat { .. } => found.push(*part),
            Part::Round { turn: [from, to], lower, upper } if lower.radius > 0.0 || upper.radius > 0.0 => {
                let steps = ((to - from) / angle - 1e-9).ceil().max(1.0) as usize;
                let at = |k: usize| from + (to - from) * k as f64 / steps as f64;
                for k in 0..steps {
                    let (a, b) = (at(k), at(k + 1));
                    let chord = |round: Round| [round.at(a), round.at(b)];
                    found.push(Part::Flat { turn: (a + b) / 2.0, lower: chord(lower), upper: chord(upper) });
                }
            }
            Part::Round { .. } => {}
        }
    }
    found
}

/// The part without what lies nearer than `by` to its beginning or its end, measured on the longer of its two outlines.
fn shortened(part: &Part, by: f64, first: bool) -> Result<Part> {
    let short = || {
        Error::refused(
            "the seam is wider than the part in which it lies: let the lower outline begin in the middle of a side",
        )
    };
    match *part {
        Part::Flat { turn, lower, upper } => {
            let longest = (lower[1] - lower[0]).length().max((upper[1] - upper[0]).length());
            let share = by / longest;
            if !(share < 1.0 - 1e-6) {
                return Err(short());
            }
            let cut = |[a, b]: [Vec2; 2]| if first { [a + (b - a) * share, b] } else { [a, b + (a - b) * share] };
            Ok(Part::Flat { turn, lower: cut(lower), upper: cut(upper) })
        }
        Part::Round { turn: [from, to], lower, upper } => {
            // The chord 2 r sin(x / 2) of the larger arc
            let radius = lower.radius.max(upper.radius);
            let half = by / (2.0 * radius);
            if !(half < 1.0) || 2.0 * half.asin() > to - from - 1e-6 {
                return Err(short());
            }
            let x = 2.0 * half.asin();
            Ok(Part::Round { turn: if first { [from + x, to] } else { [from, to - x] }, lower, upper })
        }
    }
}

impl Part {
    /// The direction of the outlines in a flat part.
    pub(super) fn way(turn: f64) -> num::Vec3 {
        super::raised(heading(turn), 0.0)
    }
}
