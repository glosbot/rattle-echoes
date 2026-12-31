// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels: narrow flat or conical faces between two faces, with a sharp edge to both.

use super::look::{Form, Look, SMOOTH};
use crate::Subject;
use geom::Curve;
use num::{Result, Vec3};

/// A bevel is narrower than this part of each neighbour across.
const NEIGHBOUR: f64 = 0.75;
/// And narrower than this part of its own length.
const LENGTH: f64 = 0.5;
/// The kinks on both sides stay below this, in radians: 80 degrees.
const STEEP: f64 = 1.4;
/// The kinks on both sides stay above this, in radians: 3 degrees.
const SHALLOW: f64 = 0.05;

/// A bevelled edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Bevelled {
    /// The width of the bevel face across, along its slant, in millimetres.
    pub width: f64,
    /// How far from the sharp edge that the two neighbours would make it begins, on the first and on the second.
    pub setbacks: [f64; 2],
    /// Between the first neighbour and the bevel, in radians: the turn from the normal of the one to that of the other.
    pub angle: f64,
    /// An outer corner taken away; false for a hollow corner filled.
    pub convex: bool,
    /// Along the edge, in millimetres.
    pub length: f64,
    /// The faces of the bevel, in rising order.
    pub faces: Vec<u32>,
    /// One face of each neighbouring surface, in the order of `setbacks`.
    pub between: [u32; 2],
}

/// One long border of a candidate, with the neighbour beyond it.
struct Side {
    edge: u32,
    other: u32,
    length: f64,
    /// The turn from the normal of the neighbour to that of the candidate, and the normals themselves.
    kink: f64,
    normals: [Vec3; 2],
    /// Where on the edge they were taken.
    point: Vec3,
    convex: bool,
}

impl Subject<'_> {
    /// The bevels up to `widest` millimetres of face width, sorted by the lowest number of their faces.
    ///
    /// A face is a bevel, not an ordinary slanted wall, when all of this holds: it is flat with two straight parallel long
    /// edges, or a cone between two circles; both edges are sharp (3 to 80 degrees) and fold the same way; the normal of
    /// the face lies between those of both neighbours, so that these meet beyond it when continued; its width is below
    /// three quarters of each neighbour across and below half of its own length; and it is at most `widest`. A countersink
    /// on a hole is a bevel too.
    pub fn bevels(&self, widest: f64) -> Result<Vec<Bevelled>> {
        Look::new(self)?.bevels(widest)
    }
}

impl Look<'_, '_> {
    pub(super) fn bevels(&self, widest: f64) -> Result<Vec<Bevelled>> {
        let mut found = Vec::new();
        for face in 0..self.number_of_faces() {
            if matches!(self.faces[face as usize].form, Form::Plane { .. })
                && let Some(bevel) = self.flat_bevel(face, widest)?
            {
                found.push(bevel);
            }
        }
        let cones: Vec<u32> =
            (0..self.number_of_faces()).filter(|&f| matches!(self.faces[f as usize].form, Form::Cone { .. })).collect();
        let same =
            |a: u32, b: u32| self.adjacent(a, b) && self.faces[a as usize].form.same(&self.faces[b as usize].form);
        for group in self.groups(&cones, same) {
            if let Some(bevel) = self.cone_bevel(&group, widest)? {
                found.push(bevel);
            }
        }
        found.sort_by_key(|bevel| bevel.faces.first().copied());
        Ok(found)
    }

    /// The neighbour beyond an edge, if the edge is sharp enough.
    fn side(&self, face: u32, other: u32, edge: u32) -> Result<Option<Side>> {
        let link = self.links[edge as usize];
        if link.kink < SHALLOW.max(SMOOTH) || link.kink > STEEP {
            return Ok(None);
        }
        let own = &self.s.topology.edges[edge as usize];
        let t = own.curve.start + (own.curve.end - own.curve.start) * 0.5;
        let border = self.s.border(edge, t)?;
        let [a, b] = border.sides;
        let (mine, theirs) = if a.face == face { (a.normal, b.normal) } else { (b.normal, a.normal) };
        let (length, kink, convex) = (own.length, link.kink, link.fold > 0.0);
        Ok(Some(Side { edge, other, length, kink, normals: [theirs, mine], point: border.point, convex }))
    }

    /// Whether a face reaches farther than `least` away from an edge. It stops at the first such point, as a large face
    /// with many holes has very many.
    fn reaches(&self, face: u32, edge: u32, least: f64) -> bool {
        let along = self.edge_points(edge, 32);
        let square = least * least;
        self.points(face).any(|p| along.iter().all(|q| (p - *q).dot(p - *q) >= square))
    }

    fn flat_bevel(&self, face: u32, widest: f64) -> Result<Option<Bevelled>> {
        // The straight edges, longest first.
        let mut straight = Vec::new();
        for &(other, edge) in &self.faces[face as usize].next {
            if matches!(self.s.topology.edges[edge as usize].curve.curve, Curve::Line { .. })
                && let Some(side) = self.side(face, other, edge)?
            {
                straight.push(side);
            }
        }
        straight.sort_by(|a, b| b.length.total_cmp(&a.length).then(a.edge.cmp(&b.edge)));
        for (i, one) in straight.iter().enumerate() {
            let curve = &self.s.topology.edges[one.edge as usize].curve;
            let Some(way) = (curve.end_point() - curve.start_point()).unit() else { continue };
            for two in &straight[i + 1..] {
                let far = &self.s.topology.edges[two.edge as usize].curve;
                let parallel =
                    (far.end_point() - far.start_point()).unit().is_some_and(|w| w.cross(way).length() < 1e-5);
                let off = far.start_point() - curve.start_point();
                let width = (off - way * off.dot(way)).length();
                if !parallel || width < 0.01 {
                    continue;
                }
                let between = angle(one.normals[0], two.normals[0]);
                let fits = one.convex == two.convex
                    && (between - one.kink - two.kink).abs() < 0.01
                    && width <= widest
                    && width <= LENGTH * one.length.min(two.length)
                    && self.reaches(one.other, one.edge, width / NEIGHBOUR)
                    && self.reaches(two.other, two.edge, width / NEIGHBOUR);
                if !fits {
                    continue;
                }
                return Ok(Some(bevelled(width, one, two, one.length.min(two.length), vec![face])));
            }
        }
        Ok(None)
    }

    fn cone_bevel(&self, faces: &[u32], widest: f64) -> Result<Option<Bevelled>> {
        let Some(line) = self.faces[faces[0] as usize].form.line() else { return Ok(None) };
        let form = self.faces[faces[0] as usize].form;
        let low = faces.iter().map(|&f| self.range(f, line.dir, line.origin)[0]).fold(f64::INFINITY, f64::min);
        let high = faces.iter().map(|&f| self.range(f, line.dir, line.origin)[1]).fold(f64::NEG_INFINITY, f64::max);
        let radii = [low, high].map(|t| form.radius_at(&line, t));
        let width = (high - low).hypot(radii[1] - radii[0]);
        let length = radii[0].min(radii[1]) * self.turn(faces, &line);
        if width < 0.01 || width > widest || width > LENGTH * length {
            return Ok(None);
        }
        // The borders at the two ends, each with its neighbour.
        let mut ends: [Vec<Side>; 2] = [Vec::new(), Vec::new()];
        for &face in faces {
            for &(other, edge) in &self.faces[face as usize].next {
                if faces.contains(&other) {
                    continue;
                }
                let [from, mean, to] = self.places(edge, &line);
                if to - from > 1e-3 {
                    continue;
                }
                let Some(side) = self.side(face, other, edge)? else { return Ok(None) };
                if (mean - low).abs() < 1e-3 {
                    ends[0].push(side);
                } else if (mean - high).abs() < 1e-3 {
                    ends[1].push(side);
                }
            }
        }
        let [Some(one), Some(two)] = [ends[0].first(), ends[1].first()] else { return Ok(None) };
        // The normals in the half plane through the axis.
        let meridian = |side: &Side| {
            let out = line.across(side.point).unit().unwrap_or(line.dir);
            Vec3::new(side.normals[0].dot(out), side.normals[0].dot(line.dir), 0.0)
        };
        let between = angle(meridian(one), meridian(two));
        let fits = one.convex == two.convex
            && (between - one.kink - two.kink).abs() < 0.01
            && self.reaches(one.other, one.edge, width / NEIGHBOUR)
            && self.reaches(two.other, two.edge, width / NEIGHBOUR);
        if !fits {
            return Ok(None);
        }
        Ok(Some(bevelled(width, one, two, length, faces.to_vec())))
    }
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// The bevel of a face of this width between two sides: the triangle of the face and the two neighbours continued.
fn bevelled(width: f64, one: &Side, two: &Side, length: f64, faces: Vec<u32>) -> Bevelled {
    let sum = (one.kink + two.kink).sin();
    Bevelled {
        width,
        setbacks: [width * two.kink.sin() / sum, width * one.kink.sin() / sum],
        angle: one.kink,
        convex: one.convex,
        length,
        faces,
        between: [one.other, two.other],
    }
}
