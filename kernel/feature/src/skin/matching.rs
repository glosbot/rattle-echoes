// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::centre::seen;
use super::curves::FOLLOW;
use super::joints::{by_hand, onto_edge, uneven};
use super::pins::{Pin, from_rails, place_joints, split};
use super::ring::{Outline, Ring, Side};
use super::start::{self, least_twist};
use super::turned;
use crate::checks::missing;
use geom::Curve;
use num::{Error, Matrix, Result, Vec3};

/// What belongs together of one border in all sections.
pub(crate) struct Track {
    pub stops: Vec<Stop>,
    pub strips: Vec<Strip>,
    /// Where rails lie, in the order of the strips.
    pub pins: Vec<Pin>,
    /// The outline is closed, so behind the last strip comes the first one again.
    pub closed: bool,
    /// The skin leads back to its first section, and strip k goes on there as strip k + turn. The first section then
    /// stands behind the last one once more, so `stops` has one more than there are sections.
    pub turn: Option<usize>,
    /// The caller joined the outlines by hand. Then even two circles turn against each other when these lines say so.
    pub is_joined: bool,
}

pub(crate) enum Stop {
    Point(Vec3),
    Ring(Ring),
}

/// The part of a skin between two lines that run through all sections.
pub(crate) struct Strip {
    /// Where it begins and ends in each section, as lengths along the ring. At a point both are 0.
    pub ends: Vec<(f64, f64)>,
    /// Its part of u, which runs from 0 to 1 around the outline.
    pub share: f64,
    pub joint: Joint,
}

/// How a strip meets the one before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Joint {
    /// It goes on smoothly in every section.
    Smooth,
    /// They are two faces, which touch without a corner somewhere.
    Touch,
    Corner,
}

/// A section that is walked in the same sense as the others.
pub(super) struct Faced<'a> {
    pub outline: &'a Outline,
    pub rings: Vec<Ring>,
    pub normal: Vec3,
    pub middles: Vec<Vec3>,
    /// The axes of the plane that a centre line carries along, in this section.
    axes: Option<Matrix>,
}

impl Faced<'_> {
    /// A direction in this section as it arrives in another one: along the centre line, or without a twist.
    pub fn carry(&self, to: &Faced, v: Vec3) -> Vec3 {
        match (&self.axes, &to.axes) {
            (Some(from), Some(to)) => to.vector(seen(from, v)),
            _ => turned(self.normal, to.normal, v),
        }
    }
}

/// What the caller says about the lines from section to section.
pub(crate) struct Given<'a> {
    /// The points of each rail in all sections, for each border.
    pub rails: &'a [Vec<Vec<Vec3>>],
    /// The same for the lines that join corners by hand.
    pub joined: &'a [Vec<Vec<Vec3>>],
    /// Strips stay faces of their own.
    pub divided: bool,
    pub along: &'a Along,
}

/// What a guide says about the sections.
#[derive(Default)]
pub(crate) struct Along {
    /// Its direction in each of them. Empty without a guide.
    pub ways: Vec<Vec3>,
    /// The axes of the plane that a bent centre line carries along. Empty without one.
    pub axes: Vec<Matrix>,
}

impl Track {
    /// A strip that is only a point in a section.
    pub fn is_shut(&self, section: usize, strip: usize) -> bool {
        let (from, to) = self.strips[strip].ends[section];
        to <= from
    }

    /// Is a strip a point in some section, other than one where all are?
    fn shuts(&self, strip: usize) -> bool {
        (0..self.stops.len()).any(|i| matches!(self.stops[i], Stop::Ring(_)) && self.is_shut(i, strip))
    }

    /// A point of a strip in a section, in the coordinates of the component, and the way it moves there per share.
    pub fn at(&self, section: usize, strip: usize, share: f64) -> (Vec3, Vec3) {
        self.beside(section, strip, share, if share < 0.5 { Side::Ahead } else { Side::Behind })
    }

    /// The same where a piece of the outline may end: `side` chooses the one ahead or the one behind.
    pub fn beside(&self, section: usize, strip: usize, share: f64, side: Side) -> (Vec3, Vec3) {
        match &self.stops[section] {
            Stop::Point(point) => (*point, Vec3::ZERO),
            Stop::Ring(ring) => {
                let (from, to) = self.strips[strip].ends[section];
                let (point, way) = ring.place_at(from + (to - from) * share, side);
                (point, way * (to - from))
            }
        }
    }
}

/// The number of borders, which is the same in all sections but points.
pub(crate) fn borders(outlines: &[Outline], around: bool) -> Result<usize> {
    let count = outlines.iter().map(|outline| outline.rings.len()).max().unwrap_or(0);
    let last = outlines.len() - 1;
    for (i, outline) in outlines.iter().enumerate() {
        let rings = outline.rings.len();
        if rings == 0 && (around || (i != 0 && i != last)) {
            return Err(Error::refused("a skin can shrink to a point only at its ends"));
        }
        if rings == 0 && count > 1 {
            return Err(Error::refused("a skin with holes cannot shrink to a point"));
        }
        if outline.is_edge && count > 1 {
            return Err(Error::refused("a skin with holes cannot shrink to an edge"));
        }
        if rings != 0 && rings != count {
            return Err(Error::refused(format!("one section has {rings} borders and another one {count}")));
        }
    }
    Ok(count)
}

/// Finds out what belongs together. `around` says that the first section follows the last one again.
pub(crate) fn tracks(outlines: &[Outline], around: bool, given: &Given) -> Result<Vec<Track>> {
    let (count, last) = (borders(outlines, around)?, outlines.len() - 1);
    let faced = faced(outlines, given.along)?;
    if around && count > 2 {
        // Behind the last section the holes have to be those of the first one again
        let (first, before) = (&faced[0], &faced[last]);
        let mut next = Faced {
            outline: first.outline,
            rings: first.rings.clone(),
            normal: first.normal,
            middles: first.middles.clone(),
            axes: first.axes,
        };
        sort_holes(before, &mut next);
        if next.middles != first.middles {
            return Err(missing("a closed loft whose holes come back in each other's places"));
        }
    }
    (0..count).map(|ring| track(&faced, ring, around, given)).collect()
}

/// For lines with a point in each section: the border on which each of them lies, as places in the order of the tracks.
/// All of its points are on the same one; `name` is what errors call them.
pub(crate) fn owners(outlines: &[Outline], lines: &[Vec<Vec3>], along: &Along, name: &str) -> Result<Vec<usize>> {
    let faced = faced(outlines, along)?;
    let owner = |(i, points): (usize, &Vec<Vec3>)| {
        let mut owner = None;
        for (k, (section, point)) in faced.iter().zip(points).enumerate() {
            let away = |ring: &Ring| ring.nearest(*point).1;
            let Some(own) =
                (0..section.rings.len()).min_by(|&a, &b| away(&section.rings[a]).total_cmp(&away(&section.rings[b])))
            else {
                continue;
            };
            let off = away(&section.rings[own]);
            if off > FOLLOW {
                return Err(Error::refused(format!("{name} {} misses section {} by {off:.6} mm", i + 1, k + 1)));
            }
            if *owner.get_or_insert(own) != own {
                return Err(Error::refused(format!("{name} {} goes from one border to another one", i + 1)));
            }
        }
        owner.ok_or_else(|| Error::broken("a loft without an outline"))
    };
    lines.iter().enumerate().map(owner).collect()
}

/// All sections walked in one sense, their holes in one order. The directions of a guide
/// say the sense best: after half a turn the straight way from one section to the next lies in the planes of both.
fn faced<'a>(outlines: &'a [Outline], along: &Along) -> Result<Vec<Faced<'a>>> {
    let mut result: Vec<Faced> = Vec::new();
    for (i, outline) in outlines.iter().enumerate() {
        let middles = outline.rings.iter().map(Ring::middle).collect();
        let mut next = Faced {
            outline,
            rings: outline.rings.clone(),
            normal: outline.place.z,
            middles,
            axes: along.axes.get(i).copied(),
        };
        if let Some(before) = result.iter().rev().find(|section| !section.rings.is_empty())
            && !next.rings.is_empty()
        {
            let mut wrong = vec![false; next.rings.len()];
            if next.rings[0].closed {
                let way = next.middles[0] - before.middles[0];
                let (leave, enter) = (before.normal.dot(way), next.normal.dot(way));
                let small = 1e-6 * way.length();
                // The outline before this one is the last one, but for a point at the start
                let guided = along.ways.get(i).zip(along.ways.get(i.wrapping_sub(1)));
                let guided = guided.map(|(own, last)| before.normal.dot(*last) * next.normal.dot(*own));
                let sense = if let Some(sense) = guided.filter(|sense| sense.abs() > 1e-6) {
                    sense
                } else if leave.abs() > small && enter.abs() > small {
                    leave * enter
                } else {
                    before.normal.dot(next.normal)
                };
                if sense < 0.0 {
                    next.normal = -next.normal;
                    wrong.fill(true);
                }
            } else {
                for (ring, wrong) in wrong.iter_mut().enumerate() {
                    let ends =
                        |ring: &Ring| [ring.place_at(0.0, Side::Ahead).0, ring.place_at(ring.length, Side::Behind).0];
                    let ([a, b], [c, d]) = (ends(&before.rings[ring]), ends(&next.rings[ring]));
                    *wrong = (c - a).length() + (d - b).length() > (d - a).length() + (c - b).length();
                }
            }
            for (ring, wrong) in next.rings.iter_mut().zip(wrong) {
                if wrong {
                    *ring = ring.reversed();
                }
            }
            if next.rings[0].closed {
                sort_holes(before, &mut next);
            }
        }
        result.push(next);
    }
    Ok(result)
}

/// Each hole belongs to the nearest one of the next section.
fn sort_holes(before: &Faced, next: &mut Faced) {
    for i in 1..next.rings.len() {
        let there = next.middles[0] + before.carry(next, before.middles[i] - before.middles[0]);
        let mut best = i;
        for k in i + 1..next.rings.len() {
            if (next.middles[k] - there).length() < (next.middles[best] - there).length() {
                best = k;
            }
        }
        next.rings.swap(i, best);
        next.middles.swap(i, best);
    }
}

fn track(sections: &[Faced], number: usize, around: bool, given: &Given) -> Result<Track> {
    let full: Vec<&Faced> = sections.iter().filter(|section| !section.rings.is_empty()).collect();
    let touches = |lines: &[Vec<Vec3>]| -> Vec<Vec<f64>> {
        let touch = |points: &Vec<Vec3>| {
            let there = sections.iter().zip(points).filter(|(section, _)| !section.rings.is_empty());
            there.map(|(section, point)| section.rings[number].nearest(*point).0).collect()
        };
        lines.iter().map(touch).collect()
    };
    let (hand, touches) = (touches(&given.joined[number]), touches(&given.rails[number]));
    let has_rails = !touches.is_empty();
    let rings: Vec<&Ring> = full.iter().map(|section| &section.rings[number]).collect();
    let closed = rings[0].closed;
    if rings.iter().any(|ring| ring.closed != closed) {
        return Err(Error::refused("one section is closed and another one is open"));
    }
    let with_edge = full.iter().any(|section| section.outline.is_edge);
    let found = if hand.is_empty() && !with_edge { joints(&rings, around) } else { None };
    // Where the pieces do not simply follow each other, only the places of the joints are known
    let placed = found.is_none();
    let mut joints = found.unwrap_or_else(|| vec![None; rings.len()]);
    let mut count = joints.iter().flatten().map(Vec::len).next().unwrap_or(1);
    let mut starts_and_turns = Vec::new();
    let mut pins = Vec::new();
    let mut turn = 0;
    if placed {
        let plain: Vec<usize> = (0..full.len()).filter(|&i| !full[i].outline.is_edge).collect();
        let own: Vec<&Ring> = plain.iter().map(|&i| rings[i]).collect();
        let mut starts = if hand.is_empty() {
            let own: Vec<&Faced> = plain.iter().map(|&i| full[i]).collect();
            uneven(&own, number)?
        } else {
            by_hand(&rings, &hand, &full.iter().map(|section| section.outline.is_edge).collect::<Vec<bool>>())?
        };
        if with_edge && hand.is_empty() {
            let ends = [0, full.len() - 1].map(|i| full[i].outline.is_edge.then(|| rings[i]));
            onto_edge(&own, &mut starts, ends)?;
        }
        count = starts[0].len() - 1;
        starts_and_turns.extend(starts.into_iter().map(|starts| (starts, 0)));
    } else if has_rails && closed && count == 1 && rings.iter().all(|ring| ring.corners().is_empty()) {
        let (starts, found) = from_rails(&rings, &touches)?;
        (count, pins) = (found.len(), found);
        joints = vec![None; rings.len()];
        starts_and_turns.extend(starts.into_iter().map(|starts| (starts, 0)));
    } else {
        let shares = mean_shares(&rings, &joints, count);
        let (found, back) = starts(&full, number, &joints, &shares, around);
        (starts_and_turns, turn) = (found, back);
        let own: Vec<bool> = joints.iter().map(Option::is_some).collect();
        if has_rails && own.contains(&false) {
            let mut starts: Vec<Vec<f64>> = starts_and_turns.iter().map(|starts| starts.0.clone()).collect();
            place_joints(&rings, &touches, &shares, &own, &mut starts)?;
            starts_and_turns.iter_mut().zip(starts).for_each(|(old, new)| old.0 = new);
        }
    }
    let mut starts = starts_and_turns;
    let mut rings = rings;
    if turn != 0 {
        if has_rails {
            return Err(missing("a closed loft with rails whose outline comes back turned to another corner"));
        }
        rings.push(rings[0]);
        joints.push(joints[0].clone());
        let own = &starts[0].0;
        let length = rings[0].length;
        let back = (0..=count).map(|k| own[(k + turn) % count] + ((k + turn) / count) as f64 * length).collect();
        starts.push((back, turn));
    }

    let mut strips = Vec::new();
    for k in 0..count {
        let ends: Vec<(f64, f64)> = starts.iter().map(|starts| (starts.0[k], starts.0[k + 1])).collect();
        let smooth = |i: usize| match &joints[i] {
            _ if placed => rings[i].goes_on(starts[i].0[k]),
            Some(joints) => rings[i].is_smooth(joints[(k + starts[i].1) % count]),
            None => true,
        };
        let joint = if !closed && k == 0 {
            Joint::Corner
        } else if (0..rings.len()).all(smooth) {
            Joint::Smooth
        } else if (0..rings.len()).any(smooth) {
            Joint::Touch
        } else {
            Joint::Corner
        };
        strips.push(Strip { ends, share: 0.0, joint });
    }
    if has_rails && pins.is_empty() {
        (strips, pins) = split(strips, &rings, &touches)?;
    }
    for strip in &mut strips {
        let share = |(ends, ring): (&(f64, f64), &&Ring)| (ends.1 - ends.0) / ring.length;
        strip.share = strip.ends.iter().zip(&rings).map(share).sum::<f64>() / rings.len() as f64;
        // What comes back turned meets another strip there, so each of them is a face
        if strip.joint == Joint::Smooth && (turn != 0 || given.divided) {
            strip.joint = Joint::Touch;
        }
    }
    // A face that meets itself in an edge would hide it, so an outline with a single corner becomes two faces
    if closed && strips.iter().filter(|strip| strip.joint != Joint::Smooth).count() == 1 {
        if strips.len() == 1 {
            let whole = &strips[0];
            let middle = |ends: &(f64, f64)| (ends.0 + ends.1) / 2.0;
            let half = |ends: Vec<(f64, f64)>, joint| Strip { ends, share: whole.share / 2.0, joint };
            let one = half(whole.ends.iter().map(|ends| (ends.0, middle(ends))).collect(), whole.joint);
            let two = half(whole.ends.iter().map(|ends| (middle(ends), ends.1)).collect(), Joint::Touch);
            strips = vec![one, two];
        } else {
            let corner = strips.iter().position(|strip| strip.joint != Joint::Smooth).unwrap_or(0);
            let other = (corner + strips.len() / 2) % strips.len();
            strips[other].joint = Joint::Touch;
        }
    }
    // The points that the skin shrinks to have no lengths
    let mut stops = Vec::new();
    for (i, section) in sections.iter().enumerate() {
        if section.rings.is_empty() {
            stops.push(Stop::Point(section.outline.place.origin));
            strips.iter_mut().for_each(|strip| strip.ends.insert(i, (0.0, 0.0)));
        } else {
            stops.push(Stop::Ring(section.rings[number].clone()));
        }
    }
    if turn != 0 {
        stops.push(Stop::Ring(sections[0].rings[number].clone()));
    }
    let mut track =
        Track { stops, strips, pins, closed, turn: (turn != 0).then_some(turn), is_joined: !hand.is_empty() };
    // Beside a strip that shuts, its neighbours have an edge with it
    let shut: Vec<bool> = (0..track.strips.len()).map(|k| track.shuts(k)).collect();
    for k in 0..shut.len() {
        let before = if k > 0 || closed { (k + shut.len() - 1) % shut.len() } else { k };
        if (shut[k] || shut[before]) && track.strips[k].joint == Joint::Smooth {
            track.strips[k].joint = Joint::Touch;
        }
    }
    Ok(track)
}

/// For each section the pieces with which strips begin. None where an outline without corners follows the others.
/// Nothing at all when the outlines have different numbers of corners.
fn joints(rings: &[&Ring], around: bool) -> Option<Vec<Option<Vec<usize>>>> {
    let pieces = rings[0].pieces.len();
    let closed = rings[0].closed;
    let corners: Vec<Vec<usize>> =
        rings.iter().map(|ring| if closed { ring.corners() } else { [vec![0], ring.corners()].concat() }).collect();
    let least = if closed { 0 } else { 1 };
    let round = corners.iter().all(|corners| corners.len() == least);
    if rings.iter().all(|ring| ring.pieces.len() == pieces) && !(closed && round && pieces == 1) {
        return Some(vec![Some((0..pieces).collect()); rings.len()]);
    }
    if round {
        // In Fusion's lofts through closed splines the last outline begins where its curve does, and all others follow
        let leader = if around { 0 } else { rings.len() - 1 };
        return Some((0..rings.len()).map(|i| if i == leader || !closed { Some(vec![0]) } else { None }).collect());
    }
    // Outlines of as many pieces belong together piece by piece, also with a smooth one between them
    let mut full = (0..rings.len()).filter(|&i| corners[i].len() > least);
    let first = full.next().map_or(0, |i| rings[i].pieces.len());
    if full.all(|i| rings[i].pieces.len() == first) {
        let whole: Vec<usize> = (0..first).collect();
        return Some(corners.iter().map(|corners| (corners.len() > least).then(|| whole.clone())).collect());
    }
    let mut counts = corners.iter().map(Vec::len).filter(|&count| count > least);
    let first = counts.next();
    if counts.any(|count| Some(count) != first) {
        return None;
    }
    Some(corners.into_iter().map(|corners| (corners.len() > least).then_some(corners)).collect())
}

/// The mean of the parts that the strips have in the sections with own joints.
fn mean_shares(rings: &[&Ring], joints: &[Option<Vec<usize>>], count: usize) -> Vec<f64> {
    let mut shares = vec![0.0; count];
    let mut sections = 0.0;
    for (ring, joints) in rings.iter().zip(joints) {
        if let Some(joints) = joints {
            sections += 1.0;
            for k in 0..count {
                let from = ring.pieces[joints[k]].from;
                let to = if k + 1 < count { ring.pieces[joints[k + 1]].from } else { ring.length };
                let first = if k + 1 < count { 0.0 } else { ring.pieces[joints[0]].from };
                shares[k] += (to + first - from) / ring.length;
            }
        }
    }
    shares.iter().map(|share| share / sections).collect()
}

/// Is all that lies between a joint and the next one straight?
fn is_straight(ring: &Ring, joints: &[usize], number: usize) -> bool {
    let count = ring.pieces.len();
    let (from, to) = (joints[number % joints.len()], joints[(number + 1) % joints.len()]);
    let long = if to > from { to - from } else { to + count - from };
    (0..long).all(|k| matches!(ring.pieces[(from + k) % count].segment.curve, Curve::Line { .. }))
}

/// For each section the lengths at which its strips begin, the end behind them, and by how many joints it is turned.
/// Also by how many joints the first section is turned when a skin comes back to it.
///
/// Where the start is free, `least_twist` chooses it. Fusion's own rule is not known. Joints go to those of the outline
/// before that lie nearest, all of them together, but first of all straight pieces go to straight ones.
fn starts(
    sections: &[&Faced],
    number: usize,
    joints: &[Option<Vec<usize>>],
    shares: &[f64],
    around: bool,
) -> (Vec<(Vec<f64>, usize)>, usize) {
    let count = shares.len();
    let ring = |i: usize| &sections[i].rings[number];
    let along = |i: usize, first: f64| {
        let mut starts = vec![first];
        for share in &shares[..count - 1] {
            starts.push(starts[starts.len() - 1] + share * ring(i).length);
        }
        starts.push(first + ring(i).length);
        starts
    };
    let own = |i: usize, joints: &[usize], turn: usize| {
        let ring = ring(i);
        let mut starts: Vec<f64> = Vec::new();
        for k in 0..count {
            let from = ring.pieces[joints[(k + turn) % count]].from;
            starts.push(if k + turn >= count { from + ring.length } else { from });
        }
        starts.push(starts[0] + ring.length);
        starts
    };
    if !ring(0).closed {
        let each = joints.iter().enumerate();
        let starts = each.map(|(i, joints)| (joints.as_ref().map_or_else(|| along(i, 0.0), |j| own(i, j, 0)), 0));
        return (starts.collect(), 0);
    }
    // Where the joints of a section lie, seen from its middle
    let spokes = |i: usize, starts: &[f64]| -> Vec<Vec3> {
        starts[..count]
            .iter()
            .map(|&start| ring(i).place_at(start, Side::Ahead).0 - sections[i].middles[number])
            .collect()
    };
    let samples = |i: usize, starts: &[f64]| start::spokes(ring(i), sections[i].middles[number], starts, shares);
    // The starts of a section behind or before another one that has its own, by how many joints they are turned, and the
    // angle by which the skin turns where they were free
    let all = joints;
    let follow = |i: usize, from: usize, (before, turned): &(Vec<f64>, usize)| -> (Vec<f64>, usize, f64) {
        let Some(joints) = &joints[i] else {
            let mut there = samples(from, before);
            there.iter_mut().for_each(|spoke| spoke.out = sections[from].carry(sections[i], spoke.out));
            let (first, turn) = least_twist(&there, ring(i), sections[i].middles[number], sections[i].normal);
            return (along(i, first), 0, turn);
        };
        let carried: Vec<Vec3> = spokes(from, before).iter().map(|v| sections[from].carry(sections[i], *v)).collect();
        let off = |turn: usize| -> f64 {
            let there = spokes(i, &own(i, joints, turn));
            there.iter().zip(&carried).map(|(a, b)| (*a - *b).dot(*a - *b)).sum()
        };
        // A side goes over into a side and a round corner into a round corner, when the outlines allow it. By the points
        // alone a square with round corners that is turned by 30 degrees would twist least from sides into corners
        let alike = |turn: usize| match &all[from] {
            Some(before) => (0..count)
                .all(|k| is_straight(ring(i), joints, k + turn) == is_straight(ring(from), before, k + turned)),
            None => true,
        };
        let any = !(0..count).any(alike);
        let mut best: Option<(usize, f64)> = None;
        for turn in (0..count).filter(|&turn| any || alike(turn)) {
            let off = off(turn);
            if best.is_none_or(|best| off < best.1 * (1.0 - 1e-6)) {
                best = Some((turn, off));
            }
        }
        let turn = best.map_or(0, |best| best.0);
        (own(i, joints, turn), turn, 0.0)
    };
    let leader =
        if around { joints.iter().position(Option::is_some) } else { joints.iter().rposition(Option::is_some) };
    let leader = leader.unwrap_or(0);
    let first = joints[leader].as_ref().map_or_else(|| along(leader, 0.0), |joints| own(leader, joints, 0));
    let mut result = vec![(Vec::new(), 0); sections.len()];
    result[leader] = (first, 0);
    let mut angle = 0.0;
    for i in (0..leader).rev() {
        let (starts, turned, _) = follow(i, i + 1, &result[i + 1]);
        result[i] = (starts, turned);
    }
    for i in leader + 1..sections.len() {
        let (starts, turned, turn) = follow(i, i - 1, &result[i - 1]);
        result[i] = (starts, turned);
        angle += turn;
    }
    let last = sections.len() - 1;
    if around && count == 1 && leader == 0 && joints[1..].iter().all(Option::is_none) {
        // Behind the last section the first one follows once more, and begins where it did
        let mut there = samples(last, &result[last].0);
        there.iter_mut().for_each(|spoke| spoke.out = sections[last].carry(sections[0], spoke.out));
        let (first, turn) = least_twist(&there, ring(0), sections[0].middles[number], sections[0].normal);
        let part = (first - result[0].0[0]) / ring(0).length;
        for (i, part) in start::give_way(part, angle + turn, sections.len()).into_iter().enumerate().skip(1) {
            let first = (result[i].0[0] - part * ring(i).length).rem_euclid(ring(i).length);
            result[i].0 = along(i, first);
        }
        return (result, 0);
    }
    let turn = if around && joints[0].is_some() { follow(0, last, &result[last]).1 } else { 0 };
    (result, turn)
}
