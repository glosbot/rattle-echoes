// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A face, looked at through the parameters u and v of its surface.

use super::SAME;
use super::check::has_triangles;
use super::facet::FAR;
use super::ground::Ground;
use super::nearest::{nearest_on_triangle, square};
use crate::{Face, Mesh, Shapes, Topology};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};
use std::cell::OnceCell;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// By this part of its width a parameter may lie beyond the end of a surface: a mean of the two ends often does.
const BEYOND: f64 = 1e-9;
/// Places of two faces that are this close, in mm, are the same place of the edge or corner in which they meet. An edge
/// that is a spline is less exact than `SAME`.
pub(super) const MEET: f64 = 1e-5;

/// A face of a body and its places by u and v, the parameters of its surface as [`Surface`] describes them: lengths in
/// millimetres, angles in radians, those of a spline as its knots count them.
///
/// The same place has many parameters where a surface goes around: a whole turn more or less makes no difference, and
/// on a closed spline no period of its knots.
pub struct Patch<'a> {
    pub(super) surface: &'a Surface,
    pub(super) face: &'a Face,
    mesh: &'a Mesh,
    /// Every loop of the face in the direction in which it is walked: seen from outside the body, the face lies on the
    /// left.
    pub(super) loops: Vec<Vec<Step<'a>>>,
    ground: OnceCell<Ground<'a>>,
}

/// An edge as a part of a loop.
#[derive(Clone, Copy)]
pub(super) struct Step<'a> {
    pub segment: &'a Segment,
    /// Walked from its end to its start.
    pub against: bool,
}

/// Where a place of the surface lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Side {
    Inside,
    /// On an edge, up to 1e-6 mm.
    Border,
    Outside,
}

impl Step<'_> {
    /// The parameters of the curve where the step begins and ends.
    pub fn ends(&self) -> [f64; 2] {
        let Segment { start, end, .. } = *self.segment;
        if self.against { [end, start] } else { [start, end] }
    }

    /// The direction in which one walks at a parameter.
    fn heads(&self, t: f64) -> Option<Vec3> {
        let along = self.segment.curve.tangent(t)?;
        let [from, to] = self.ends();
        Some(if to < from { -along } else { along })
    }
}

impl<'a> Patch<'a> {
    /// `mesh` is that of the body whose `topology` is given, and `face` is a number in `Topology::faces`.
    pub fn new(shapes: &'a Shapes, mesh: &'a Mesh, topology: &'a Topology, face: usize) -> Result<Patch<'a>> {
        let foreign = || Error::broken("the face does not belong to this body");
        let face = topology.faces.get(face).ok_or_else(foreign)?;
        let surface = shapes.surfaces.get(face.surface as usize).ok_or_else(foreign)?;
        if face.triangles.is_empty() || !has_triangles(mesh, &face.triangles) {
            return Err(foreign());
        }
        let step =
            |&(edge, against): &(u32, bool)| Some(Step { segment: &topology.edges.get(edge as usize)?.curve, against });
        let loops = face.loops.iter().map(|own| own.edges.iter().map(step).collect::<Option<Vec<_>>>());
        let loops = loops.collect::<Option<Vec<_>>>().ok_or_else(foreign)?;
        Ok(Patch { surface, face, mesh, loops, ground: OnceCell::new() })
    }

    /// The surface under the face, which says what the parameters mean.
    pub fn surface(&self) -> &'a Surface {
        self.surface
    }

    /// The place at these parameters, on the face or beside it. `None` where the surface has ended: beyond the poles of
    /// a sphere and the borders of a spline.
    pub fn point(&self, u: f64, v: f64) -> Option<Vec3> {
        let (u, v) = self.on_surface(u, v)?;
        Some(self.surface.point(u, v))
    }

    /// The direction out of the body at these parameters, with length 1; for a surface body the side from which its
    /// triangles stand counter-clockwise. `None` where the surface has ended or has no normal, as in the tip of a cone.
    pub fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let (u, v) = self.on_surface(u, v)?;
        // Where these two reach their axis, normals of all directions meet.
        if self.out(v).is_some_and(|out| out.abs() <= SAME) {
            return None;
        }
        let normal = self.surface.normal(u, v)?;
        Some(if self.face.reversed { -normal } else { normal })
    }

    /// The same at the place of the surface that is nearest to a point, which may lie beside the face.
    pub fn normal_at(&self, p: Vec3) -> Option<Vec3> {
        let foot = self.ground().nearest(p);
        self.normal(foot.u, foot.v)
    }

    /// Do these parameters belong to a place on the face? Its border counts, up to 1e-6 mm.
    pub fn has(&self, u: f64, v: f64) -> bool {
        self.side(u, v) != Side::Outside
    }

    /// How far a cone or a tube is from its axis at v, negative where it has crossed it. `None` for all others.
    fn out(&self, v: f64) -> Option<f64> {
        match self.surface {
            Surface::Cone { radius, half_angle, .. } => Some(radius + v * half_angle.tan()),
            Surface::Torus { major, minor, .. } => Some(major + minor * v.cos()),
            _ => None,
        }
    }

    /// The values of v at which a cone or a tube reaches its axis. The surface has a tip there, whether the face goes
    /// that far or not.
    pub(super) fn tips(&self) -> Vec<f64> {
        match self.surface {
            Surface::Cone { radius, half_angle, .. } if *half_angle != 0.0 => vec![-radius / half_angle.tan()],
            Surface::Torus { major, minor, .. } if major <= minor => {
                let v = (-major / minor).acos();
                vec![v, -v]
            }
            _ => Vec::new(),
        }
    }

    /// Whether the surface has crossed its axis between the face and v. A face ends there.
    fn is_across(&self, v: f64) -> bool {
        let Some(out) = self.out(v).filter(|out| out.abs() > SAME) else { return false };
        let middle = |[a, b, c]: [u32; 3]| (self.corner(a) + self.corner(b) + self.corner(c)) / 3.0;
        let own = self.triangles().next().and_then(|t| self.out(self.ground().nearest(middle(t)).v));
        own.is_some_and(|own| own * out < 0.0)
    }

    pub(super) fn ground(&self) -> &Ground<'a> {
        self.ground.get_or_init(|| Ground::new(self.surface))
    }

    pub(super) fn triangles(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        self.face.triangles.iter().map(|&t| self.mesh.triangles[t as usize])
    }

    pub(super) fn corner(&self, number: u32) -> Vec3 {
        self.mesh.points[number as usize]
    }

    /// The first and the last value of u and of v, for those that have them; an angle begins at 0.
    pub(super) fn whole(&self) -> [Option<(f64, f64)>; 2] {
        let turn = Some((0.0, TAU));
        match self.surface {
            Surface::Plane { .. } => [None, None],
            Surface::Cylinder { .. } | Surface::Cone { .. } => [turn, None],
            Surface::Sphere { .. } => [turn, Some((-FRAC_PI_2, FRAC_PI_2))],
            Surface::Torus { .. } => [turn, turn],
            Surface::Spline(spline) => [Some(spline.domain_u()), Some(spline.domain_v())],
        }
    }

    /// Whether u and v start over at the end of the surface.
    pub(super) fn is_closed(&self) -> [bool; 2] {
        match self.surface {
            Surface::Plane { .. } => [false, false],
            Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } => [true, false],
            Surface::Torus { .. } => [true, true],
            Surface::Spline(spline) => [spline.is_closed_u(), spline.is_closed_v()],
        }
    }

    /// The same parameters between the ends of the surface.
    fn on_surface(&self, u: f64, v: f64) -> Option<(f64, f64)> {
        if !(u.is_finite() && v.is_finite()) {
            return None;
        }
        let (whole, closed) = (self.whole(), self.is_closed());
        let within = |value: f64, way: usize| {
            let Some((first, last)) = whole[way] else { return Some(value) };
            if (first..=last).contains(&value) {
                Some(value)
            } else if closed[way] {
                Some(first + (value - first).rem_euclid(last - first))
            } else {
                let end = value.clamp(first, last);
                ((value - end).abs() <= BEYOND * (last - first)).then_some(end)
            }
        };
        Some((within(u, 0)?, within(v, 1)?))
    }

    /// The angle that the face fills around a place on it: a whole turn in its middle, half a turn on an edge. `None`
    /// where it ends in a point without an angle of its own.
    pub(super) fn angle_at(&self, p: Vec3) -> Option<f64> {
        let (mut corners, mut is_on_edge) = (0.0, false);
        for steps in &self.loops {
            for (at, step) in steps.iter().enumerate() {
                let end = step.ends()[1];
                if (step.segment.curve.point(end) - p).length() <= MEET {
                    let next = &steps[(at + 1) % steps.len()];
                    let (back, on) = (-step.heads(end)?, next.heads(next.ends()[0])?);
                    let angle = self.normal_at(p)?.dot(on.cross(back)).atan2(on.dot(back)).rem_euclid(TAU);
                    if angle.min(TAU - angle) < SAME {
                        return None;
                    }
                    corners += angle;
                } else if (step.segment.curve.point(step.ends()[0]) - p).length() > MEET {
                    is_on_edge |= (step.segment.curve.point(step.segment.nearest(p)) - p).length() <= MEET;
                }
            }
        }
        Some(if corners > 0.0 {
            corners
        } else if is_on_edge {
            PI
        } else {
            TAU
        })
    }

    pub(super) fn side(&self, u: f64, v: f64) -> Side {
        let Some((u, v)) = self.on_surface(u, v) else { return Side::Outside };
        let p = self.surface.point(u, v);
        // The facets lie at most `FAR` beside the exact face, and their sides at most as far beside the exact edges.
        let is_near = |corners: [u32; 3]| {
            let corners = corners.map(|corner| self.corner(corner));
            square(p - nearest_on_triangle(p, &corners)) <= FAR * FAR
        };
        if self.is_across(v) || !self.triangles().any(is_near) {
            return Side::Outside;
        }
        let mut nearest = None;
        let mut least = f64::INFINITY;
        for steps in &self.loops {
            for (at, step) in steps.iter().enumerate() {
                let t = step.segment.nearest(p);
                let distance = (step.segment.curve.point(t) - p).length();
                if distance < least {
                    (least, nearest) = (distance, Some((steps, at, t)));
                }
            }
        }
        let Some((steps, at, t)) = nearest else { return Side::Inside };
        if least > 2.0 * FAR {
            return Side::Inside;
        }
        let normal = self.normal(u, v);
        // An edge that a file holds may lie a little above or below the surface. Only how far it is beside p counts.
        let off = steps[at].segment.curve.point(t) - p;
        let beside = normal.map_or(off, |normal| off - normal * off.dot(normal));
        if beside.length() <= SAME {
            Side::Border
        } else if normal.is_some_and(|up| is_left(p, up, steps, at, t)) {
            Side::Inside
        } else {
            Side::Outside
        }
    }
}

/// Does a point close to the border lie on the side of the face? `up` leads out of the body there, and `t` is the
/// nearest place, on the step `at` of a loop. False where that cannot be told, because the border turns back on itself.
fn is_left(p: Vec3, up: Vec3, steps: &[Step], at: usize, t: f64) -> bool {
    let step = &steps[at];
    let place = step.segment.curve.point(t);
    let [start, end] = step.ends().map(|end| step.segment.curve.point(end));
    let (mut before, mut after) = (step.heads(t), step.heads(t));
    if (place - start).length() <= SAME {
        let last = &steps[(at + steps.len() - 1) % steps.len()];
        before = last.heads(last.ends()[1]);
    } else if (place - end).length() <= SAME {
        let next = &steps[(at + 1) % steps.len()];
        after = next.heads(next.ends()[0]);
    }
    let (Some(before), Some(after)) = (before, after) else { return false };
    let turn = up.dot(before.cross(after));
    if turn.abs() > SAME {
        // For points of the face, a corner is the nearest place only if it points into the face.
        return turn < 0.0;
    }
    before.dot(after) > 0.0 && up.dot(before.cross(p - place)) > 0.0
}
