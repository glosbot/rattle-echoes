// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts round faces into the place of the middle ones: the faces beside and across get new borders.

use super::full::Run;
use super::missing;
use super::three::{Kind, arc};
use crate::faces::gap::finish;
use crate::faces::parts::{Part, Parts, Side};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// A piece of the border of the middle.
#[derive(Clone, Copy, Debug)]
pub(super) struct Item {
    /// As the middle walks it.
    pub side: Side,
    /// The face on the other side of it.
    pub face: usize,
    /// The face of the middle there.
    pub middle: usize,
}

/// A part of the way on which the ball touches the same three faces.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stretch {
    /// The pieces of the border along the first and along the other group.
    pub at: [usize; 2],
    pub middle: usize,
    /// Where it begins and ends, as parts of the piece along the first group: for the places touched on the first group
    /// and for those on the other one.
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// It ends in a mitre with the next one.
    pub mitre: bool,
    /// It goes all the way around.
    pub whole: bool,
}

/// The way across between two stretches, or at an end: its corners at the first and at the other group, and its edge.
#[derive(Clone, Copy)]
struct Joint {
    corners: [usize; 2],
    edge: usize,
}

struct Piece {
    surface: Surface,
    lines: [Segment; 2],
}

fn segment_between(line: &Segment, from: Vec3, to: Vec3) -> Segment {
    let start = line.nearest(from);
    let mut end = line.nearest(to);
    if matches!(line.curve, geom::Curve::Circle { .. }) {
        let forward = line.end > line.start;
        let (low, high) = (line.curve.nearest(from), line.curve.nearest(to));
        let start = geom::angle_near(low, line.start);
        end = geom::angle_near(high, line.end);
        if forward != (end > start) {
            end += if forward { std::f64::consts::TAU } else { -std::f64::consts::TAU };
        }
        return Segment { curve: line.curve.clone(), start, end };
    }
    if let geom::Curve::Line { .. } = line.curve {
        return Segment { curve: line.curve.clone(), start: line.curve.nearest(from), end: line.curve.nearest(to) };
    }
    Segment { curve: line.curve.clone(), start, end }
}

/// The parts of the body with the round faces.
pub(super) fn weld(run: &Run, stretches: &[Stretch]) -> Result<Parts> {
    let mut own = run.parts.clone();
    let mut pieces = Vec::new();
    // Along free faces nothing may close on itself in one piece
    let mut stretches = stretches.to_vec();
    if let [one] = stretches[..]
        && one.whole
        && matches!(run.kind(&one)?, Kind::Free)
    {
        let half = |from: f64, to: f64| Stretch { from: [from; 2], to: [to; 2], whole: false, ..one };
        stretches = vec![half(0.0, 0.5), half(0.5, 1.0)];
    }
    for stretch in &stretches {
        let (from, to) = (stretch.from[0].min(stretch.from[1]), stretch.to[0].max(stretch.to[1]));
        let ends = [run.at(stretch, from)?, run.at(stretch, to)?];
        let mut between = |part: f64| run.at(stretch, from + (to - from) * part).ok();
        let (surface, lines) = run.kind(stretch)?.surface([&ends[0], &ends[1]], &mut between)?;
        pieces.push(Piece { surface, lines });
    }
    if let [one] = stretches[..]
        && one.whole
    {
        return whole(run, own, &pieces[0]);
    }
    let mut touched = BTreeSet::new();
    let mut joints: Vec<Joint> = Vec::new();
    let mut put = |own: &mut Parts, places: [Vec3; 2], curve: Segment| {
        let corners = places.map(|place| own.corner(place));
        let near = curve.curve.point((curve.start + curve.end) * 0.5);
        let edge = own.edge(corners[0], corners[1], near);
        own.edges[edge].curve = Some(curve);
        joints.push(Joint { corners, edge });
    };
    let touch = |stretch: &Stretch, parts: [f64; 2]| -> Result<[Vec3; 2]> {
        Ok([run.at(stretch, parts[0])?.touch[0], run.at(stretch, parts[1])?.touch[2]])
    };
    if let Some([begin, _]) = &run.ends {
        let curve = run.end_curve(&stretches[0], &pieces[0].surface, begin.face, stretches[0].from)?;
        put(&mut own, touch(&stretches[0], stretches[0].from)?, curve);
    }
    let count = stretches.len();
    for (number, stretch) in stretches.iter().enumerate() {
        let places = touch(stretch, stretch.to)?;
        let curve = match &run.ends {
            Some([_, last]) if number + 1 == count => {
                run.end_curve(stretch, &pieces[number].surface, last.face, stretch.to)?
            }
            _ if stretch.mitre => {
                let near = (places[0] + places[1]) * 0.5;
                let out = run.parts.outwards(stretch.middle, near).unwrap_or(Vec3::ZERO);
                let near = near - out * (run.sign * (places[0] - places[1]).length() * 0.5);
                let next = &pieces[(number + 1) % count].surface;
                run.common([&pieces[number].surface, next], places, near)?
            }
            _ => arc(&run.at(stretch, stretch.to[0])?)?,
        };
        put(&mut own, places, curve);
    }
    // The joint before each stretch and the one behind it
    let around = |number: usize| {
        if run.closed { [(number + count - 1) % count, number] } else { [number, number + 1] }
    };
    let mut lines: [Vec<Vec<usize>>; 2] = [0, 1].map(|k| vec![Vec::new(); run.sides[k].len()]);
    for (number, stretch) in stretches.iter().enumerate() {
        let [before, after] = around(number).map(|at| joints[at]);
        let mut edges = [0; 2];
        for k in 0..2 {
            let ends = [before.corners[k], after.corners[k]];
            let curve = segment_between(&pieces[number].lines[k], own.corners[ends[0]], own.corners[ends[1]]);
            let near = curve.curve.point((curve.start + curve.end) * 0.5);
            edges[k] = own.edge(ends[0], ends[1], near);
            own.edges[edges[k]].curve = Some(curve);
            lines[k][stretch.at[k]].push(edges[k]);
        }
        let side = |edge: usize, forward: bool| Side { edge, forward };
        let border =
            vec![side(edges[0], true), side(after.edge, true), side(edges[1], false), side(before.edge, false)];
        let surface = pieces[number].surface.clone();
        let flipped = is_flipped(run, stretch, &surface)?;
        own.faces.push(Some(Part { surface, flipped, loops: vec![border] }));
        own.changed.insert(own.faces.len() - 1);
        if number + 1 < count || run.closed {
            // The edges between the faces beside end at the new corner
            let next = &stretches[(number + 1) % count];
            for k in 0..2 {
                if next.at[k] == stretch.at[k] && !(count == 1 && run.sides[k].len() == 1) {
                    continue;
                }
                let item = &run.sides[k][stretch.at[k]];
                let old = if k == 0 { run.parts.to(item.side) } else { run.parts.from(item.side) };
                if let Some(seam) = run.seams(k, stretch.at[k])?[0] {
                    moved(&mut own, seam, old, after.corners[k]);
                    touched.insert(seam);
                }
            }
        }
    }
    if let Some(ends) = &run.ends {
        for (at, end) in ends.iter().enumerate() {
            let joint = joints[if at == 0 { 0 } else { count }];
            // The middle walks from the first group to the other one at the end, and back at the beginning
            let corners = [run.parts.from(end.side), run.parts.to(end.side)];
            let corners = if at == 1 { corners } else { [corners[1], corners[0]] };
            for (k, old) in corners.into_iter().enumerate() {
                let edge = across(
                    run,
                    end.face,
                    run.sides[k][stretches[if at == 0 { 0 } else { count - 1 }].at[k]].face,
                    old,
                )?;
                moved(&mut own, edge, old, joint.corners[k]);
                touched.insert(edge);
            }
            replace(&mut own, end.face, end.side.back(), &[Side { edge: joint.edge, forward: at == 0 }])?;
        }
    }
    for k in 0..2 {
        for (item, edges) in run.sides[k].iter().zip(&lines[k]) {
            if edges.is_empty() {
                return Err(missing("a full round that passes a face beside it"));
            }
            // A face of the first group walks against the way, one of the other group with it
            let mut sides: Vec<Side> = edges.iter().map(|edge| Side { edge: *edge, forward: k == 1 }).collect();
            if k == 0 {
                sides.reverse();
            }
            replace(&mut own, item.face, item.side.back(), &sides)?;
        }
    }
    gone(run, &mut own);
    finish(&mut own, &touched, false)?;
    Ok(own)
}

/// A ring without a beginning.
fn whole(run: &Run, mut own: Parts, piece: &Piece) -> Result<Parts> {
    let mut loops = Vec::new();
    for k in 0..2 {
        let line = piece.lines[k].clone();
        let corner = own.corner(line.start_point());
        let edge = own.edge(corner, corner, line.curve.point((line.start + line.end) * 0.5));
        own.edges[edge].curve = Some(line);
        let item = &run.sides[k][0];
        replace(&mut own, item.face, item.side.back(), &[Side { edge, forward: k == 1 }])?;
        loops.push(vec![Side { edge, forward: k == 0 }]);
    }
    let surface = piece.surface.clone();
    let stretch =
        Stretch { at: [0; 2], middle: run.sides[0][0].middle, from: [0.0; 2], to: [1.0; 2], mitre: false, whole: true };
    let flipped = is_flipped(run, &stretch, &surface)?;
    own.faces.push(Some(Part { surface, flipped, loops }));
    own.changed.insert(own.faces.len() - 1);
    gone(run, &mut own);
    finish(&mut own, &BTreeSet::new(), false)?;
    Ok(own)
}

/// Is the normal of the surface against the way out of the body?
fn is_flipped(run: &Run, stretch: &Stretch, surface: &Surface) -> Result<bool> {
    let rest = run.at(stretch, (stretch.from[0] + stretch.to[0]) * 0.5)?;
    let foot = surface.nearest(rest.touch[1]);
    let normal = surface.normal(foot.u, foot.v).ok_or_else(|| Error::broken("a round face without a normal"))?;
    Ok(normal.dot(rest.out[1]) < 0.0)
}

fn gone(run: &Run, own: &mut Parts) {
    for item in run.sides.iter().flatten() {
        own.faces[item.middle] = None;
    }
}

/// An edge that ended at an old corner ends at a new one.
fn moved(own: &mut Parts, edge: usize, old: usize, new: usize) {
    let edge = &mut own.edges[edge];
    *(if edge.start == old { &mut edge.start } else { &mut edge.end }) = new;
}

/// The edge between a face across and one beside that ends in a corner of the middle.
fn across(run: &Run, end: usize, beside: usize, corner: usize) -> Result<usize> {
    let owners = run.parts.owners();
    let found = run.parts.face(end)?.loops.iter().flatten().find(|side| {
        let other = owners.get(&side.back()).map(|owner| owner.0);
        other == Some(beside) && [run.parts.from(**side), run.parts.to(**side)].contains(&corner)
    });
    let found = found.map(|side| side.edge);
    found.ok_or_else(|| missing("a full round with another face between its side and its end"))
}

/// Puts other sides into the place of one in the border of a face.
fn replace(own: &mut Parts, face: usize, old: Side, new: &[Side]) -> Result<()> {
    for border in &mut own.face_mut(face)?.loops {
        if let Some(at) = border.iter().position(|side| *side == old) {
            border.splice(at..=at, new.iter().copied());
            return Ok(());
        }
    }
    Err(Error::broken("a face does not know its own edge"))
}
