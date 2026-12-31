// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a plane cuts out of a solid, as flat areas with exact borders.
//!
//! The mesh says how a border runs and on which surface each piece of it lies. The piece is then the curve in which
//! that surface meets the plane. Two pieces that follow each other end in one point, which `corner` finds.

mod corner;
mod curve;
mod follow;
mod front;
mod look;
mod shadow;
mod trimmed;
mod wire;

pub use follow::{by_parameter, by_parts};
pub use front::silhouette;
pub use look::Look;
pub use shadow::{outline, shadow};
pub use trimmed::{Crossings, Trimmed, crossings, crossings_with, together};
pub use wire::{Piece, Wire};

use crate::measure::Ground;
use crate::solid::sound;
use crate::{Body, Mesh, Shapes};
use area2d::{Area, Border};
use geom::{Curve, Frame, Segment, Surface, angle_near};
use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// A corner this close to the plane lies in it, in millimetres. After a turn the corners of a level face differ by some
/// 1e-13 mm, and the border must not run to and fro between them.
const LEVEL: f64 = 1e-9;
/// How far a curve may miss the corner where it ends, in millimetres: `area2d` counts such points as one.
const CLOSE: f64 = 1e-5;
/// How far a facet may lie beside its surface, in millimetres, and with it the edge of the mesh beside the true one.
const FACET: f64 = 2.0 * geom::DISTANCE;
/// Ends this close together are one, in millimetres: a piece that short is only rounding.
const SAME: f64 = 1e-9;
/// A border this close to the tip of a cone goes over it, in millimetres. `geom` takes a plane up to 1e-6 mm beside the
/// tip for one through it, and in a blunt cone such a plane meets the mesh a little farther away.
const TIP: f64 = 1e-5;

/// The areas that the plane z = 0 of a frame cuts out of a solid, in the x and y of that frame, from small to large.
/// Each piece of a border comes with the number of the surface it lies on. No area where the plane misses the body.
///
/// The pieces are exact on planes, cylinders, cones and spheres, and on a torus where the plane holds its axis or is
/// square to it; a parabola and a hyperbola are splines of degree 2. On a torus elsewhere and on a spline surface a piece
/// is a spline of degree 3, at most 1e-6 mm beside the true curve.
///
/// When a face lies in the plane, the answer is the cut just below it, on the side of -z: the whole face where it is the
/// top of the body, and nothing where the body stands on it. A frame with its z axis turned around looks from the other
/// side and gives the cut just above.
///
/// A plane that only touches a round face gives no area. A `Limit` where it touches the inner side of a ring: its border
/// crosses itself there.
///
/// Refused for a surface body, and an `Argument` for a frame that is none. `broken` when the mesh is open, when two pieces do not meet in one point, and when a curve
/// cannot be followed on its surface; the text names the place.
pub fn section(shapes: &Shapes, body: &Body, place: &Frame) -> Result<Vec<Area>> {
    Sections::new(shapes, body, place)?.at(0.0)
}

/// What the plane z = 0 of a frame cuts out of each of several solids, as [`section`] gives it: one list for each body, in
/// their order. Bodies that touch or overlap keep their own areas, as a view of a cut assembly shows them.
pub fn section_of_bodies(shapes: &Shapes, bodies: &[&Body], place: &Frame) -> Result<Vec<Vec<Area>>> {
    bodies.iter().map(|body| section(shapes, body, place)).collect()
}

/// A solid as a frame sees it, for many cuts one above the other. It keeps its own copy of the body.
#[derive(Clone, Debug)]
pub struct Sections {
    place: Frame,
    mesh: Mesh,
    surfaces: BTreeMap<u32, Surface>,
    /// The curves on which two surfaces touch, by the numbers of the two.
    touching: BTreeMap<[u32; 2], Vec<Segment>>,
    /// The lowest and the highest z of each triangle.
    spans: Vec<[f64; 2]>,
}

/// The way of a border through one triangle, from one edge of the mesh to another. The smaller number of a point comes
/// first in an edge.
struct Step {
    from: [u32; 2],
    to: [u32; 2],
    triangle: u32,
}

/// A piece of a border that lies on one surface.
struct Run {
    surface: u32,
    /// Where it goes through the edges of the mesh, first to last.
    points: Vec<Vec3>,
    /// A vector out of the body for each stretch between two points.
    outside: Vec<Vec3>,
    /// The last point is a corner of the mesh.
    ends_in_corner: bool,
    curve: Option<Curve>,
}

type Grounds<'a> = BTreeMap<u32, Ground<'a>>;
/// The curves of each surface at one height, as [`curve::curves`] gives them.
type Curves = BTreeMap<u32, Option<Vec<Curve>>>;

impl Sections {
    /// Prepares a solid for cuts at right angles to the z axis of a frame. Refused for a surface body.
    pub fn new(shapes: &Shapes, body: &Body, place: &Frame) -> Result<Sections> {
        if !body.solid {
            return Err(Error::refused("only a solid has a section, and this body is open"));
        }
        place.check().map_err(Error::argument)?;
        sound(&body.mesh).map_err(|what| Error::argument(format!("section: the body {what}")))?;
        let into = into(place);
        let astray = || Error::broken("a surface does not follow its body");
        let mut surfaces = BTreeMap::new();
        for &number in &body.mesh.surfaces {
            let Entry::Vacant(place) = surfaces.entry(number) else { continue };
            let surface = shapes.surfaces.get(number as usize);
            let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
            place.insert(surface.moved(&into).ok_or_else(astray)?);
        }
        let mut touching: BTreeMap<[u32; 2], Vec<Segment>> = BTreeMap::new();
        for border in &shapes.borders {
            if border.surfaces.iter().all(|number| surfaces.contains_key(number)) {
                let curve = border.curve.moved(&into).ok_or_else(astray)?;
                touching.entry(border.surfaces).or_default().push(curve);
            }
        }
        let mut mesh = body.mesh.clone();
        mesh.points.iter_mut().for_each(|p| *p = place.local(*p));
        let mut spans = Vec::with_capacity(mesh.triangles.len());
        for (i, t) in mesh.triangles.iter().enumerate() {
            let [Some(a), Some(b), Some(c)] = t.map(|point| mesh.points.get(point as usize).map(|p| p.z)) else {
                return Err(Error::broken(format!("triangle {i} names a point that does not exist")));
            };
            spans.push([a.min(b).min(c), a.max(b).max(c)]);
        }
        Ok(Sections { place: *place, mesh, surfaces, touching, spans })
    }

    /// The cut in the plane z = `height` of the frame. [`section`] says what it holds.
    pub fn at(&self, height: f64) -> Result<Vec<Area>> {
        if !height.is_finite() {
            return Err(Error::argument("the height of a section must be a finite number"));
        }
        let mut curves = BTreeMap::new();
        let mut borders = Vec::new();
        let grounds = self.surfaces.iter().map(|(&number, surface)| (number, Ground::new(surface))).collect();
        for round in self.rounds(height)? {
            match self.border(&grounds, self.runs(&round, height, &mut curves), height) {
                Ok(border) => borders.push(border),
                Err(_) if self.only_touches(&grounds, &round, height, &curves) => {}
                Err(error) => return Err(error),
            }
        }
        borders.retain(|border| !border.is_empty());
        if borders.is_empty() { Ok(Vec::new()) } else { area2d::join(&borders) }
    }

    /// The cuts at several heights, in their order.
    pub fn stack(&self, heights: &[f64]) -> Result<Vec<Vec<Area>>> {
        heights.iter().map(|&height| self.at(height)).collect()
    }

    /// Whether a way through the triangles exists only because the facets stand out of a round surface: the plane touches
    /// the surface or passes just beside it, and the whole way is as near to it as a facet.
    fn only_touches(&self, grounds: &Grounds, round: &[Step], height: f64, curves: &Curves) -> bool {
        let points = || round.iter().map(|step| self.through(step.from, height) + Vec3::Z * height);
        let mut named: Vec<u32> = round.iter().map(|step| self.mesh.surfaces[step.triangle as usize]).collect();
        named.sort_unstable();
        named.dedup();
        named.iter().any(|surface| {
            let is_missed = matches!(curves.get(surface), Some(Some(found)) if found.is_empty());
            is_missed && points().all(|p| grounds[surface].nearest(p).distance.abs() <= FACET)
        })
    }

    /// The closed ways through the triangles that the plane cuts. The material lies on the left of each.
    fn rounds(&self, height: f64) -> Result<Vec<Vec<Step>>> {
        let above = |z: f64| z - height >= -LEVEL;
        let is_cut = |&(_, &[low, high]): &(usize, &[f64; 2])| !above(low) && above(high);
        let cut = self.spans.iter().enumerate().filter(is_cut);
        let mut steps: Vec<Step> = cut.map(|(triangle, _)| self.step(triangle as u32, above)).collect();
        steps.sort_by_key(|step| step.from);
        // Where the body touches itself, as many steps begin at an edge as end there, and any of them may follow.
        let mut ending: Vec<usize> = (0..steps.len()).collect();
        ending.sort_by_key(|&i| steps[i].to);
        let mut next = vec![0; steps.len()];
        for (follower, &i) in ending.iter().enumerate() {
            let (from, to) = (steps[follower].from, steps[i].to);
            if from != to {
                let at = self.name(self.through(from.min(to), height), height);
                return Err(Error::broken(format!("the triangles of the body do not fit together at {at}")));
            }
            next[i] = follower;
        }
        let mut steps: Vec<Option<Step>> = steps.into_iter().map(Some).collect();
        let mut rounds = Vec::new();
        for first in 0..steps.len() {
            let (mut round, mut at) = (Vec::new(), first);
            while let Some(step) = steps[at].take() {
                round.push(step);
                at = next[at];
            }
            if !round.is_empty() {
                rounds.push(round);
            }
        }
        Ok(rounds)
    }

    /// Seen from outside, the corners of a triangle go counter-clockwise. With the material on its left the border comes
    /// in through the side that goes down.
    fn step(&self, triangle: u32, above: impl Fn(f64) -> bool) -> Step {
        let corners = self.mesh.triangles[triangle as usize];
        let mut step = Step { from: [0; 2], to: [0; 2], triangle };
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            let edge = [a.min(b), a.max(b)];
            match [a, b].map(|point| above(self.mesh.points[point as usize].z)) {
                [true, false] => step.from = edge,
                [false, true] => step.to = edge,
                _ => {}
            }
        }
        step
    }

    /// Whether an end of an edge lies in the plane: the first, the second or none.
    fn corner_in(&self, edge: [u32; 2], height: f64) -> Option<u32> {
        edge.into_iter().find(|&point| (self.mesh.points[point as usize].z - height).abs() <= LEVEL)
    }

    /// Where an edge goes through the plane.
    fn through(&self, edge: [u32; 2], height: f64) -> Vec3 {
        let level = |p: Vec3| Vec3::new(p.x, p.y, 0.0);
        if let Some(point) = self.corner_in(edge, height) {
            return level(self.mesh.points[point as usize]);
        }
        let [a, b] = edge.map(|point| self.mesh.points[point as usize]);
        level(a + (b - a) * ((height - a.z) / (b.z - a.z)))
    }

    /// The normal of a triangle, not of length 1.
    fn outside(&self, triangle: u32) -> Vec3 {
        let [a, b, c] = self.mesh.triangles[triangle as usize].map(|point| self.mesh.points[point as usize]);
        (b - a).cross(c - a)
    }

    /// A closed way as pieces, one for each stretch on one surface. The first begins where the last one ends.
    fn runs(&self, round: &[Step], height: f64, curves: &mut Curves) -> Vec<Run> {
        let on = |i: usize| self.mesh.surfaces[round[i % round.len()].triangle as usize];
        let first = (0..round.len()).find(|&i| on(i) != on(i + round.len() - 1)).unwrap_or(0);
        let mut runs: Vec<Run> = Vec::new();
        for i in first..first + round.len() {
            let step = &round[i % round.len()];
            let is_over = |run: &Run| run.points.last().is_some_and(|&p| self.is_tip(on(i), p, height));
            if runs.last().is_none_or(|run| on(i) != on(i - 1) || is_over(run)) {
                let points = vec![self.through(step.from, height)];
                runs.push(Run { surface: on(i), points, outside: Vec::new(), ends_in_corner: false, curve: None });
            }
            if let Some(run) = runs.last_mut() {
                run.points.push(self.through(step.to, height));
                run.outside.push(self.outside(step.triangle));
                run.ends_in_corner = self.corner_in(step.to, height).is_some();
            }
        }
        for run in &mut runs {
            let surface = &self.surfaces[&run.surface];
            let known = curves.entry(run.surface).or_insert_with(|| curve::curves(surface, height));
            run.curve = curve::fitting(known.as_deref().unwrap_or_default(), surface, height, run);
        }
        runs
    }

    /// Whether a border goes over the tip of a cone here, from one line to another on the same surface.
    fn is_tip(&self, surface: u32, point: Vec3, height: f64) -> bool {
        let tip = curve::tip(&self.surfaces[&surface]);
        tip.is_some_and(|tip| (tip - Vec3::Z * height - point).length() <= TIP)
    }

    /// The pieces with their true ends. A stretch without length is left out.
    fn border(&self, grounds: &Grounds, mut runs: Vec<Run>, height: f64) -> Result<Border> {
        let count = runs.len();
        let mut corners = Vec::with_capacity(count);
        for i in 0..count {
            let next = (i + 1) % count;
            let corner = self.corner(grounds, &runs[i], &runs[next], height)?;
            // A surface from a file that does not reach the edge stored for it has no exact piece there.
            for end in [i, next] {
                if corner.is_stored && runs[end].curve.as_ref().is_some_and(|c| misses(c, corner.point) > CLOSE) {
                    runs[end].curve = None;
                }
            }
            corners.push(corner.point);
        }
        let mut border = Vec::new();
        for (i, run) in runs.iter().enumerate() {
            let ends = [corners[(i + count - 1) % count], corners[i]];
            let Some(curve) = &run.curve else {
                if (ends[0] - ends[1]).length() <= SAME && run.points.len() < 4 {
                    continue;
                }
                let way = curve::followed(&grounds[&run.surface], height, run, ends);
                let way = way.ok_or_else(|| {
                    let at = self.name(run.points[run.points.len() / 2], height);
                    let what = format!("a section cannot follow surface {} at {at}", run.surface);
                    if curve::is_saddle(&self.surfaces[&run.surface], height, FACET) {
                        return Error::limit(format!("{what}: the plane touches the inner side of the ring there"));
                    }
                    Error::broken(what)
                })?;
                border.extend(way.into_iter().map(|piece| (run.surface, piece)));
                continue;
            };
            if let Some(&end) = ends.iter().find(|&&end| misses(curve, end) > CLOSE) {
                return Err(self.open(end, height));
            }
            let piece = piece(curve, run, ends);
            if (piece.end - piece.start).abs() * curve.derivatives(piece.start)[1].length() > SAME {
                border.push((run.surface, piece));
            }
        }
        Ok(border)
    }

    fn open(&self, at: Vec3, height: f64) -> Error {
        Error::broken(format!("the border of a section does not close at {}", self.name(at, height)))
    }

    /// A place of the cut in the coordinates of the body, for people.
    fn name(&self, at: Vec3, height: f64) -> String {
        let p = self.place.point(Vec3::new(at.x, at.y, height));
        // Without the sign that a rounded 0 can have
        let [x, y, z] = [p.x, p.y, p.z].map(|value| (value * 1e4).round() / 1e4 + 0.0);
        format!("({x:.4}, {y:.4}, {z:.4})")
    }
}

/// The matrix that gives points their coordinates in a frame.
fn into(place: &Frame) -> Matrix {
    let Frame { x, y, z, .. } = *place;
    Matrix {
        x: Vec3::new(x.x, y.x, z.x),
        y: Vec3::new(x.y, y.y, z.y),
        z: Vec3::new(x.z, y.z, z.z),
        origin: place.local(Vec3::ZERO),
    }
}

/// How far a curve is from a point.
fn misses(curve: &Curve, point: Vec3) -> f64 {
    (curve.point(curve.nearest(point)) - point).length()
}

/// The piece of a curve between two points, as many times around as the mesh goes.
fn piece(curve: &Curve, run: &Run, ends: [Vec3; 2]) -> Segment {
    let [start, end] = ends.map(|end| curve.nearest(end));
    if curve.period().is_none() {
        return Segment { curve: curve.clone(), start, end };
    }
    let mut angle = start;
    for &point in &run.points[1..] {
        angle = angle_near(curve.nearest(point), angle);
    }
    Segment { curve: curve.clone(), start, end: angle_near(end, angle) }
}
