// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads what a hull can rest on out of bodies and flat areas.

use super::carrier::{Carrier, Round, Shape};
use crate::checks::finite;
use body::measure::Tree;
use body::{Body, Shapes, topology};
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

/// Everything that was read.
#[derive(Default)]
pub(super) struct Read {
    pub carriers: Vec<Carrier>,
    /// For carriers whose part could not be told by angles: the body that it is a part of, by number.
    pub vague: Vec<Option<usize>>,
    /// The bodies with such parts.
    pub trees: Vec<Tree>,
    /// Points on curves and faces that are no carriers. The hull is right only when it holds them all inside.
    pub free: Vec<(Vec3, &'static str)>,
}

impl Read {
    pub fn point(&mut self, p: Vec3) {
        self.add(Carrier::new(Shape::Point(p)), None);
    }

    fn add(&mut self, carrier: Carrier, vague: Option<usize>) {
        self.carriers.push(carrier);
        self.vague.push(vague);
    }

    /// Makes one piece of the pieces of one circle that hang together.
    pub fn join(&mut self) {
        let is_bare =
            |carrier: &Carrier| carrier.normals.is_empty() && carrier.round().is_some_and(|round| round.tube == 0.0);
        let mut i = 0;
        while i < self.carriers.len() {
            let mut one = self.carriers[i].clone();
            let mut j = i + 1;
            while is_bare(&one) && j < self.carriers.len() {
                let joined = is_bare(&self.carriers[j])
                    && match (&mut one.shape, &self.carriers[j].shape) {
                        (Shape::Round(a), Shape::Round(b)) => a.join(b),
                        _ => false,
                    };
                if joined {
                    self.carriers.remove(j);
                    self.vague.remove(j);
                    // It has other ends now, at which one that did not fit before may begin
                    j = i + 1;
                } else {
                    j += 1;
                }
            }
            self.carriers[i] = one;
            i += 1;
        }
        self.join_ends();
    }

    /// A corner on a circle that is written down a little beside it would make a hair of a flat side. The circle holds what
    /// lies on it, and its ends are taken from itself.
    fn join_ends(&mut self) {
        const BESIDE: f64 = 2e-7;
        let is_piece = |round: &&Round| round.tube == 0.0 && round.is_circle();
        let rounds: Vec<Round> = self.carriers.iter().filter_map(Carrier::round).filter(is_piece).cloned().collect();
        let is_on = |p: Vec3| {
            rounds.iter().any(|round| {
                let local = round.frame.local(p);
                let t = local.y.atan2(local.x);
                (round.point(t) - p).length() <= BESIDE && round.has_angle(t, BESIDE / round.largest())
            })
        };
        let keep: Vec<bool> =
            self.carriers.iter().map(|one| !matches!(one.shape, Shape::Point(p) if is_on(p))).collect();
        let (mut one, mut two) = (keep.iter(), keep.iter());
        self.carriers.retain(|_| one.next() == Some(&true));
        self.vague.retain(|_| two.next() == Some(&true));
        for (round, (from, width)) in rounds.iter().filter_map(|round| Some((round, round.range?))) {
            self.point(round.point(from));
            self.point(round.point(from + width));
        }
    }

    /// The ends of a curve, and the curve itself when it bends.
    fn curve(&mut self, piece: &Segment) -> Result<()> {
        let width = piece.end - piece.start;
        let is_whole = width.abs() > TAU - 1e-9;
        if !is_whole || matches!(piece.curve, Curve::Line { .. } | Curve::Spline(_)) {
            self.point(piece.start_point());
            self.point(piece.end_point());
        }
        let (frame, radii) = match &piece.curve {
            Curve::Line { .. } => return Ok(()),
            Curve::Circle { frame, radius } => (*frame, [*radius; 2]),
            Curve::Ellipse { frame, major, minor } => (*frame, [*major, *minor]),
            Curve::Spline(_) => {
                let places = piece.facets(DISTANCE, &[])?;
                self.free.extend(places.iter().map(|t| (piece.curve.point(*t), "a free curve")));
                return Ok(());
            }
        };
        let range = (!is_whole).then(|| (piece.start.min(piece.end), width.abs()));
        self.add(Carrier::new(Shape::Round(Round { frame, radii, range, tube: 0.0 })), None);
        Ok(())
    }

    /// A flat area: only its borders count.
    pub fn area(&mut self, place: &Frame, borders: &[Border]) -> Result<()> {
        let matrix = num::Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
        for (_, piece) in borders.iter().flatten() {
            let piece = piece.moved(&matrix).filter(|piece| finite(piece.start_point()) && finite(piece.end_point()));
            self.curve(
                &piece.ok_or_else(|| Error::argument("a hull of an area whose place or border is not finite"))?,
            )?;
        }
        Ok(())
    }

    /// A solid or a surface body.
    pub fn body(&mut self, shapes: &Shapes, body: &Body) -> Result<()> {
        let surface = |number: &u32| shapes.surfaces.get(*number as usize);
        // The edges of a solid with flat faces are straight; a flat sheet may have bent ones. Points in the middle of a
        // face do no harm.
        if body.solid && body.mesh.surfaces.iter().all(|number| matches!(surface(number), Some(Surface::Plane { .. })))
        {
            body.mesh.points.iter().for_each(|p| self.point(*p));
            return Ok(());
        }
        let parts = topology(shapes, body)?;
        parts.corners.iter().for_each(|corner| self.point(*corner));
        for edge in &parts.edges {
            self.curve(&edge.curve)?;
        }
        for face in &parts.faces {
            let Some(surface) = surface(&face.surface) else {
                return Err(Error::argument("the body belongs to another table of surfaces"));
            };
            let sides = || face.loops.iter().flat_map(|border| &border.edges);
            // The way along each border with the face on its left, at a place in its middle
            let borders = sides().map(|&(edge, back)| {
                let piece = &parts.edges[edge as usize].curve;
                let t = (piece.start + piece.end) / 2.0;
                let way = piece.curve.derivatives(t)[1] * (piece.end - piece.start).signum();
                (piece, piece.curve.point(t), if back { -way } else { way })
            });
            let is_hollow = body.solid && face.reversed;
            match surface {
                // Straight lines run through these from border to border
                Surface::Plane { .. } | Surface::Cylinder { .. } => {}
                // The tip is no end of an edge
                Surface::Cone { frame, radius, half_angle } => {
                    let tip = frame.origin - frame.z * (radius / half_angle.tan());
                    let corners = face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]);
                    if corners.into_iter().any(|i| (body.mesh.points[i as usize] - tip).length() < 1e-6) {
                        self.point(tip);
                    }
                }
                _ if is_hollow && !matches!(surface, Surface::Spline(_)) => {}
                Surface::Sphere { frame, radius } => {
                    let mut carrier = Carrier::new(Shape::Ball { centre: frame.origin, radius: *radius });
                    let mut is_known = true;
                    for (piece, p, way) in borders {
                        let Curve::Circle { frame: ring, .. } = &piece.curve else {
                            is_known = false;
                            continue;
                        };
                        let out = (p - frame.origin) * if face.reversed { -1.0 } else { 1.0 };
                        let inwards = out.cross(way);
                        let across = if inwards.dot(ring.z) > 0.0 { -ring.z } else { ring.z };
                        carrier.normals.push((across, (ring.origin - frame.origin).dot(across) / radius));
                    }
                    is_known &= carrier.normals.len() < 2 || is_convex(&carrier.normals, frame, *radius, &parts, face);
                    let vague = if is_known { None } else { Some(self.tree(body)?) };
                    self.add(carrier, vague);
                }
                Surface::Torus { frame, major, minor } => {
                    let round = Round { frame: *frame, radii: [*major; 2], range: None, tube: *minor };
                    let vague = if sides().next().is_some() { Some(self.tree(body)?) } else { None };
                    let mut carrier = Carrier::new(Shape::Round(round));
                    limit_ring(&mut carrier, frame, *minor, face.reversed, borders);
                    self.add(carrier, vague);
                }
                Surface::Spline(spline) => {
                    let straight =
                        spline.degree_u == 1 && spline.count_u() == 2 || spline.degree_v == 1 && spline.count_v() == 2;
                    if straight {
                        // One of the two ends may be a tip
                        let (count_u, count_v) = (spline.count_u(), spline.count_v());
                        for row in
                            [spline.points[..count_v].to_vec(), spline.points[(count_u - 1) * count_v..].to_vec()]
                                .into_iter()
                                .chain(
                                    [0, count_v - 1]
                                        .map(|j| (0..count_u).map(|i| spline.points[i * count_v + j]).collect()),
                                )
                        {
                            if row.iter().all(|p| (*p - row[0]).length() < 1e-9) {
                                self.point(row[0]);
                            }
                        }
                    } else {
                        let corners = face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]);
                        self.free.extend(corners.map(|i| (body.mesh.points[i as usize], "a free surface")));
                    }
                }
            }
        }
        Ok(())
    }

    fn tree(&mut self, body: &Body) -> Result<usize> {
        self.trees.push(Tree::new(&body.mesh)?);
        Ok(self.trees.len() - 1)
    }
}

/// Whether the corners of a face on a ball keep all limits that its borders give: only then are these limits the face.
fn is_convex(limits: &[(Vec3, f64)], frame: &Frame, radius: f64, parts: &body::Topology, face: &body::Face) -> bool {
    let edges = face.loops.iter().flat_map(|border| &border.edges);
    edges.map(|(edge, _)| &parts.edges[*edge as usize].curve).all(|piece| {
        [0.0, 0.25, 0.5, 0.75, 1.0].iter().all(|part| {
            let p = piece.curve.point(piece.start + (piece.end - piece.start) * part);
            let n = (p - frame.origin) / radius;
            limits.iter().all(|(way, most)| n.dot(*way) <= most + 1e-7)
        })
    })
}

/// The limits that circles along and across a ring give.
fn limit_ring<'a>(
    carrier: &mut Carrier,
    frame: &Frame,
    minor: f64,
    reversed: bool,
    borders: impl Iterator<Item = (&'a Segment, Vec3, Vec3)>,
) {
    let mut ends = [None; 2];
    for (piece, p, way) in borders {
        let Curve::Circle { frame: ring, .. } = &piece.curve else { continue };
        let local = frame.local(p);
        let out = (frame.x * local.x + frame.y * local.y).unit().unwrap_or(Vec3::X);
        let centre = carrier.round().map_or(p, |round| frame.origin + out * round.radii[0]);
        let normal = (p - centre) * if reversed { -1.0 } else { 1.0 };
        let inwards = normal.cross(way);
        if ring.z.cross(frame.z).length() < 1e-9 {
            // The inner half of the tube never touches a plane
            if (p - centre).dot(out) > -1e-9 * minor {
                let across = if inwards.dot(frame.z) > 0.0 { -frame.z } else { frame.z };
                carrier.normals.push((across, (p - frame.origin).dot(across) / minor));
            }
        } else {
            let side = usize::from(inwards.dot(frame.z.cross(out)) < 0.0);
            ends[side] = Some(local.y.atan2(local.x));
        }
    }
    if let [Some(from), Some(to)] = ends
        && let Shape::Round(round) = &mut carrier.shape
    {
        round.range = Some((from, (to - from).rem_euclid(TAU)));
    }
}
