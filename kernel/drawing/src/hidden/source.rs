// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curves of the bodies that a view can show: edges, and outlines of round faces.

use super::cover::{Cover, Of};
use super::table::{Over, Table};
use super::{Kind, sight::Sight};
use body::{Body, Shapes, Topology, silhouette};
use geom::Segment;
use num::{Result, Vec3};

/// Two faces that meet with less than this angle, in radians, pass smoothly into each other: half a degree. The edges of
/// a file can be as rough as that.
const SMOOTH: f64 = std::f64::consts::PI / 360.0;
/// A face whose normal is this square to the look runs along it.
pub(super) const ALONG: f64 = 1e-7;
/// A bend below this, in 1/mm, is none: a radius of a kilometre.
const EVEN: f64 = 1e-6;
/// Places of an edge at which it is asked how its faces meet.
const LOOKS: usize = 7;

/// A curve that may be drawn.
pub(super) struct Source {
    pub curve: Segment,
    pub kind: Kind,
    pub body: usize,
    /// The faces beside it; for an edge with whether the face walks along it against its direction.
    pub faces: Vec<(u32, bool)>,
    pub table: Table,
    /// It belongs to a solid.
    pub solid: bool,
}

impl Source {
    pub fn over<'a>(&'a self, sight: &'a Sight) -> Over<'a> {
        Over { sight, curve: &self.curve }
    }

    fn of(&self, i: usize) -> Of {
        Of { body: self.body, face: self.faces[i].0 }
    }

    /// Whether the material of the body itself begins before the point, on the way to the viewer. `None` where the faces
    /// do not tell.
    pub fn is_inside(&self, cover: &Cover, t: f64) -> Option<bool> {
        if !self.solid {
            return None;
        }
        let [p, way, _] = self.curve.curve.derivatives(t);
        let towards = cover.sight.towards(p);
        if self.kind == Kind::Outline && self.faces.len() == 1 {
            let bend = cover.ground(self.of(0)).bend(p, towards)?;
            return (bend.abs() > EVEN * 1e-3).then_some(bend > 0.0);
        }
        if self.kind == Kind::Grid {
            return Some(cover.ground(self.of(0)).normal(p)?.dot(towards) < 0.0);
        }
        if self.faces.len() != 2 {
            return None;
        }
        let along = way.unit()?;
        let look = (towards - along * towards.dot(along)).unit()?;
        // Around the edge from the first face through the material to the second one
        let (one, two) = (self.side(cover, 0, p, along)?, self.side(cover, 1, p, along)?);
        let angle = |v: Vec3| v.dot(-one.1).atan2(v.dot(one.0)).rem_euclid(std::f64::consts::TAU);
        let (material, own) = (angle(two.0), angle(look));
        let near = |a: Vec3| (a - look).length() < ALONG * 10.0;
        for (side, i) in [(one, 0), (two, 1)] {
            if near(side.0) {
                // The look runs along the face: does the face bend away from it?
                let bend = cover.ground(self.of(i)).bend(p, towards)?;
                return Some(bend > -EVEN);
            }
        }
        // Where both faces lie on each other, there is a wedge without an angle, outside or inside
        if !(1e-6..=std::f64::consts::TAU - 1e-6).contains(&material) {
            return None;
        }
        Some(own < material)
    }

    /// The direction from the edge into a face, and the normal of that face.
    fn side(&self, cover: &Cover, i: usize, p: Vec3, along: Vec3) -> Option<(Vec3, Vec3)> {
        let normal = cover.ground(self.of(i)).normal(p)?;
        // Seen from outside, a face lies on the left of the way around it
        let walk = if self.faces[i].1 { -along } else { along };
        Some((normal.cross(walk).unit()?, normal))
    }

    /// Values that change their sign where the body begins or ceases to hide the curve, or where a face turns away.
    pub fn facing(&self, cover: &Cover, i: usize, t: f64) -> Option<f64> {
        let p = self.curve.curve.point(t);
        let towards = cover.sight.towards(p);
        let ground = cover.ground(self.of(i));
        if self.kind == Kind::Outline && self.faces.len() == 1 {
            return ground.bend(p, towards);
        }
        Some(ground.normal(p)?.dot(towards))
    }
}

/// All curves of a body.
pub(super) fn sources(
    cover: &Cover,
    shapes: &Shapes,
    (number, body, topology): (usize, &Body, &Topology),
    count: [u32; 2],
) -> Result<Vec<Source>> {
    let sight = &cover.sight;
    let mut walks: Vec<Vec<(u32, bool)>> = vec![Vec::new(); topology.edges.len()];
    for (face, one) in (0..).zip(&topology.faces) {
        for &(edge, reversed) in one.loops.iter().flat_map(|walk| &walk.edges) {
            walks[edge as usize].push((face, reversed));
        }
    }
    let mut found = Vec::new();
    for (edge, faces) in topology.edges.iter().zip(walks) {
        let kind = kind(cover, number, &edge.curve, &faces);
        let table = Table::new(sight, &edge.curve);
        found.push(Source { curve: edge.curve.clone(), kind, body: number, faces, table, solid: body.solid });
    }
    for wire in silhouette(shapes, body, topology, sight.view.look())? {
        for piece in wire.pieces {
            let faces = piece.faces.iter().map(|&face| (face, false)).collect();
            let table = Table::new(sight, &piece.curve);
            let kind = Kind::Outline;
            found.push(Source { curve: piece.curve, kind, body: number, faces, table, solid: body.solid });
        }
    }
    for (curve, face) in super::grid::grid(shapes, body, topology, count)? {
        let table = Table::new(sight, &curve);
        let faces = vec![(face, false)];
        found.push(Source { curve, kind: Kind::Grid, body: number, faces, table, solid: body.solid });
    }
    Ok(found)
}

/// How the faces beside an edge meet. A smooth edge along which one looks all the way is an outline.
fn kind(cover: &Cover, body: usize, curve: &Segment, faces: &[(u32, bool)]) -> Kind {
    let [one, two] = faces else { return Kind::Sharp };
    let grounds = [one, two].map(|face| cover.ground(Of { body, face: face.0 }));
    let mut turns = true;
    for i in 0..LOOKS {
        let p = curve.curve.point(curve.start + (curve.end - curve.start) * (i as f64 + 0.5) / LOOKS as f64);
        let [Some(a), Some(b)] = grounds.map(|ground| ground.normal(p)) else { return Kind::Sharp };
        if a.cross(b).length().atan2(a.dot(b)) > SMOOTH {
            return Kind::Sharp;
        }
        turns &= a.dot(cover.sight.towards(p)).abs() < ALONG;
    }
    if turns { Kind::Outline } else { Kind::Smooth }
}
