// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The skin at a distance from a body without inner edges, with round edges: the sum with a ball.
//!
//! Every face is moved outwards along its normal. Around an edge the ball leaves a part of a tube, around a corner a part of
//! a ball. Between these new faces there are no kinks, and no two of them cross unless parts of the body come closer to each
//! other than the ball is wide; that is looked for at the end.

use super::parts::{SMOOTH, bend};
use crate::checks::missing;
use crate::sweep::crossing;
use body::exact::{self, Loop, Side};
use body::{Body, Shapes, Topology, faces};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};

/// Normals and places that differ by less are the same.
const SAME: f64 = 1e-7;
/// Radii below this, in millimetres, are none.
const LEAST: f64 = 1e-6;

struct Builder<'a> {
    faces: &'a Topology,
    radius: f64,
    whole: exact::Body,
    /// The new corners: at which old one, in which direction, and their number.
    corners: Vec<(Vec3, Vec3, u32)>,
    /// The arcs around the old corners: from one new corner to another, and the edge.
    arcs: Vec<([u32; 2], u32)>,
    /// For each old edge its new edges on the face that walks it from its start and on the other one.
    edges: Vec<[u32; 2]>,
    /// The borders of what is left around each old corner, as pieces that hang together, with its place.
    balls: Vec<(Vec3, Vec<Side>)>,
}

/// The body with everything around it that is no farther away than `radius`.
pub(super) fn rounded(shapes: &mut Shapes, body: &Body, faces: &Topology, radius: f64) -> Result<Body> {
    let whole = exact::Body { solid: true, ..exact::Body::default() };
    let mut builder =
        Builder { faces, radius, whole, corners: Vec::new(), arcs: Vec::new(), edges: Vec::new(), balls: Vec::new() };
    for number in 0..faces.edges.len() as u32 {
        builder.edge(shapes, number)?;
    }
    for number in 0..faces.faces.len() {
        builder.face(shapes, body, number)?;
    }
    builder.corners()?;
    let result = faces::body(shapes, &builder.whole)?;
    crossing::apart(shapes, &result, false).map_err(|error| {
        let text = error.to_string();
        let place = text.rfind('(').map_or("", |at| &text[at..]);
        missing(&format!("a Minkowski sum in which a ball closes a gap between round faces, near {place},"))
    })?;
    Ok(result)
}

impl Builder<'_> {
    fn corner(&mut self, at: Vec3, way: Vec3) -> u32 {
        let known = |(p, n, _): &&(Vec3, Vec3, u32)| (*p - at).length() < SAME && (*n - way).length() < SAME;
        if let Some((_, _, number)) = self.corners.iter().find(known) {
            return *number;
        }
        let number = self.whole.corners.len() as u32;
        self.whole.corners.push(at + way * self.radius);
        self.corners.push((at, way, number));
        number
    }

    fn add(&mut self, curve: Segment, start: u32, end: u32) -> u32 {
        self.whole.edges.push(exact::Edge { curve, start, end });
        self.whole.edges.len() as u32 - 1
    }

    /// The arc around an old corner from one direction to another.
    fn arc(&mut self, at: Vec3, from: Vec3, to: Vec3) -> Result<Side> {
        let ends = [self.corner(at, from), self.corner(at, to)];
        for (known, edge) in &self.arcs {
            if *known == ends {
                return Ok(Side { edge: *edge, forward: true });
            }
            if *known == [ends[1], ends[0]] {
                return Ok(Side { edge: *edge, forward: false });
            }
        }
        let frame = Frame::new(at, from.cross(to), from)
            .ok_or_else(|| Error::broken("a Minkowski sum: an edge without a bend"))?;
        let angle = from.cross(to).length().atan2(from.dot(to));
        let curve = Segment { curve: Curve::Circle { frame, radius: self.radius }, start: 0.0, end: angle };
        let edge = self.add(curve, ends[0], ends[1]);
        self.arcs.push((ends, edge));
        Ok(Side { edge, forward: true })
    }

    /// The new edges beside an old one, and the tube between them.
    fn edge(&mut self, shapes: &Shapes, number: u32) -> Result<()> {
        let old = &self.faces.edges[number as usize];
        let looks = [0.0, 0.37, 0.71, 1.0].map(|share| bend(shapes, self.faces, number, share));
        let [first, second, third, last] = looks;
        let looks = [first?, second?, third?, last?];
        let is_smooth = looks.iter().all(|look| look.sine.abs() <= SMOOTH);
        let place = looks[1].at;
        let lost = |what: &str| {
            missing(&format!("a Minkowski sum of a ball with {what}, at {:.3} {:.3} {:.3},", place.x, place.y, place.z))
        };
        if !is_smooth && looks.iter().any(|look| look.sine <= SMOOTH) {
            return Err(lost("an edge that runs out into a smooth face"));
        }
        let [start, end] = [0, 3].map(|i| &looks[i]);
        let mut made = [0; 2];
        let mut rounds = [None; 2];
        for side in 0..if is_smooth { 1 } else { 2 } {
            let ways = looks.each_ref().map(|look| look.normals[side]);
            let curve = self.shifted(&old.curve, &looks.each_ref().map(|look| look.at), &ways);
            let curve = curve.ok_or_else(|| lost("an edge that is no line and no circle with even sides"))?;
            let corners = if old.corners.is_some() {
                [self.corner(start.at, ways[0]), self.corner(end.at, ways[3])]
            } else {
                self.whole.corners.push(curve.start_point());
                [self.whole.corners.len() as u32 - 1; 2]
            };
            if let Curve::Circle { radius, .. } = &curve.curve {
                rounds[side] = Some(*radius);
            }
            made[side] = self.add(curve, corners[0], corners[1]);
        }
        if is_smooth {
            self.edges.push([made[0]; 2]);
            return Ok(());
        }
        self.edges.push(made);
        let surface = match &old.curve.curve {
            Curve::Line { direction, .. } => {
                let frame = Frame::around(start.at, *direction);
                let frame = frame.ok_or_else(|| Error::broken("a Minkowski sum: an edge without a direction"))?;
                Surface::Cylinder { frame, radius: self.radius }
            }
            Curve::Circle { frame, radius } => Surface::Torus { frame: *frame, major: *radius, minor: self.radius },
            _ => return Err(lost("an edge that is no line and no circle")),
        };
        // The left face walks its edge forwards, so the tube walks it backwards, and the other one the other way round
        let (left, right) = (Side { edge: made[0], forward: false }, Side { edge: made[1], forward: true });
        let loops = if old.corners.is_some() {
            let ahead = self.arc(end.at, end.normals[1], end.normals[0])?;
            let back = self.arc(start.at, start.normals[0], start.normals[1])?;
            self.balls.push((end.at, vec![turned(ahead)]));
            self.balls.push((start.at, vec![turned(back)]));
            vec![Loop::Edges(vec![right, ahead, left, back])]
        } else {
            vec![Loop::Edges(vec![right]), Loop::Edges(vec![left])]
        };
        self.whole.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: false, loops });
        Ok(())
    }

    /// A curve moved along the normals of a face beside it. `None` where that is no line and no circle.
    fn shifted(&self, old: &Segment, places: &[Vec3; 4], ways: &[Vec3; 4]) -> Option<Segment> {
        let curve = match &old.curve {
            Curve::Line { origin, direction } => {
                Curve::Line { origin: *origin + ways[0] * self.radius, direction: *direction }
            }
            Curve::Circle { frame, radius } => {
                let out = (places[0] - frame.origin) / *radius;
                let grown = radius + self.radius * ways[0].dot(out);
                if grown < LEAST {
                    return None;
                }
                let origin = frame.origin + frame.z * (self.radius * ways[0].dot(frame.z));
                Curve::Circle { frame: Frame { origin, ..*frame }, radius: grown }
            }
            _ => return None,
        };
        let new = Segment { curve, start: old.start, end: old.end };
        let shares = [0.0, 0.37, 0.71, 1.0];
        let fits = shares.iter().zip(places.iter().zip(ways)).all(|(share, (p, way))| {
            let there = new.curve.point(new.start + (new.end - new.start) * share);
            (there - (*p + *way * self.radius)).length() < 10.0 * SAME
        });
        fits.then_some(new)
    }

    fn face(&mut self, shapes: &Shapes, body: &Body, number: usize) -> Result<()> {
        let old = &self.faces.faces[number];
        let r = if old.reversed { -self.radius } else { self.radius };
        let place = body.mesh.points[body.mesh.triangles[old.triangles[0] as usize][0] as usize];
        let lost = |what: &str| {
            missing(&format!("a Minkowski sum of a ball with {what}, at {:.3} {:.3} {:.3},", place.x, place.y, place.z))
        };
        let small = |radius: f64| {
            if radius < LEAST { Err(lost("a hollow round face into which it does not fit")) } else { Ok(radius) }
        };
        let mut loops: Vec<Loop> = Vec::new();
        for border in &old.loops {
            let side = |(edge, back): &(u32, bool)| Side {
                edge: self.edges[*edge as usize][usize::from(*back)],
                forward: !back,
            };
            loops.push(Loop::Edges(border.edges.iter().map(side).collect()));
        }
        let surface = match &shapes.surfaces[old.surface as usize] {
            Surface::Plane { frame } => {
                Surface::Plane { frame: Frame { origin: frame.origin + frame.z * r, ..*frame } }
            }
            Surface::Cylinder { frame, radius } => Surface::Cylinder { frame: *frame, radius: small(radius + r)? },
            Surface::Sphere { frame, radius } => Surface::Sphere { frame: *frame, radius: small(radius + r)? },
            Surface::Torus { frame, major, minor } => {
                Surface::Torus { frame: *frame, major: *major, minor: small(minor + r)? }
            }
            Surface::Cone { frame, radius, half_angle } => {
                let tip = |radius: f64| frame.origin - frame.z * (radius / half_angle.tan());
                let corners = old.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]);
                let has_tip =
                    corners.into_iter().any(|i| (body.mesh.points[i as usize] - tip(*radius)).length() < LEAST);
                if has_tip && !old.reversed {
                    return Err(lost("the tip of a cone on a body with holes"));
                }
                // Counted anew in the plane of the origin, where the radius may not fall below 0
                let grown = radius + r / half_angle.cos();
                if has_tip {
                    self.whole.corners.push(tip(grown));
                    loops.push(Loop::Corner(self.whole.corners.len() as u32 - 1));
                }
                let up = if grown < LEAST { 2.0 * (LEAST - grown) + 1.0 } else { 0.0 };
                let frame = Frame { origin: frame.origin + frame.z * (up / half_angle.tan()), ..*frame };
                Surface::Cone { frame, radius: grown + up, half_angle: *half_angle }
            }
            Surface::Spline(_) => return Err(lost("a free surface on a body that is not convex")),
        };
        self.whole.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: old.reversed, loops });
        Ok(())
    }

    /// The parts of balls around the old corners.
    fn corners(&mut self) -> Result<()> {
        let mut open = std::mem::take(&mut self.balls);
        while let Some((at, _)) = open.first() {
            let at = *at;
            let mut here: Vec<Side> = Vec::new();
            open.retain(|(p, sides)| {
                let is_here = (*p - at).length() < SAME;
                if is_here {
                    here.extend(sides);
                }
                !is_here
            });
            // Two tubes that end in the same arc go on into each other
            let mut rest: Vec<Side> = Vec::new();
            for side in here {
                match rest.iter().position(|other| *other == turned(side)) {
                    Some(place) => drop(rest.remove(place)),
                    None => rest.push(side),
                }
            }
            let ends = |side: Side| {
                let edge = &self.whole.edges[side.edge as usize];
                if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
            };
            let mut loops = Vec::new();
            while let Some(first) = rest.pop() {
                let mut chain = vec![first];
                while let Some(last) = chain.last()
                    && ends(*last)[1] != ends(first)[0]
                {
                    let next = rest.iter().position(|side| ends(*side)[0] == ends(*last)[1]);
                    let next = next.ok_or_else(|| Error::broken("a Minkowski sum: a corner with an open border"))?;
                    chain.push(rest.remove(next));
                }
                loops.push(Loop::Edges(chain));
            }
            if !loops.is_empty() {
                let surface = Surface::Sphere { frame: Frame { origin: at, ..Frame::WORLD }, radius: self.radius };
                self.whole.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: false, loops });
            }
        }
        Ok(())
    }
}

fn turned(side: Side) -> Side {
    Side { edge: side.edge, forward: !side.forward }
}
