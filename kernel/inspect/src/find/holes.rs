// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Holes: round hollow walls about one axis, from their mouth to their end.

use super::look::{Form, Line, Look, PARALLEL, SAME};
use super::walls::Wall;
use crate::Subject;
use feature::Axis;
use num::Result;
use std::f64::consts::PI;

/// A hole covers more than half a turn by at least this, in radians; less is a rounding or the end of a slot.
const HALF: f64 = 0.01;
/// The facets of a cone or a ball come this close to its tip, in millimetres.
const TIP: f64 = 0.05;

/// One piece of a hole along its axis, from the mouth on. Diameters and depths are in millimetres, angles in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// A round wall.
    Cylinder {
        /// Across.
        diameter: f64,
        /// Along the axis.
        depth: f64,
    },
    /// `from` is the diameter nearer to the mouth, `angle` the full angle between the walls. A drill point goes to 0.
    Cone {
        /// The diameter nearer to the mouth.
        from: f64,
        /// The diameter farther from it.
        to: f64,
        /// The full angle between the walls.
        angle: f64,
        /// Along the axis.
        depth: f64,
    },
    /// A flat step, across the axis.
    Ring {
        /// The diameter of the wider wall.
        outer: f64,
        /// The diameter of the narrower one.
        inner: f64,
    },
    /// A rounded edge or corner inside, part of a ring-shaped surface; `radius` is that of its cross-section.
    Rounding {
        /// Of its cross-section.
        radius: f64,
        /// The diameter at the end nearer to the mouth.
        from: f64,
        /// The diameter at the other end.
        to: f64,
        /// Along the axis.
        depth: f64,
    },
    /// The round end of a ball mill.
    Ball {
        /// Of the ball.
        diameter: f64,
        /// How far the end reaches along the axis.
        depth: f64,
    },
}

/// How a hole ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bottom {
    /// It opens to the outside.
    None,
    /// It opens into a hollow: on the wall of a round bore across it, or of a ball inside.
    Hollow,
    /// A flat floor.
    Flat,
    /// A drill point, with its full angle in radians.
    Tip(f64),
    /// The round end of a ball mill.
    Ball,
    /// A floor of any other shape: slanted, domed or a free surface.
    Other,
}

/// What a hole is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleKind {
    /// One cylinder.
    Simple,
    /// A wider cylinder with a flat step above a narrower one.
    Counterbore,
    /// A cone that opens to the mouth above a cylinder.
    Countersink,
    /// A cone alone.
    Tapered,
    /// Anything else with several pieces.
    Stepped,
}

/// A round hole.
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    /// The origin lies where the axis meets the face of the mouth, the direction points into the material.
    pub axis: Axis,
    /// From the mouth to the end.
    pub steps: Vec<Step>,
    /// How it ends.
    pub bottom: Bottom,
    /// Both ends open to the outside: `bottom` is then `Bottom::None`.
    pub through: bool,
    /// Along the axis from the mouth to the deepest place, the point of a drill included, in millimetres.
    pub depth: f64,
    /// What its steps make of it.
    pub kind: HoleKind,
    /// The narrowest cylinder, or the narrow end of a tapered hole, in millimetres.
    pub diameter: f64,
    /// At the mouth, roundings left aside.
    pub mouth_diameter: f64,
    /// Of a counterbore or countersink: how deep it goes; 0 otherwise.
    pub mouth_depth: f64,
    /// The full angle of a countersink in radians.
    pub mouth_angle: Option<f64>,
    /// The full angle of a drill point in radians.
    pub tip_angle: Option<f64>,
    /// The faces of the walls, the steps and the floor, in rising order.
    pub faces: Vec<u32>,
}

/// A piece of the profile before it is turned to face the mouth.
struct Piece {
    range: [f64; 2],
    form: Option<Form>,
    /// Of a flat step: outer and inner radius.
    ring: [f64; 2],
    /// Of a ring-shaped rounding: whether it lies outside the middle circle of its tube.
    outside: bool,
    faces: Vec<u32>,
}

impl Subject<'_> {
    /// The holes of the body, sorted by the lowest number of their faces.
    ///
    /// A hole is a group of round walls about one axis whose outside looks to that axis and that covers more than half a
    /// turn: cylinders, cones, roundings and ball ends, with the flat steps between. Several faces of one wall are one hole,
    /// and so is a wall that a crossing hole cuts apart; walls with a plain gap between them, as in two lugs, are two
    /// holes (see [`aligned`](crate::aligned)). A wall closed at both ends is a cavity and no hole, and a floor with
    /// something standing on it makes a groove or pocket.
    ///
    /// A floor is whatever closes an end within the radius of the walls: flat, a drill point, a ball, or `Bottom::Other`
    /// for a slanted, domed or free one. An open end leads outside (`Bottom::None`) or into a round bore or ball
    /// (`Bottom::Hollow`); into a hollow of flat walls it counts as outside. **Not listed:** a hole whose wall is a spline
    /// surface, as the sides of an elliptical cut are; its faces stay in `Features::plain`.
    pub fn holes(&self) -> Result<Vec<Hole>> {
        Look::new(self)?.holes()
    }
}

impl Look<'_, '_> {
    pub(super) fn holes(&self) -> Result<Vec<Hole>> {
        let mut found = Vec::new();
        for wall in self.walls(true) {
            if let Some(hole) = self.hole(&wall)? {
                found.push(hole);
            }
        }
        found.sort_by_key(|hole| hole.faces.first().copied());
        Ok(found)
    }

    fn hole(&self, wall: &Wall) -> Result<Option<Hole>> {
        let straight: Vec<u32> = wall
            .faces
            .iter()
            .copied()
            .filter(|&f| matches!(self.faces[f as usize].form, Form::Cylinder { .. } | Form::Cone { .. }))
            .collect();
        if straight.is_empty() || self.turn(&straight, &wall.line) <= PI + HALF {
            return Ok(None);
        }
        let line = wall.line;
        let pieces: Vec<Piece> = wall.faces.iter().map(|&f| self.piece(f, &line)).collect();
        let low = pieces.iter().map(|p| p.range[0]).fold(f64::INFINITY, f64::min);
        let high = pieces.iter().map(|p| p.range[1]).fold(f64::NEG_INFINITY, f64::max);
        let rings = self.rings(wall);
        let stepped: Vec<u32> = rings.iter().flat_map(|piece| piece.faces.iter().copied()).collect();
        let Some(beyond) = self.beyond(wall, [low, high], &stepped) else { return Ok(None) };
        let mut pieces = pieces;
        pieces.extend(rings);
        let ends = [self.end(wall, &beyond.floors, low, -1.0), self.end(wall, &beyond.floors, high, 1.0)];
        // The mouth is the open end, one to the outside before one to a hollow; of two the wider one, then the higher.
        let mouth = match (ends[0].closed, ends[1].closed) {
            (Some(_), Some(_)) => return Ok(None),
            (Some(_), None) => 1,
            (None, Some(_)) => 0,
            (None, None) if ends[0].hollow != ends[1].hollow => usize::from(ends[0].hollow),
            (None, None) => {
                let wide = [low, high].map(|t| radius_near(&pieces, &line, t));
                if (wide[0] - wide[1]).abs() > SAME {
                    usize::from(wide[1] > wide[0])
                } else {
                    let higher = [line.dir.z, line.dir.y, line.dir.x].into_iter().find(|c| c.abs() > PARALLEL);
                    usize::from(higher.is_some_and(|c| c > 0.0))
                }
            }
        };
        let (from, to) = (ends[mouth].at, ends[1 - mouth].at);
        let sign = if to > from { 1.0 } else { -1.0 };
        let steps = self.profile(&line, pieces, from, to);
        let depth = (to - from).abs();
        let open = if ends[1 - mouth].hollow { Bottom::Hollow } else { Bottom::None };
        let bottom = ends[1 - mouth].closed.unwrap_or(open);
        let through = bottom == Bottom::None && !ends[mouth].hollow;
        let mut faces: Vec<u32> = wall.faces.clone();
        faces.extend(ends.iter().flat_map(|end| end.faces.iter().copied()));
        faces.extend(stepped);
        faces.extend(beyond.steps);
        faces.sort_unstable();
        faces.dedup();
        let axis = Axis { origin: line.point(from), direction: line.dir * sign };
        Ok(Some(Hole { through, ..describe(axis, steps, bottom, depth, faces) }))
    }

    /// The extent of a face along the line, exact at tips of cones and balls.
    fn piece(&self, face: u32, line: &Line) -> Piece {
        let form = self.faces[face as usize].form;
        let mut range = self.range(face, line.dir, line.origin);
        let points: Vec<f64> = match form {
            Form::Sphere { centre, radius } => {
                vec![line.along(centre) - radius, line.along(centre) + radius]
            }
            Form::Cone { line: own, radius, slope } if slope.abs() > 1e-9 => {
                vec![line.along(own.point(-radius / slope))]
            }
            _ => Vec::new(),
        };
        for t in points {
            if t < range[0] && range[0] - t < TIP {
                range[0] = t;
            }
            if t > range[1] && t - range[1] < TIP {
                range[1] = t;
            }
        }
        let outside = match form {
            Form::Torus { line: own, major, .. } => {
                let far: f64 = self.points(face).map(|p| own.across(p).length() - major).sum();
                far > 0.0
            }
            _ => false,
        };
        Piece { range, form: Some(form), ring: [0.0; 2], outside, faces: vec![face] }
    }

    /// The flat steps of a wall, between a wider and a narrower one.
    fn rings(&self, wall: &Wall) -> Vec<Piece> {
        let line = wall.line;
        let member = |f: &u32| wall.faces.binary_search(f).is_ok();
        let mut near: Vec<u32> =
            wall.faces.iter().flat_map(|&f| self.faces[f as usize].next.iter().map(|n| n.0)).collect();
        near.sort_unstable();
        near.dedup();
        let mut rings = Vec::new();
        for face in near {
            let Form::Plane { point, normal } = self.faces[face as usize].form else { continue };
            if normal.cross(line.dir).length() >= PARALLEL {
                continue;
            }
            let [outer, inner] = self.rim(face);
            if outer.is_empty() || !outer.iter().all(member) || !inner.iter().any(member) {
                continue;
            }
            let at = line.along(point) + normal.dot(point - line.point(line.along(point))) / normal.dot(line.dir);
            let radius = |faces: &[u32]| {
                let edges = faces.iter().filter(|&f| member(f)).flat_map(|&f| self.between(face, f));
                let far = edges.flat_map(|e| self.edge_points(e, 8)).map(|p| line.across(p).length());
                far.fold(0.0f64, f64::max)
            };
            let ring = [radius(&outer), radius(&inner)];
            rings.push(Piece { range: [at, at], form: None, ring, outside: false, faces: vec![face] });
        }
        rings
    }

    /// The pieces from the mouth at `from` to the end at `to`, neighbours of one surface as one.
    fn profile(&self, line: &Line, mut pieces: Vec<Piece>, from: f64, to: f64) -> Vec<Step> {
        let sign = if to > from { 1.0 } else { -1.0 };
        let depth = (to - from).abs();
        for piece in &mut pieces {
            let [a, b] = piece.range.map(|t| ((t - from) * sign).clamp(0.0, depth));
            piece.range = [a.min(b), a.max(b)];
        }
        let middle = |p: &Piece| p.range[0] + p.range[1];
        pieces.sort_by(|a, b| middle(a).total_cmp(&middle(b)).then(a.range[0].total_cmp(&b.range[0])));
        let mut merged: Vec<Piece> = Vec::new();
        for piece in pieces {
            let joined = merged.iter_mut().rev().take(1).find(|m| match (m.form, piece.form) {
                (Some(a), Some(b)) => a.same(&b),
                _ => false,
            });
            match joined {
                Some(m) => m.range = [m.range[0].min(piece.range[0]), m.range[1].max(piece.range[1])],
                None => merged.push(piece),
            }
        }
        // Where a slanted face closes an end, the first and last pieces run on to it.
        if let Some(first) = merged.first_mut() {
            first.range[0] = 0.0;
        }
        if let Some(last) = merged.last_mut() {
            last.range[1] = depth;
        }
        merged.iter().map(|piece| step(line, piece, from, sign)).collect()
    }
}

/// The radius of the wall that reaches to `t`.
fn radius_near(pieces: &[Piece], line: &Line, t: f64) -> f64 {
    let reaching = pieces.iter().filter(|p| (p.range[0] - t).abs() < 0.01 || (p.range[1] - t).abs() < 0.01);
    reaching.filter_map(|p| p.form).map(|form| form.radius_at(line, t)).fold(0.0, f64::max)
}

/// The step that a piece is; `from` and `sign` turn the distances along the hole back into places along the line.
fn step(line: &Line, piece: &Piece, from: f64, sign: f64) -> Step {
    let [a, b] = piece.range;
    let depth = b - a;
    let [s, e] = [a, b].map(|x| from + sign * x);
    match piece.form {
        None => Step::Ring { outer: 2.0 * piece.ring[0], inner: 2.0 * piece.ring[1] },
        Some(Form::Cylinder { radius, .. }) => Step::Cylinder { diameter: 2.0 * radius, depth },
        Some(form @ Form::Cone { slope, .. }) => Step::Cone {
            from: 2.0 * form.radius_at(line, s),
            to: 2.0 * form.radius_at(line, e),
            angle: 2.0 * slope.abs().atan(),
            depth,
        },
        Some(Form::Sphere { radius, .. }) => Step::Ball { diameter: 2.0 * radius, depth },
        Some(Form::Torus { line: own, major, minor }) => {
            let centre = line.along(own.origin);
            // Of the two sides of the tube the one that lies where the face is: inside the ring for a rounded floor.
            let radius = |t: f64, side: f64| major + side * (minor * minor - (t - centre).powi(2)).max(0.0).sqrt();
            let side = if piece.outside { 1.0 } else { -1.0 };
            Step::Rounding { radius: minor, from: 2.0 * radius(s, side), to: 2.0 * radius(e, side), depth }
        }
        _ => Step::Cylinder { diameter: 0.0, depth },
    }
}

/// The hole with its names from its steps.
fn describe(axis: Axis, steps: Vec<Step>, bottom: Bottom, depth: f64, faces: Vec<u32>) -> Hole {
    let mut wall: Vec<Step> =
        steps.iter().copied().filter(|s| !matches!(s, Step::Rounding { .. } | Step::Ball { .. })).collect();
    if matches!(bottom, Bottom::Tip(_)) {
        wall.pop();
    }
    let kind = match wall[..] {
        [Step::Cylinder { .. }] => HoleKind::Simple,
        [Step::Cone { .. }] => HoleKind::Tapered,
        [Step::Cylinder { .. }, Step::Ring { .. }, Step::Cylinder { .. }] => HoleKind::Counterbore,
        [Step::Cone { from, to, .. }, Step::Cylinder { .. }] if from > to => HoleKind::Countersink,
        _ => HoleKind::Stepped,
    };
    let narrow = wall.iter().filter_map(|s| match *s {
        Step::Cylinder { diameter, .. } => Some(diameter),
        _ => None,
    });
    let cones = wall.iter().filter_map(|s| match *s {
        Step::Cone { from, to, .. } => Some(from.min(to)),
        _ => None,
    });
    let diameter = narrow.fold(f64::INFINITY, f64::min);
    let diameter = if diameter.is_finite() { diameter } else { cones.fold(f64::INFINITY, f64::min) };
    let (mouth_diameter, mouth_depth, mouth_angle) = match wall.first() {
        Some(&Step::Cylinder { diameter, depth }) => {
            (diameter, if kind == HoleKind::Counterbore { depth } else { 0.0 }, None)
        }
        Some(&Step::Cone { from, angle, depth, .. }) => {
            let sunk = kind == HoleKind::Countersink;
            (from, if sunk { depth } else { 0.0 }, sunk.then_some(angle))
        }
        _ => (diameter, 0.0, None),
    };
    let tip_angle = match bottom {
        Bottom::Tip(angle) => Some(angle),
        _ => None,
    };
    let through = false;
    Hole {
        axis,
        steps,
        bottom,
        through,
        depth,
        kind,
        diameter,
        mouth_diameter,
        mouth_depth,
        mouth_angle,
        tip_angle,
        faces,
    }
}
