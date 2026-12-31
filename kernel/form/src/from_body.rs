// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An exact body turned back into a cage.
//!
//! Every edge of the body is divided once into steps that both its faces share. A face with four sides gets a grid; other
//! faces are divided from their middle into one part with four sides for each corner. Inner points are blended from the
//! sides (S. A. Coons, 1967) and put onto the exact surface. The cage is then the one whose smooth surface goes through all
//! these places.

mod net;
mod plan;
mod sharp;

use crate::cage::Cage;
use body::{Body, Shapes, Topology, topology};
use geom::{Segment, Surface};
use net::{Net, Work};
use num::{Error, Result, Vec3};
use plan::{Plan, agree, patch_corners, plan};
use sharp::{distance, outward, sharpness};
use std::f64::consts::PI;

/// The most faces of a cage from a body.
const FACES: usize = 50_000;
/// The most steps on one edge.
const STEPS: u32 = 1000;
/// Rounds of raising step counts until all faces agree.
const AGREE: usize = 200;
/// Places along an edge at which its length is found.
const LENGTHS: usize = 64;
/// Edges whose directions turn by less than this at their common point are one side, in radians.
const STRAIGHT: f64 = 0.01;
/// Places nearer than this are one, in mm.
const AT: f64 = 0.01;
/// A corner of the topology this near to the corner of a spline face is that corner, in mm.
const SNAP: f64 = 0.01;
/// Farther than this from the triangles of the body a place is off it; the triangles lie within 0.002 mm, in mm.
const FACETS: f64 = 0.0025;

/// How long the faces of the cage are to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Division {
    /// The longest side of a face, about, in millimetres. It is measured along the edges of the body.
    Side(f64),
    /// So many steps on each side of a face of the body. An edge that is closed in itself gets four times as many, a face
    /// with another number of sides than four an even number of at least 2 on each side.
    Steps(u32),
}

/// How a body is turned into a cage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CageOptions {
    /// The size of the faces.
    pub division: Division,
    /// Edges at which the faces of the body meet with a larger angle become sharp, in radians.
    pub crease_angle: f64,
}

impl Default for CageOptions {
    /// One step on each side, sharp above 30 degrees.
    fn default() -> CageOptions {
        CageOptions { division: Division::Steps(1), crease_angle: PI / 6.0 }
    }
}

/// A cage made from a body.
#[derive(Clone, Debug)]
pub struct CageOf {
    /// The cage. Its smooth surface goes through the places that were chosen on the body.
    pub cage: Cage,
    /// The largest distance of the smooth surface from the body that was measured, in millimetres, at 25 places of each
    /// face. How far places of the body lie from the surface is not measured.
    pub distance: f64,
}

fn on(surface: &Surface, p: Vec3) -> Vec3 {
    let foot = surface.nearest(p);
    surface.point(foot.u, foot.v)
}

fn length_of(curve: &Segment) -> f64 {
    along(curve).1
}

/// The places at equal lengths along an edge are found in a table of `LENGTHS` chords.
fn along(curve: &Segment) -> (Vec<(f64, f64)>, f64) {
    let mut table = vec![(curve.start, 0.0)];
    let mut before = curve.start_point();
    let mut sum = 0.0;
    for i in 1..=LENGTHS {
        let t = curve.start + (curve.end - curve.start) * i as f64 / LENGTHS as f64;
        let p = curve.curve.point(t);
        sum += (p - before).length();
        before = p;
        table.push((t, sum));
    }
    (table, sum)
}

/// The place after the share `share` of the length of an edge.
fn at_length(curve: &Segment, share: f64) -> Vec3 {
    let (table, whole) = along(curve);
    let wanted = share * whole;
    let i = table.partition_point(|(_, s)| *s < wanted).clamp(1, table.len() - 1);
    let ((t0, s0), (t1, s1)) = (table[i - 1], table[i]);
    let part = if s1 > s0 { (wanted - s0) / (s1 - s0) } else { 0.0 };
    curve.curve.point(t0 + (t1 - t0) * part)
}

fn is_closed(edge: &body::Edge) -> bool {
    edge.corners.is_none_or(|[a, b]| a == b)
}

/// The direction of an edge where it is walked into or out of a loop.
fn direction(parts: &Topology, (edge, back): (u32, bool), at_end: bool) -> Option<Vec3> {
    let curve = &parts.edges[edge as usize].curve;
    let forward = !back;
    let t = if at_end == forward { curve.end } else { curve.start };
    let sense = if (curve.end > curve.start) == forward { 1.0 } else { -1.0 };
    curve.curve.tangent(t).map(|d| d * sense)
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// A cage whose smooth surface goes through places on an exact body: its corners, and places along its edges and on its
/// faces as far apart as `options.division` says. A closed body gives a closed cage, a surface body an open one.
///
/// Edges where the faces meet at more than `options.crease_angle` become sharp (infinity). Where just two sharp edges or
/// borders meet with a turn above that angle the point becomes a corner; where three meet it is one by itself. A body whose
/// faces are those of `smooth_body` with `Faces::Each` of a cage with four-cornered faces gives that cage back with one
/// step on each side.
///
/// Faces with one border get a grid (four sides; one closed edge counts as four, two edges as four halves) or one part for
/// each corner (other numbers, then all sides get the same even count). A face between two closed borders, as the wall of a
/// cylinder, becomes a strip; a whole sphere and a whole torus get grids of their own.
///
/// Refused: a body without faces, a size that is not above 0. Missing: faces with holes, other faces without a border, a
/// round face with one border that goes more than half around. A limit: more than 50000 faces, 1000 steps on an edge, and
/// faces of the cage that would fold over (a finer division may help). Where the surface through the places cannot be
/// found, `Cage::through` says so.
pub fn cage_of(shapes: &Shapes, body: &Body, options: &CageOptions) -> Result<CageOf> {
    let size = match options.division {
        Division::Side(side) => side,
        Division::Steps(steps) => f64::from(steps),
    };
    if !(size > 0.0 && size.is_finite()) {
        return Err(Error::refused("the size of the faces of a cage has to be above 0"));
    }
    if !(options.crease_angle > 0.0 && options.crease_angle <= PI) {
        return Err(Error::refused("the angle of sharp edges has to be between 0 and 180 degrees"));
    }
    let mut parts = topology(shapes, body)?;
    patch_corners(shapes, &mut parts);
    if parts.faces.is_empty() {
        return Err(Error::refused("a body without faces"));
    }
    let plans: Vec<Plan> = parts.faces.iter().map(|f| plan(shapes, &parts, f)).collect::<Result<_>>()?;
    let counts = agree(&parts, &plans, options.division)?;
    let mut net = Net::default();
    let corners: Vec<u32> = parts.corners.iter().map(|p| net.point(*p)).collect();
    let mut edges = Vec::with_capacity(parts.edges.len());
    let mut points = 0;
    for (piece, &steps) in parts.edges.iter().zip(&counts.steps) {
        points += steps as usize;
        if points > 4 * FACES {
            return Err(Error::limit("a cage with more than 200000 points on edges"));
        }
        let first = match piece.corners {
            Some([a, _]) => corners[a as usize],
            None => net.point(piece.curve.start_point()),
        };
        let last = piece.corners.map_or(first, |[_, b]| corners[b as usize]);
        let mut ids = vec![first];
        for k in 1..steps {
            ids.push(net.point(at_length(&piece.curve, f64::from(k) / f64::from(steps))));
        }
        ids.push(last);
        edges.push(ids);
    }
    let mut work = Work { shapes, body, division: options.division, edges, net };
    for (number, (face, plan)) in parts.faces.iter().zip(&plans).enumerate() {
        work.face(number, face, plan)?;
        if work.net.faces.len() > FACES {
            return Err(Error::limit("a cage with more than 50000 faces"));
        }
    }
    let Work { edges, net, .. } = work;
    finish(shapes, body, &parts, edges, net, options.crease_angle)
}

fn finish(
    shapes: &Shapes,
    body: &Body,
    parts: &Topology,
    edges: Vec<Vec<u32>>,
    net: Net,
    crease_angle: f64,
) -> Result<CageOf> {
    let Net { points, faces, home } = net;
    // Points of the topology that no face uses would be left over
    let mut used = vec![false; points.len()];
    faces.iter().flatten().for_each(|i| used[*i as usize] = true);
    let mut renumbered = vec![u32::MAX; points.len()];
    let mut cage = Cage::default();
    for (i, p) in points.iter().enumerate() {
        if used[i] {
            renumbered[i] = cage.points.len() as u32;
            cage.points.push(*p);
        }
    }
    cage.faces = faces.iter().map(|f| f.iter().map(|i| renumbered[*i as usize]).collect()).collect();
    let edges: Vec<Vec<u32>> = edges.iter().map(|ids| ids.iter().map(|i| renumbered[*i as usize]).collect()).collect();
    sharpness(shapes, parts, &edges, crease_angle, &mut cage);
    cage.check()?;
    for (number, &own) in home.iter().enumerate() {
        let face = number as u32;
        let looks = cage.normal(face).zip(outward(shapes, &parts.faces[own], cage.middle(face)));
        if looks.is_some_and(|(n, m)| n.dot(m) <= 0.0) {
            return Err(Error::limit("a cage whose faces would fold over; a finer division may help"));
        }
    }
    let cage = cage.through()?;
    let distance = distance(shapes, body, parts, &cage, &home)?;
    Ok(CageOf { cage, distance })
}
