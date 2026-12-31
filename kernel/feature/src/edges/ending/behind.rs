// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Takes off a tool what lies behind the faces across the end of its edge.

use super::super::clipped;
use super::super::corner::Stop;
use super::super::cut::{Cut, crossing};
use super::super::ends::meets;
use super::super::path::Path;
use super::super::work::Work;
use super::super::{MARGIN, SAME, missing};
use super::Walls;
use crate::primitive::{End, cone, sphere, torus};
use crate::{Axis, Extrude, extrude};
use body::measure::Tree;
use body::{Body, Shapes};
use geom::{Frame, Surface};
use num::{Error, Fault, Result, Vec2, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

/// So many places are looked at along the way out of the body.
const STEPS: u32 = 400;

impl Work<'_> {
    /// The tool of an edge of which at least one end is at `Walls`, in one piece, with the sides of `tool`.
    pub(in super::super) fn walled(&self, cut: &Cut, stops: [Stop; 2]) -> Result<(Body, [bool; 2])> {
        match self.halves(cut, stops) {
            Err(error) if error.fault == Fault::Missing => self.notched(cut, stops)?.ok_or(error),
            other => other,
        }
    }

    /// A long arc whose ends lie in the same wall: its tool can close to a ring in which the wall leaves a notch.
    fn notched(&self, cut: &Cut, stops: [Stop; 2]) -> Result<Option<(Body, [bool; 2])>> {
        let (Path::Circle(_), [Some(wall), Some(other)]) =
            (cut.site.path, [0, 1].map(|end| self.wall(cut, stops[end], end)))
        else {
            return Ok(None);
        };
        let sorted = |wall: &Walls| wall.faces.iter().copied().collect::<BTreeSet<u32>>();
        if sorted(&wall) != sorted(&other) || !wall.inside || !other.inside {
            return Ok(None);
        }
        let mut ring = cut.clone();
        ring.site.corners = None;
        ring.site.ends = [0.0, TAU];
        let spared = self.on_faces(&ring, |_| [0.0, TAU])?;
        let tool = self.open_tool(&ring, ring.site.ends, true)?;
        let behind = self.solid_behind(&wall, &tool, 0.0)?;
        let left = body::by_tools(self.shapes, body::Work::Cut, &[&tool, &behind])?;
        // Else a part of the ring stands where the arc is not.
        Ok((body::pieces(&left)?.len() == 1).then_some((left, spared)))
    }

    /// Such a tool, made of two halves that meet between the ends.
    fn halves(&self, cut: &Cut, stops: [Stop; 2]) -> Result<(Body, [bool; 2])> {
        let site = &cut.site;
        let around = self.outline(cut)?;
        let mut limits = [site.ends; 2];
        for end in 0..2 {
            for q in &around {
                let at = self.leaves(cut, stops[end], end, *q)?;
                limits[0][end] = if end == 0 { limits[0][0].max(at) } else { limits[0][1].min(at) };
                limits[1][end] = if end == 0 { limits[1][0].min(at) } else { limits[1][1].max(at) };
            }
        }
        // Between these two the whole cross-section is free, and there the two halves meet.
        let [low, high] = limits[0];
        if high - low < 10.0 * SAME {
            return Err(cut.too_large());
        }
        let middle = ((site.ends[0] + site.ends[1]) / 2.0).clamp(low + (high - low) / 4.0, high - (high - low) / 4.0);
        let rows = |q: Vec2| [0, 1].map(|end| self.leaves(cut, stops[end], end, q).unwrap_or(site.ends[end]));
        let spared = self.on_faces(cut, rows)?;
        let mut halves = Vec::new();
        for end in 0..2 {
            halves.push(match (self.wall(cut, stops[end], end), stops[end]) {
                (Some(wall), _) => self.half(cut, end, middle, limits[1][end], &wall)?,
                (None, other) => {
                    let mut half = cut.clone();
                    half.site.ends[1 - end] = middle;
                    self.tool(&half, if end == 0 { [other, Stop::Square] } else { [Stop::Square, other] })?.0
                }
            });
        }
        Ok((body::by_tools(self.shapes, body::Work::Join, &halves.iter().collect::<Vec<&Body>>())?, spared))
    }

    /// What cuts off the tool at one end, if not a flat face square to it. A flat face across an arc is a wall like others.
    fn wall(&self, cut: &Cut, stop: Stop, end: usize) -> Option<Walls> {
        let site = &cut.site;
        match (stop, site.path) {
            (Stop::Walls(number), _) => Some(self.walls[number].clone()),
            (Stop::Face(face), Path::Circle(_)) => {
                let mut wall = Walls { faces: vec![face], all: true, inside: false };
                let [at, other] = [site.ends[end], site.ends[1 - end]];
                let near = site.path.point(at + (other - at) * 0.02, site.at);
                wall.inside = wall.before(self.shapes, self.topology, near) < 0.0;
                Some(wall)
            }
            _ => None,
        }
    }

    /// Places around the cross-section, close enough to see where a round wall cuts it.
    fn outline(&self, cut: &Cut) -> Result<Vec<Vec2>> {
        let hub = crossing(&cut.site, [if cut.site.outer { 2.0 * MARGIN } else { -2.0 * MARGIN }; 2])?;
        let mut corners = vec![cut.contact[0]];
        corners.extend(&cut.between);
        corners.extend([cut.contact[1], hub]);
        let mut all = Vec::new();
        for (k, q) in corners.iter().enumerate() {
            let next = corners[(k + 1) % corners.len()];
            let parts = if k + 2 < corners.len() { 1 } else { 8 };
            all.extend((0..parts).map(|part| *q + (next - *q) * (f64::from(part) / f64::from(parts))));
        }
        if matches!(cut.site.path, Path::Circle(_)) && all.iter().any(|q| q.x < 0.0) {
            return Err(missing("a rounding larger than the corner that it runs around, which ends at a round wall"));
        }
        Ok(all)
    }

    /// The parameter at which a place of the cross-section comes to the end of the tool.
    fn leaves(&self, cut: &Cut, stop: Stop, end: usize, q: Vec2) -> Result<f64> {
        let site = &cut.site;
        let own = site.ends[end];
        let plane = match stop {
            Stop::At(at) => return Ok(at),
            Stop::Square | Stop::Flat(_) | Stop::Through(_) => return Ok(own),
            Stop::Mitre(plane) => plane,
            Stop::Face(face) => match &self.shapes.surfaces[self.topology.faces[face as usize].surface as usize] {
                Surface::Plane { frame } => *frame,
                _ => return Ok(own),
            },
            Stop::Wall(face) => return Ok(clipped::meets(self.shapes, self.topology, cut, end, face, q)),
            Stop::Walls(number) => return self.crosses(cut, &self.walls[number], end, q),
        };
        Ok(meets(&site.path, q, &plane, own).unwrap_or(own))
    }

    /// The same for walls: from the end of the edge back to where the place is free, or on to where it no longer is.
    fn crosses(&self, cut: &Cut, walls: &Walls, end: usize, q: Vec2) -> Result<f64> {
        let site = &cut.site;
        let own = site.ends[end];
        let out = if end == 0 { -1.0 } else { 1.0 };
        let long = site.ends[1] - site.ends[0];
        let free = |at: f64| walls.free(self.shapes, self.topology, site.path.point(at, q)) > 0.0;
        let begins = free(own);
        // The steps are small beside the cross-section, and grow with the way.
        let small = (cut.reach[0] + cut.reach[1]) / 100.0;
        let (small, far) = match site.path {
            Path::Line(_) => (small, 40.0 * (cut.reach[0] + cut.reach[1])),
            Path::Circle(_) => (small / site.at.x, (TAU - long).min(PI) * 0.99),
        };
        let far = if begins { far } else { long };
        let way = if begins { out } else { -out };
        let mut before = 0.0;
        for k in 1..=STEPS {
            let share = f64::from(k) / f64::from(STEPS);
            let here = (small * f64::from(k)).max(far * share * share).min(far);
            if free(own + way * here) != begins {
                let (mut low, mut high) = (before, here);
                for _ in 0..60 {
                    let middle = (low + high) / 2.0;
                    if free(own + way * middle) == begins { low = middle } else { high = middle }
                }
                return Ok(own + way * high);
            }
            before = here;
        }
        if begins {
            Err(missing("a bevel or rounding that is wider than the round wall or the tip in which its edge ends"))
        } else {
            Err(cut.too_large())
        }
    }

    /// Refuses what does not end on the faces beside the edge, and what runs into something there.
    fn on_faces(&self, cut: &Cut, rows: impl Fn(Vec2) -> [f64; 2]) -> Result<[bool; 2]> {
        let edge = match cut.site.path {
            Path::Line(_) if (0..2).any(|side| !cut.site.flat(self.shapes, self.topology, side)) => {
                self.skin.edge(&cut.site)?
            }
            _ => cut.site.at,
        };
        self.fits(cut, edge, rows)
    }

    /// The tool of one half of the edge, from `middle` to the walls at this end.
    fn half(&self, cut: &Cut, end: usize, middle: f64, last: f64, walls: &Walls) -> Result<Body> {
        let site = &cut.site;
        let size = cut.reach[0] + cut.reach[1];
        let beyond = match site.path {
            Path::Line(_) => size * 0.25 + 1.0,
            Path::Circle(_) => ((size * 0.25 + 1.0) / site.at.x).min(0.1),
        };
        let far = last + if end == 0 { -beyond } else { beyond };
        let ends = if end == 0 { [far, middle] } else { [middle, far] };
        let long = self.open_tool(cut, ends, true)?;
        // What is filled in may end inside the material. There it needs no wall that lies exactly in that of the body.
        let deep = if site.outer || walls.inside { 0.0 } else { MARGIN };
        let behind = self.solid_behind(walls, &long, deep)?;
        let left = body::by_tools(self.shapes, body::Work::Cut, &[&long, &behind])?;
        let near = site.path.point(middle, site.at);
        let mut kept = None;
        for piece in body::pieces(&left)? {
            let away = Tree::new(&piece.mesh)?.nearest(near).distance.abs();
            if kept.as_ref().is_none_or(|(least, _)| away < *least) {
                kept = Some((away, piece));
            }
        }
        let Some((_, kept)) = kept else { return Err(cut.too_large()) };
        // The far end of the long tool has to be gone.
        let reached = |p: &Vec3| {
            let at = site.path.place(*p).0;
            let at = if matches!(site.path, Path::Circle(_)) { geom::angle_near(at, far) } else { at };
            (at - far).abs() * site.at.x.max(1.0) < SAME
        };
        let used = kept.mesh.triangles.iter().flatten().map(|point| &kept.mesh.points[*point as usize]);
        if used.into_iter().any(reached) {
            return Err(missing("a bevel or rounding that goes around the wall in which its edge ends"));
        }
        Ok(kept)
    }

    /// A solid of what a tool must not take: all that lies on the other side of the walls, around the tool. It begins
    /// so `deep` behind them.
    fn solid_behind(&self, walls: &Walls, tool: &Body, deep: f64) -> Result<Body> {
        let mut own = self.shapes.clone();
        let bounds = body::measure::bounds(&tool.mesh, &Frame::WORLD)?;
        let (middle, size) = (bounds.middle(), bounds.size());
        let radius = size.length() / 2.0 + 1.0;
        let mut parts = Vec::new();
        for face in &walls.faces {
            let face = &self.topology.faces[*face as usize];
            // What lies behind this face alone, or what lies before it when that is to be taken off.
            let before = walls.inside;
            let surface = &self.shapes.surfaces[face.surface as usize];
            let deeper = deeper(surface, if face.reversed { deep } else { -deep })?;
            let mut part = behind(&mut own, &deeper, face.reversed != before, middle, radius)?;
            for surface in &mut part.mesh.surfaces {
                if deep > 0.0 || *surface != face.surface {
                    *surface = self.air;
                }
            }
            parts.push(part);
        }
        // Before "all" is before any of them.
        let common = walls.all != walls.inside;
        let mut parts = parts.into_iter();
        let mut result = parts.next().ok_or_else(|| Error::broken("a wall has no face"))?;
        for part in parts {
            let work = if common { body::Work::Intersect } else { body::Work::Join };
            result = body::by_tools(self.shapes, work, &[&result, &part])?;
        }
        Ok(result)
    }
}

/// A surface moved along its normals.
fn deeper(surface: &Surface, by: f64) -> Result<Surface> {
    let mut moved = surface.clone();
    if by != 0.0 {
        match &mut moved {
            Surface::Plane { frame } => frame.origin = frame.origin + frame.z * by,
            Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => *radius += by,
            Surface::Cone { radius, half_angle, .. } => *radius += by / half_angle.cos(),
            Surface::Torus { minor, .. } => *minor += by,
            Surface::Spline(_) => return Err(missing("a bevel or rounding that ends in a spline surface")),
        }
    }
    Ok(moved)
}

/// The part of space around a place, as wide as `radius` at least, on one side of a surface: where the normal comes
/// from, or with `turned` where it points.
fn behind(shapes: &mut Shapes, surface: &Surface, turned: bool, middle: Vec3, radius: f64) -> Result<Body> {
    let block = |shapes: &mut Shapes, frame: Frame, low: f64, high: f64| {
        let r = radius * 1.5;
        let corner = |x: f64, y: f64| Vec3::new(x, y, 0.0);
        let corners = [corner(-r, -r), corner(r, -r), corner(r, r), corner(-r, r)];
        let side = |k: usize| {
            let (from, to) = (corners[k], corners[(k + 1) % 4]);
            let long = (to - from).length();
            let curve = geom::Curve::Line { origin: from, direction: (to - from) * (1.0 / long) };
            (k as u32, geom::Segment { curve, start: 0.0, end: long })
        };
        let borders = [(0..4).map(side).collect()];
        extrude(
            shapes,
            &Extrude { place: frame, borders: &borders, start: low, end: high, taper: [0.0; 2], solid: true },
        )
    };
    let inner = match surface {
        Surface::Plane { frame } => {
            let foot = middle - frame.z * (middle - frame.origin).dot(frame.z);
            let own = Frame { origin: foot, ..*frame };
            let high = (middle - foot).length() + radius * 1.5;
            return if turned { block(shapes, own, 0.0, high) } else { block(shapes, own, -high, 0.0) };
        }
        Surface::Cylinder { frame, radius: own } => {
            let at = (middle - frame.origin).dot(frame.z);
            let end = |at: f64| End { centre: frame.origin + frame.z * at, radius: *own };
            cone(shapes, end(at - radius * 1.5), end(at + radius * 1.5))?
        }
        Surface::Cone { frame, radius: own, half_angle } => {
            let at = (middle - frame.origin).dot(frame.z);
            let slope = half_angle.tan();
            let tip = -own / slope;
            let mut heights = [at - radius * 1.5, at + radius * 1.5];
            // Only the side of the tip on which the place lies
            if (at - tip) * slope <= 0.0 {
                return Err(missing("a bevel or rounding that ends at the tip of a cone"));
            }
            if slope > 0.0 {
                heights[0] = heights[0].max(tip)
            } else {
                heights[1] = heights[1].min(tip)
            }
            let end = |at: f64| {
                let wide = own + at * slope;
                End { centre: frame.origin + frame.z * at, radius: if wide < SAME { 0.0 } else { wide } }
            };
            cone(shapes, end(heights[0]), end(heights[1]))?
        }
        Surface::Sphere { frame, radius: own } => sphere(shapes, frame.origin, *own)?,
        Surface::Torus { frame, major, minor } => {
            torus(shapes, &Axis { origin: frame.origin, direction: frame.z }, *major, *minor)?
        }
        Surface::Spline(_) => return Err(missing("a bevel or rounding that ends in a spline surface")),
    };
    if !turned {
        return Ok(inner);
    }
    let all = block(shapes, Frame { origin: middle, ..Frame::WORLD }, -radius * 1.5, radius * 1.5)?;
    body::by_tools(shapes, body::Work::Cut, &[&all, &inner])
}
