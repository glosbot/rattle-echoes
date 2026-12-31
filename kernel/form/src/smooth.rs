// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From a cage to an exact body: spline faces that share their edges.

use crate::cage::Cage;
use crate::layout::{merged, single};
use crate::limit;
use crate::pieces::pieces;
use body::exact::{self, Edge, Face, Loop, Shell, Side};
use body::{Body, Shapes, faces};
use geom::{Curve, Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;
use std::sync::Arc;

/// How well the surface has to be met around its special points. Everywhere else it is met exactly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// The largest distance from the true surface, in millimetres, measured at 25 places of each piece.
    pub distance: f64,
    /// The largest angle between two faces beside an edge that is not sharp, in radians.
    pub angle: f64,
}

impl Default for Limits {
    /// 0.0005 mm, a quarter of what the triangles of a body may be off, and 0.3 degrees.
    fn default() -> Limits {
        Limits { distance: 0.0005, angle: 0.3 * std::f64::consts::PI / 180.0 }
    }
}

/// Which faces the body gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Faces {
    /// As few and as large ones as come easily: rectangles of faces of the cage between its special points.
    #[default]
    Large,
    /// One for each face of the cage with four corners. When a face with another number of corners is there, it gives one
    /// face for each corner, and those with four corners give four faces.
    Each,
}

/// The smooth surface of a cage.
#[derive(Clone, Debug)]
pub struct Smooth {
    /// Its faces, bicubic splines, with the edges that they share. A closed cage gives a solid, an open one a surface body.
    pub faces: exact::Body,
    /// The largest distance from the true surface that was measured, in millimetres. 0 when no point is special: then
    /// every face is exact.
    pub gap: f64,
    /// The largest angle at an edge that is not sharp, in radians.
    pub kink: f64,
}

/// The smooth surface of a cage as exact faces.
///
/// The surface is the one to which the steps of Catmull and Clark run. It is a spline wherever four faces meet in a point, or
/// two beside a sharp edge or a rim, and there the faces are exact. Around the other points, the special ones, each face
/// ends in a small piece that keeps the `limits`; the edges between faces are the same curves on both sides everywhere.
///
/// Refused: what `Cage::check` refuses, and limits that are not above 0. A `Limit`: a special point at which so many faces
/// meet that the limits cannot be kept. Whether the surface crosses itself is not looked at, see [`crate::crossing`].
pub fn smooth(cage: &Cage, faces: Faces, limits: &Limits) -> Result<Smooth> {
    if !(limits.distance > 0.0 && limits.angle > 0.0) {
        return Err(Error::refused("the limits of a smooth surface have to be above 0"));
    }
    let pieces = pieces(cage, limits)?;
    let net = &pieces.net;
    let groups = match faces {
        Faces::Large => merged(&pieces),
        Faces::Each => single(net.count()),
    };
    let mut result = exact::Body { solid: true, ..exact::Body::default() };
    let mut corners: BTreeMap<u32, u32> = BTreeMap::new();
    let borders: Vec<[Vec<(u32, u32)>; 4]> = groups.iter().map(|group| group.border(&pieces)).collect();
    for border in &borders {
        for side in border {
            corners.entry(side[0].1).or_insert_with(|| {
                result.corners.push(limit::place(net, side[0].1));
                result.corners.len() as u32 - 1
            });
        }
    }
    // An edge of the body by the smallest of the edges of the net that it is made of: its number and whether the first
    // face walks it forwards
    let mut known: BTreeMap<u32, (u32, bool)> = BTreeMap::new();
    for (group, border) in groups.iter().zip(&borders) {
        let surface = group.surface(&pieces);
        surface.check().map_err(|why| Error::broken(format!("a face of a smooth surface: {why}")))?;
        let mut sides = Vec::new();
        for (number, side) in border.iter().enumerate() {
            let next = border[(number + 1) % 4][0].1;
            let starts: Vec<usize> = (0..side.len()).filter(|i| corners.contains_key(&side[*i].1)).collect();
            for (k, &from) in starts.iter().enumerate() {
                let to = starts.get(k + 1).copied().unwrap_or(side.len());
                let ends = [side[from].1, side.get(to).map_or(next, |edge| edge.1)];
                let name = side[from..to].iter().map(|edge| edge.0).min().unwrap_or(0);
                if let Some(&(edge, forward)) = known.get(&name) {
                    sides.push(Side { edge, forward: !forward });
                    continue;
                }
                let (all, forward) = (side.len(), number < 2);
                let (low, high) = if forward { (from, to) } else { (all - to, all - from) };
                let line = match number {
                    0 => surface.line_at_v(0.0),
                    1 => surface.line_at_u(group.count[0] as f64),
                    2 => surface.line_at_v(group.count[1] as f64),
                    _ => surface.line_at_u(0.0),
                };
                let line = if to - from == all { line } else { line.piece(low as f64, high as f64) };
                let (start, end) = line.domain();
                let [first, last] = if forward { ends } else { [ends[1], ends[0]] }.map(|point| corners[&point]);
                let curve = Segment { curve: Curve::Spline(Arc::new(line)), start, end };
                let far = |p: Vec3, corner: u32| (p - result.corners[corner as usize]).length();
                result.gap = result.gap.max(far(curve.start_point(), first)).max(far(curve.end_point(), last));
                known.insert(name, (result.edges.len() as u32, forward));
                sides.push(Side { edge: result.edges.len() as u32, forward });
                result.edges.push(Edge { curve, start: first, end: last });
            }
        }
        result.faces.push(Face {
            name: String::new(),
            color: None,
            surface: Surface::Spline(Arc::new(surface)),
            flipped: false,
            loops: vec![Loop::Edges(sides)],
        });
    }
    shells(&mut result);
    result.solid = result.shells.iter().all(|shell| shell.closed);
    Ok(Smooth { faces: result, gap: pieces.gap, kink: pieces.kink })
}

/// Puts faces that hang together through edges into one shell.
fn shells(body: &mut exact::Body) {
    let mut beside: Vec<Vec<u32>> = vec![Vec::new(); body.edges.len()];
    let sides = |face: &Face| -> Vec<Side> {
        face.loops.iter().flat_map(|l| if let Loop::Edges(sides) = l { sides.clone() } else { Vec::new() }).collect()
    };
    for (number, face) in body.faces.iter().enumerate() {
        sides(face).iter().for_each(|side| beside[side.edge as usize].push(number as u32));
    }
    let mut seen = vec![false; body.faces.len()];
    for first in 0..body.faces.len() {
        if seen[first] {
            continue;
        }
        seen[first] = true;
        let mut shell = Shell { closed: true, faces: vec![first as u32] };
        let mut at = 0;
        while let Some(&face) = shell.faces.get(at) {
            at += 1;
            for side in sides(&body.faces[face as usize]) {
                let both = &beside[side.edge as usize];
                shell.closed &= both.len() == 2;
                for &other in both {
                    if !std::mem::replace(&mut seen[other as usize], true) {
                        shell.faces.push(other);
                    }
                }
            }
        }
        body.shells.push(shell);
    }
}

/// The smooth surface of a cage as a body of a design, with what was measured on it. See `smooth`.
///
/// A closed cage gives a solid; its faces have to look outwards. An open one gives a surface body. Several cages in one
/// (`Cage::together`) give one body of several pieces, or one with hollows where a cage inside looks inwards.
///
/// Neighbouring faces that lie in one plane become one face of the body, as everywhere in the kernel.
pub fn smooth_body(shapes: &mut Shapes, cage: &Cage, faces: Faces, limits: &Limits) -> Result<(Body, Smooth)> {
    let smooth = smooth(cage, faces, limits)?;
    if !smooth.faces.solid && smooth.faces.shells.iter().any(|shell| shell.closed) {
        return Err(Error::refused("a cage with open and closed parts gives neither a solid nor a surface body"));
    }
    let body = faces::body(shapes, &smooth.faces)?;
    Ok((body, smooth))
}
