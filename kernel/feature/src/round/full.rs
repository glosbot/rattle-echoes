// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The full round: a round face that touches three groups of faces and takes the place of the middle one.

use super::rule::known;
use super::three::{Kind, Rest, Wall, arc, rest};
use super::weld::{Item, Stretch, weld};
use super::{missing, on_face};
use crate::chamfer::edges::Sight;
use crate::faces::gap;
use crate::faces::parts::{Parts, Side};
use body::{Body, Shapes, Topology};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// The middle faces go away. In their place lies the round face of the ball that touches all three groups at once: `side`,
/// `middle` and `other`. Its radius follows from the faces, and it may change along the way.
///
/// - Between three planes it is half a cylinder, or less, or a part of a cone where the planes are not parallel to one
///   line; on the rim of a round wall it is a half of a ring; along other faces a spline surface that follows the ball to
///   0.000001 mm.
/// - The faces of a group may go on into each other, as the walls of a rounded frame. Where the sides on both hands turn
///   with a sharp edge, two round faces meet in a mitre.
/// - The middle may be the top of a wall, which loses material, or the floor of a groove, which gets some.
/// - The middle either goes all around, with one group along each of its two borders, or it has two ends. There the faces
///   that stand across, flat or round, cut the round face off.
///
/// Refused: a face in two groups; a middle that does not hang together or has a hole; sides that the ball does not reach,
/// because they end before; a step that would cross itself. Missing: a side that turns with a sharp edge where the other
/// one does not.
pub fn full_round(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    side: &[u32],
    middle: &[u32],
    other: &[u32],
) -> Result<Body> {
    for group in [side, middle, other] {
        known(topology, group)?;
    }
    let twice = |one: &[u32], two: &[u32]| one.iter().find(|face| two.contains(face)).copied();
    if let Some(face) = twice(side, middle).or_else(|| twice(side, other)).or_else(|| twice(middle, other)) {
        return Err(Error::argument(format!("face {face} is in two groups")));
    }
    if !body.solid {
        return Err(missing("a full round on a surface body"));
    }
    let parts = Parts::new(shapes, body, topology)?;
    let group: BTreeSet<usize> = middle.iter().map(|face| *face as usize).collect();
    if gap::groups(&parts, &group).len() != 1 {
        return Err(Error::refused("the middle faces of a full round do not hang together"));
    }
    let run = Run::new(shapes, &parts, topology, &group, [side, other])?;
    let stretches = run.stretches()?;
    let reaches = |stretch: &Stretch| {
        let rest = run.at(stretch, (stretch.from[0] + stretch.to[0]) * 0.5)?;
        for (k, item) in [(0, &run.sides[0][stretch.at[0]]), (2, &run.sides[1][stretch.at[1]])] {
            if !on_face(body, topology, item.face as u32, rest.touch[k]) {
                return Err(Error::refused(format!(
                    "a ball with a radius of {:.3} mm touches face {} where it has ended",
                    rest.radius, item.face
                )));
            }
        }
        Ok(())
    };
    stretches.iter().try_for_each(reaches)?;
    weld(&run, &stretches)?.body(shapes)
}

/// The borders of the middle with both groups, seen along the way of the ball: it goes as the middle walks its border
/// with the first group.
pub(super) struct Run<'a> {
    pub parts: &'a Parts,
    /// The pieces of the border along the first and along the other group, in the order of the way.
    pub sides: [Vec<Item>; 2],
    /// The way comes back to where it began.
    pub closed: bool,
    /// The faces across at the beginning and at the end of an open way.
    pub ends: Option<[Item; 2]>,
    /// -1 where the ball lies in the material, 1 where it lies in the air.
    pub sign: f64,
    walls: Vec<Option<Wall<'a>>>,
}

/// How far a stretch may go on beyond the piece of the border that guides it, in lengths of that piece.
const BEYOND: f64 = 1.5;
/// So many places are looked at on the way to the end of a stretch.
const LOOKS: u32 = 96;

impl<'a> Run<'a> {
    fn new(
        shapes: &Shapes,
        parts: &'a Parts,
        topology: &Topology,
        middle: &BTreeSet<usize>,
        groups: [&[u32]; 2],
    ) -> Result<Run<'a>> {
        let owners = parts.owners();
        let owner = |side: Side| owners.get(&side).map(|owner| owner.0).ok_or_else(|| Error::broken("a lonely edge"));
        let item = |side: Side| -> Result<(Option<usize>, Item)> {
            let face = owner(side.back())?;
            let group = groups.iter().position(|group| group.contains(&(face as u32)));
            Ok((group, Item { side, face, middle: owner(side)? }))
        };
        let mut borders = Vec::new();
        for ring in gap::rings(parts, middle)? {
            borders.push(ring.gone.iter().map(|side| item(*side)).collect::<Result<Vec<_>>>()?);
        }
        let of = |border: &[(Option<usize>, Item)], group: Option<usize>| -> Vec<Item> {
            border.iter().filter(|(own, _)| *own == group).map(|(_, item)| *item).collect()
        };
        let odd = || {
            Error::refused(
                "the middle of a full round has to lie between the two other groups: one along each of its two borders, \
                 or both along its only border, with one face across at each end",
            )
        };
        let (mut sides, ends) = match &mut borders[..] {
            [border] => {
                // Begins with the first group behind an end
                let count = border.len();
                let begins = |at: &usize| border[*at].0 == Some(0) && border[(at + count - 1) % count].0 != Some(0);
                let first = (0..count).find(begins).ok_or_else(odd)?;
                border.rotate_left(first);
                let order: Vec<Option<usize>> = border.iter().map(|(group, _)| *group).collect();
                let mut runs = order.clone();
                runs.dedup();
                if runs != [Some(0), None, Some(1), None] {
                    return Err(odd());
                }
                let across = of(border, None);
                let &[last, begin] = &across[..] else {
                    return Err(missing("a full round that ends at several faces side by side"));
                };
                ([of(border, Some(0)), of(border, Some(1))], Some([begin, last]))
            }
            [one, two] => {
                let whole = |border: &[(Option<usize>, Item)], group: usize| {
                    border.iter().all(|(own, _)| *own == Some(group)).then(|| of(border, Some(group)))
                };
                let sides = match (whole(one, 0), whole(two, 1), whole(one, 1), whole(two, 0)) {
                    (Some(a), Some(c), _, _) | (_, _, Some(c), Some(a)) => [a, c],
                    _ => return Err(odd()),
                };
                (sides, None)
            }
            _ => return Err(odd()),
        };
        // The middle walks its border with the other group against the way
        sides[1].reverse();
        let mut outer = None;
        for item in sides.iter().flatten() {
            let edge = item.side.edge as u32;
            let curve = &topology.edges[item.side.edge].curve;
            let sight = Sight::new(shapes, topology, edge, (curve.start + curve.end) * 0.5)?;
            if sight.smooth() {
                return Err(Error::refused(format!(
                    "face {} goes on into the middle of a full round without an edge",
                    item.face
                )));
            }
            if *outer.get_or_insert(sight.outer()) != sight.outer() {
                return Err(Error::refused(
                    "the middle of a full round has an outer edge on one side and an inner one",
                ));
            }
        }
        let walls = parts.faces.iter().map(|face| face.as_ref().map(|face| Wall::new(&face.surface, face.flipped)));
        let sign = if outer == Some(true) { -1.0 } else { 1.0 };
        Ok(Run { parts, sides, closed: ends.is_none(), ends, sign, walls: walls.collect() })
    }

    pub fn surface(&self, face: usize) -> Result<&'a Surface> {
        Ok(&self.parts.face(face)?.surface)
    }

    fn wall(&self, face: usize) -> Result<&Wall<'a>> {
        self.walls.get(face).and_then(Option::as_ref).ok_or_else(|| Error::broken("a face that is gone"))
    }

    /// The curve of a piece of the border, in the direction in which the middle walks it.
    fn curve(&self, item: &Item) -> Result<Segment> {
        let curve = self.parts.edges[item.side.edge].curve.as_ref();
        let curve = curve.ok_or_else(|| Error::broken("an edge without a curve"))?;
        Ok(if item.side.forward { curve.clone() } else { curve.reversed() })
    }

    /// The place on a guide at a part of it, and the way there. Beyond the ends of a spline it goes straight on.
    fn guide(&self, item: &Item, part: f64) -> Result<(Vec3, Vec3)> {
        let curve = self.curve(item)?;
        let whole = curve.end - curve.start;
        let endless = !matches!(curve.curve, geom::Curve::Spline(_));
        let own = if endless { part } else { part.clamp(0.0, 1.0) };
        let slope = curve.curve.derivatives(curve.start + whole * own)[1] * whole;
        let along = slope.unit().ok_or_else(|| Error::broken("an edge stands still"))?;
        Ok((curve.curve.point(curve.start + whole * own) + slope * (part - own), along))
    }

    /// The ball at a part of the guide of a stretch.
    pub fn at(&self, stretch: &Stretch, part: f64) -> Result<Rest> {
        let item = &self.sides[0][stretch.at[0]];
        let other = &self.sides[1][stretch.at[1]];
        let (on, along) = self.guide(item, part)?;
        let across = self.curve(other)?;
        let opposite = across.curve.point(across.nearest(on));
        let way = opposite - on;
        let way = way - along * way.dot(along);
        let out = self.parts.outwards(stretch.middle, on).ok_or_else(|| Error::broken("a face without a normal"))?;
        let half = way.length() * 0.5;
        let centre = on + way * 0.5 + out * (self.sign * half);
        let walls = [self.wall(item.face)?, self.wall(stretch.middle)?, self.wall(other.face)?];
        let lost = || {
            Error::refused(format!(
                "no ball touches the faces {}, {} and {} at once near {}",
                item.face,
                stretch.middle,
                other.face,
                crate::faces::parts::place(on)
            ))
        };
        let found = rest(&walls, self.sign, (centre, half), (on, along)).ok_or_else(lost)?;
        // A ball far away touches the same surfaces somewhere else
        if (found.centre - centre).length() > 20.0 * half { Err(lost()) } else { Ok(found) }
    }

    pub fn kind(&self, stretch: &Stretch) -> Result<Kind> {
        let [one, two] = [0, 1].map(|k| self.sides[k][stretch.at[k]].face);
        Ok(Kind::new([self.surface(one)?, self.surface(stretch.middle)?, self.surface(two)?]))
    }

    /// The part of the guide, behind `from`, at which something about the ball becomes 0.
    fn event(&self, stretch: &Stretch, from: f64, off: &dyn Fn(&Rest, f64) -> f64) -> Result<Option<f64>> {
        let step = BEYOND / f64::from(LOOKS);
        // The place itself may lie a little before or behind the beginning
        let mut before: Option<(f64, f64)> = None;
        for k in 0..=LOOKS {
            let part = from - 1e-6 + step * f64::from(k);
            let Ok(ball) = self.at(stretch, part) else { continue };
            let value = off(&ball, part);
            if let Some((mut low, last)) = before
                && last < 0.0
                && value >= 0.0
            {
                let mut high = part;
                for _ in 0..60 {
                    let middle = (low + high) * 0.5;
                    if middle <= low || middle >= high {
                        break;
                    }
                    if off(&self.at(stretch, middle)?, middle) < 0.0 { low = middle } else { high = middle }
                }
                return Ok(Some(high));
            }
            before = Some((part, value));
        }
        Ok(None)
    }

    /// How far a touched place lies behind an edge, along the way at a part of the guide.
    fn behind(&self, stretch: &Stretch, edge: usize, touch: Vec3, part: f64) -> f64 {
        let along = self.guide(&self.sides[0][stretch.at[0]], part).map_or(Vec3::ZERO, |guide| guide.1);
        let Some(curve) = &self.parts.edges[edge].curve else { return -1.0 };
        // The edge goes on in its shape, because the ball may touch beside its end
        let near = match curve.curve {
            geom::Curve::Spline(_) => curve.nearest(touch),
            _ => curve.curve.nearest(touch),
        };
        (touch - curve.curve.point(near)).dot(along)
    }

    /// The edges that end at the corner behind the i-th piece on one side: the one between the two faces there, and the one
    /// between two faces of the middle.
    pub fn seams(&self, k: usize, i: usize) -> Result<[Option<usize>; 2]> {
        let items = &self.sides[k];
        if i + 1 >= items.len() && !self.closed {
            return Ok([None; 2]);
        }
        let (one, two) = (&items[i], &items[(i + 1) % items.len()]);
        if items.len() == 1 {
            return Ok([None; 2]);
        }
        // The way runs against the walk of the middle on the other side
        let corner = if k == 0 { self.parts.to(one.side) } else { self.parts.from(one.side) };
        let owners = self.parts.owners();
        let find = |faces: [usize; 2]| {
            if faces[0] == faces[1] {
                return Ok(None);
            }
            let here = (0..self.parts.edges.len()).find(|edge| {
                let own = &self.parts.edges[*edge];
                let of = |forward| owners.get(&Side { edge: *edge, forward }).map(|owner| owner.0);
                (own.start == corner || own.end == corner)
                    && matches!((of(true), of(false)), (Some(a), Some(b)) if [a, b] == faces || [b, a] == faces)
            });
            here.map(Some).ok_or_else(|| missing("a full round along sides with another face between them"))
        };
        Ok([find([one.face, two.face])?, find([one.middle, two.middle])?])
    }

    fn sharp(&self, seam: usize, faces: [usize; 2]) -> bool {
        !self.parts.smooth(seam, faces)
    }

    /// All stretches of the way, each with the same three faces.
    fn stretches(&self) -> Result<Vec<Stretch>> {
        let mut now = Stretch {
            at: [0, 0],
            middle: self.sides[0][0].middle,
            from: [0.0; 2],
            to: [0.0; 2],
            mitre: false,
            whole: false,
        };
        if self.closed {
            // Begins in the middle of a piece, opposite to the nearest one
            let (on, _) = self.guide(&self.sides[0][0], 0.5)?;
            let mut nearest = f64::INFINITY;
            for (j, item) in self.sides[1].iter().enumerate() {
                let curve = self.curve(item)?;
                let gap = (curve.curve.point(curve.nearest(on)) - on).length();
                if gap < nearest {
                    (nearest, now.at[1]) = (gap, j);
                }
            }
            now.from = [0.5; 2];
        } else if let Some([begin, _]) = self.ends {
            now.from = self.across(&now, begin.face, -0.75, -1.0)?;
        }
        let first = now;
        let mut found = Vec::new();
        for _ in 0..4 * (self.sides[0].len() + self.sides[1].len()) + 4 {
            let part = now.from[0].max(now.from[1]);
            let [one, middle] = self.seams(0, now.at[0])?;
            let [two, other_middle] = self.seams(1, now.at[1])?;
            // A seam of the middle that lies behind already does not come again
            let of_middle = |seam: Option<usize>| {
                seam.filter(|edge| {
                    let owners = self.parts.owners();
                    [true, false].iter().any(|forward| {
                        owners.get(&Side { edge: *edge, forward: *forward }).is_some_and(|own| own.0 == now.middle)
                    })
                })
            };
            let middle = of_middle(middle).or(of_middle(other_middle));
            let when = |seam: Option<usize>, k: usize| match seam {
                Some(edge) => self.event(&now, part, &|ball, at| self.behind(&now, edge, ball.touch[k], at)),
                None => Ok(None),
            };
            let events = [when(one, 0)?, when(middle, 1)?, when(two, 2)?];
            let least = events.iter().flatten().copied().fold(f64::INFINITY, f64::min);
            let ends_here = self.closed && now.at == first.at && !found.is_empty() && least > 0.5;
            if ends_here || (self.closed && least == f64::INFINITY && found.is_empty()) {
                if found.is_empty() {
                    // Nothing changes all the way around
                    return Ok(vec![Stretch { from: [0.0; 2], to: [1.0; 2], whole: true, ..now }]);
                }
                let begin: &mut Stretch = &mut found[0];
                begin.from = now.from;
                return Ok(found);
            }
            if least == f64::INFINITY {
                let Some([_, last]) = self.ends else {
                    return Err(missing("a full round whose sides do not end where the opposite ones do"));
                };
                if now.at != [self.sides[0].len() - 1, self.sides[1].len() - 1] {
                    return Err(missing("a full round whose sides do not end where the opposite ones do"));
                }
                now.to = self.across(&now, last.face, part, 1.0)?;
                found.push(now);
                return Ok(found);
            }
            let faces = |k: usize| {
                let (items, i) = (&self.sides[k], now.at[k]);
                [items[i].face, items[(i + 1) % items.len()].face]
            };
            let sharp = [(one, 0), (two, 1)].map(|(seam, k)| seam.is_some_and(|seam| self.sharp(seam, faces(k))));
            let together = |event: Option<f64>| event.is_some_and(|at| at - least < 1e-6);
            let mut next = now;
            let step = |next: &mut Stretch, k: usize| {
                next.at[k] = (next.at[k] + 1) % self.sides[k].len();
            };
            if sharp[0] && together(events[0]) || sharp[1] && together(events[2]) {
                // Both sides turn sharply here, or there is no mitre between them
                let (true, true, [Some(a), Some(c)]) = (sharp[0], sharp[1], [events[0], events[2]]) else {
                    return Err(missing("a full round along sides of which only one turns with a sharp edge"));
                };
                (now.to, now.mitre) = ([a, c], true);
                step(&mut next, 0);
                step(&mut next, 1);
                if middle.is_some() {
                    next.middle = self.sides[0][next.at[0]].middle;
                }
                next.mitre = false;
                let begin = |seam: Option<usize>, k: usize| -> Result<f64> {
                    let edge = seam.ok_or_else(|| Error::broken("a mitre without an edge"))?;
                    let at = self.event(&next, -0.6, &|ball, at| self.behind(&next, edge, ball.touch[k], at))?;
                    at.ok_or_else(|| missing("a full round along sides that are shorter than its ball"))
                };
                next.from = [begin(one, 0)?, begin(two, 2)?];
            } else {
                now.to = [least; 2];
                next.from = [least; 2];
                if together(events[1]) {
                    let seam = middle.ok_or_else(|| Error::broken("a seam that is not there"))?;
                    let owners = self.parts.owners();
                    let own = [true, false].map(|forward| owners.get(&Side { edge: seam, forward }).map(|own| own.0));
                    let other = own.into_iter().flatten().find(|face| *face != now.middle);
                    next.middle = other.ok_or_else(|| Error::broken("a seam inside of one face"))?;
                }
                if together(events[2]) {
                    step(&mut next, 1);
                } else if together(events[1]) && two.is_none() && other_middle.is_some() {
                    // The same face on this side goes on beside the next face of the middle
                    step(&mut next, 1);
                }
                if together(events[0]) || together(events[1]) && one.is_none() && self.seams(0, now.at[0])?[1].is_some()
                {
                    step(&mut next, 0);
                    // The same ball, seen from the next piece of the border
                    let ball = self.at(&now, least)?;
                    let off = |rest: &Rest, at: f64| {
                        let way = self.guide(&self.sides[0][next.at[0]], at).map_or(Vec3::ZERO, |own| own.1);
                        (rest.centre - ball.centre).dot(way)
                    };
                    let begin = self.event(&next, -0.6, &off)?;
                    let begin =
                        begin.ok_or_else(|| missing("a full round along sides that are shorter than its ball"))?;
                    next.from = [begin; 2];
                }
            }
            if now.to[0] <= now.from[0] || now.to[1] <= now.from[1] {
                return Err(missing("a full round along sides that are shorter than its ball"));
            }
            found.push(now);
            now = next;
        }
        Err(Error::broken("the way of a full round does not come to its end"))
    }

    /// The parts of the guide at which the touched places of both sides come through a face across the way.
    fn across(&self, stretch: &Stretch, face: usize, from: f64, turn: f64) -> Result<[f64; 2]> {
        let wall = self.wall(face)?;
        let find = |k: usize| {
            let at = self.event(stretch, from, &|ball, _| turn * wall.out(ball.touch[k]))?;
            at.ok_or_else(|| {
                Error::refused(format!("a full round does not reach face {face} at its end between its two sides"))
            })
        };
        Ok([find(0)?, find(2)?])
    }

    /// The border on a face across, from the first group to the other one.
    pub fn end_curve(&self, stretch: &Stretch, own: &Surface, face: usize, parts: [f64; 2]) -> Result<Segment> {
        let [one, two] = [self.at(stretch, parts[0])?, self.at(stretch, parts[1])?];
        let across = self.surface(face)?;
        if (one.centre - two.centre).length() < 1e-9 {
            let arc = arc(&one)?;
            let on = |part: f64| across.nearest(arc.curve.point(arc.end * part)).distance.abs() < 1e-9;
            if [0.25, 0.5, 0.75].into_iter().all(on) {
                return Ok(arc);
            }
        }
        let near = self.at(stretch, (parts[0] + parts[1]) * 0.5)?.touch[1];
        self.common([own, across], [one.touch[0], two.touch[2]], near)
    }

    /// The curve on two surfaces between two places, near a third.
    pub fn common(&self, surfaces: [&Surface; 2], [from, to]: [Vec3; 2], near: Vec3) -> Result<Segment> {
        let ways = self.parts.room.ways(surfaces[0], surfaces[1], from, to, false, near);
        let way = ways.into_iter().find(|way| way.len() == 1).and_then(|mut way| way.pop());
        way.ok_or_else(|| {
            let at = crate::faces::parts::place(near);
            missing(&format!("a full round whose border at its end is not found near {at}"))
        })
    }
}
