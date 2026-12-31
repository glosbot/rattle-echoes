// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What every search for features needs: the surfaces of the faces, their neighbours and the folds between them.

use crate::Subject;
use geom::{Segment, Surface};
use num::{Result, Vec3};
use std::f64::consts::{PI, TAU};

/// Two points or radii this close are one, in millimetres: files round their numbers, a hole is never this small.
pub(crate) const SAME: f64 = 1e-4;
/// Two directions this close, as a sine, are one.
pub(crate) const PARALLEL: f64 = 1e-5;
/// Faces that meet with less than this kink, in radians, go on into each other: half a degree.
pub(crate) const SMOOTH: f64 = 0.0087;
/// So many places of an edge are looked at before the lowest and highest are made better.
const PLACES: usize = 24;
/// So many triangles of a face at most are asked for the direction of its normal.
const ASKED: usize = 48;

/// A straight line without ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    pub origin: Vec3,
    /// Length 1.
    pub dir: Vec3,
}

impl Line {
    /// The distance along the line of the foot of a point.
    pub fn along(&self, p: Vec3) -> f64 {
        (p - self.origin).dot(self.dir)
    }

    /// The part of a point that is square to the line.
    pub fn across(&self, p: Vec3) -> Vec3 {
        let off = p - self.origin;
        off - self.dir * off.dot(self.dir)
    }

    pub fn point(&self, t: f64) -> Vec3 {
        self.origin + self.dir * t
    }

    /// The same line, whichever way either runs and wherever either begins.
    pub fn same(&self, other: &Line) -> bool {
        self.dir.cross(other.dir).length() < PARALLEL && self.across(other.origin).length() < SAME
    }
}

/// The surface of a face, as far as features care.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Form {
    /// `normal` points out of the body.
    Plane {
        point: Vec3,
        normal: Vec3,
    },
    Cylinder {
        line: Line,
        radius: f64,
    },
    /// At the distance t along the line its radius is `radius + t * slope`.
    Cone {
        line: Line,
        radius: f64,
        slope: f64,
    },
    Sphere {
        centre: Vec3,
        radius: f64,
    },
    /// `line` goes through the centre of the ring along its axis.
    Torus {
        line: Line,
        major: f64,
        minor: f64,
    },
    Spline,
}

impl Form {
    /// The axis of a surface that has one of its own.
    pub fn line(&self) -> Option<Line> {
        match *self {
            Form::Cylinder { line, .. } | Form::Cone { line, .. } | Form::Torus { line, .. } => Some(line),
            _ => None,
        }
    }

    /// Whether two faces lie on one surface.
    pub fn same(&self, other: &Form) -> bool {
        match (*self, *other) {
            (Form::Plane { point, normal }, Form::Plane { point: p, normal: n }) => {
                normal.cross(n).length() < PARALLEL && normal.dot(n) > 0.0 && (p - point).dot(normal).abs() < SAME
            }
            (Form::Cylinder { line, radius }, Form::Cylinder { line: l, radius: r }) => {
                line.same(&l) && (radius - r).abs() < SAME
            }
            (Form::Cone { .. }, Form::Cone { line: l, .. }) => {
                let Some(line) = self.line() else { return false };
                let at = |t: f64| (self.radius_at(&line, t), other.radius_at(&line, t));
                line.same(&l) && [0.0, 1.0].iter().all(|&t| (at(t).0 - at(t).1).abs() < SAME)
            }
            (Form::Sphere { centre, radius }, Form::Sphere { centre: c, radius: r }) => {
                (centre - c).length() < SAME && (radius - r).abs() < SAME
            }
            (Form::Torus { line, major, minor }, Form::Torus { line: l, major: a, minor: i }) => {
                line.same(&l)
                    && (line.origin - l.origin).length() < SAME
                    && (major - a).abs() < SAME
                    && (minor - i).abs() < SAME
            }
            _ => false,
        }
    }

    /// The radius of a cylinder or cone at the distance t along a line that is its axis.
    pub fn radius_at(&self, on: &Line, t: f64) -> f64 {
        match *self {
            Form::Cylinder { radius, .. } => radius,
            Form::Cone { line, radius, slope } => (radius + line.along(on.point(t)) * slope).abs(),
            _ => 0.0,
        }
    }
}

/// How two faces meet along an edge.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Link {
    /// The angle between the normals, in radians.
    pub kink: f64,
    /// Above 0 the body is convex there, below 0 hollow; 0 where the faces go on smoothly.
    pub fold: f64,
}

/// One face as features see it.
pub(crate) struct Info {
    pub form: Form,
    /// The outside of the body lies against the normal of the surface.
    pub reversed: bool,
    /// The neighbouring faces, each with the edge between.
    pub next: Vec<(u32, u32)>,
}

/// The body, with what every search needs.
pub(crate) struct Look<'a, 's> {
    pub s: &'s Subject<'a>,
    pub faces: Vec<Info>,
    /// One for each edge; zero for a free border.
    pub links: Vec<Link>,
}

impl<'a, 's> Look<'a, 's> {
    pub fn new(s: &'s Subject<'a>) -> Result<Look<'a, 's>> {
        let topology = s.topology;
        let mut faces = Vec::with_capacity(topology.faces.len());
        for (number, face) in (0u32..).zip(&topology.faces) {
            let surface = &s.shapes.surfaces[face.surface as usize];
            let form = match surface {
                Surface::Plane { frame } => {
                    Form::Plane { point: frame.origin, normal: if face.reversed { -frame.z } else { frame.z } }
                }
                Surface::Cylinder { frame, radius } => {
                    Form::Cylinder { line: Line { origin: frame.origin, dir: frame.z }, radius: *radius }
                }
                Surface::Cone { frame, radius, half_angle } => Form::Cone {
                    line: Line { origin: frame.origin, dir: frame.z },
                    radius: *radius,
                    slope: half_angle.tan(),
                },
                Surface::Sphere { frame, radius } => Form::Sphere { centre: frame.origin, radius: *radius },
                Surface::Torus { frame, major, minor } => {
                    Form::Torus { line: Line { origin: frame.origin, dir: frame.z }, major: major.abs(), minor: *minor }
                }
                Surface::Spline(_) => Form::Spline,
            };
            let mut next = Vec::new();
            for &(edge, _) in face.loops.iter().flat_map(|own| &own.edges) {
                for &other in &topology.edges[edge as usize].faces {
                    if other != number {
                        next.push((other, edge));
                    }
                }
            }
            faces.push(Info { form, reversed: face.reversed, next });
        }
        let mut links = vec![Link::default(); topology.edges.len()];
        for (number, edge) in (0u32..).zip(&topology.edges) {
            if edge.faces.len() != 2 {
                continue;
            }
            let (start, end) = (edge.curve.start, edge.curve.end);
            let mut link = Link::default();
            // Two places: at one of them a face can be in its tip, where it has no direction.
            for part in [0.5, 0.29] {
                if let Ok(border) = s.border(number, start + (end - start) * part)
                    && border.kink >= link.kink
                {
                    link = Link { kink: border.kink, fold: border.fold };
                }
            }
            links[number as usize] = link;
        }
        Ok(Look { s, faces, links })
    }

    pub fn number_of_faces(&self) -> u32 {
        self.faces.len() as u32
    }

    /// The points of the facets of a face.
    pub fn points(&self, face: u32) -> impl Iterator<Item = Vec3> + '_ {
        let mesh = &self.s.body.mesh;
        let triangles = &self.s.topology.faces[face as usize].triangles;
        triangles.iter().flat_map(move |&t| mesh.triangles[t as usize].map(|i| mesh.points[i as usize]))
    }

    /// The smallest and largest value of a linear measure over a face: over its facets, and over its edges made better.
    pub fn range(&self, face: u32, way: Vec3, origin: Vec3) -> [f64; 2] {
        let value = |p: Vec3| (p - origin).dot(way);
        let mut range = [f64::INFINITY, f64::NEG_INFINITY];
        for p in self.points(face) {
            range = [range[0].min(value(p)), range[1].max(value(p))];
        }
        for &(edge, _) in self.s.topology.faces[face as usize].loops.iter().flat_map(|own| &own.edges) {
            let part = self.range_of_edge(edge, way, origin);
            range = [range[0].min(part[0]), range[1].max(part[1])];
        }
        range
    }

    /// The same over one edge.
    pub fn range_of_edge(&self, edge: u32, way: Vec3, origin: Vec3) -> [f64; 2] {
        let curve = &self.s.topology.edges[edge as usize].curve;
        let value = |t: f64| (curve.curve.point(t) - origin).dot(way);
        let at = |i: usize| curve.start + (curve.end - curve.start) * i as f64 / PLACES as f64;
        let found: Vec<f64> = (0..=PLACES).map(|i| value(at(i))).collect();
        let mut range = [f64::INFINITY, f64::NEG_INFINITY];
        for (side, sign) in [(0, -1.0), (1, 1.0)] {
            let best = (0..=PLACES).max_by(|&a, &b| (sign * found[a]).total_cmp(&(sign * found[b])));
            let Some(best) = best else { continue };
            let (mut low, mut high) = (at(best.saturating_sub(1)), at((best + 1).min(PLACES)));
            for _ in 0..50 {
                let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
                if sign * value(a) > sign * value(b) { high = b } else { low = a }
            }
            let better = value((low + high) / 2.0);
            range[side] = if sign * better > sign * found[best] { better } else { found[best] };
        }
        range
    }

    /// Places along an edge, ends included.
    pub fn edge_points(&self, edge: u32, count: usize) -> Vec<Vec3> {
        let curve: &Segment = &self.s.topology.edges[edge as usize].curve;
        let at = |i: usize| curve.start + (curve.end - curve.start) * i as f64 / count as f64;
        (0..=count).map(|i| curve.curve.point(at(i))).collect()
    }

    /// The mean of the direction out of the body, asked at the middle of some triangles, each with its place.
    pub fn normals(&self, face: u32) -> Vec<(Vec3, Vec3)> {
        let mesh = &self.s.body.mesh;
        let triangles = &self.s.topology.faces[face as usize].triangles;
        let ground = &self.s.grounds[face as usize];
        let every = triangles.len().div_ceil(ASKED).max(1);
        let mut found = Vec::new();
        for &t in triangles.iter().step_by(every) {
            let [a, b, c] = mesh.triangles[t as usize].map(|i| mesh.points[i as usize]);
            let foot = ground.place((a + b + c) / 3.0);
            if let Some(normal) = ground.out(foot.u, foot.v) {
                found.push((ground.surface.point(foot.u, foot.v), normal));
            }
        }
        found
    }

    /// Whether the outside of the body looks towards an axis on this face, as in a hole.
    pub fn hollow(&self, face: u32, line: &Line) -> bool {
        let sum: f64 = self.normals(face).iter().filter_map(|(p, n)| Some(line.across(*p).unit()?.dot(*n))).sum();
        sum < 0.0
    }

    /// The angle around a line that the faces together cover, in radians.
    pub fn turn(&self, faces: &[u32], line: &Line) -> f64 {
        let Some(frame) = geom::Frame::around(line.origin, line.dir) else { return 0.0 };
        let mesh = &self.s.body.mesh;
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for &face in faces {
            for &t in &self.s.topology.faces[face as usize].triangles {
                let mut angles = Vec::with_capacity(3);
                for i in mesh.triangles[t as usize] {
                    let off = line.across(mesh.points[i as usize]);
                    // A point on the axis has no angle.
                    if off.length() > SAME {
                        angles.push(off.dot(frame.y).atan2(off.dot(frame.x)));
                    }
                }
                let Some(&first) = angles.first() else { continue };
                let near = |a: f64| (a - first + PI).rem_euclid(TAU) - PI;
                let low = angles.iter().map(|&a| near(a)).fold(0.0, f64::min);
                let high = angles.iter().map(|&a| near(a)).fold(0.0, f64::max);
                let start = (first + low).rem_euclid(TAU);
                spans.push((start, start + high - low));
                if start + high - low > TAU {
                    spans.push((start - TAU, start + high - low - TAU));
                }
            }
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut total, mut reached) = (0.0, 0.0);
        for (from, to) in spans {
            let (from, to) = (from.max(reached), to.min(TAU));
            if to > from {
                total += to - from;
                reached = to;
            }
        }
        total
    }

    /// Groups of the faces for which `joins` holds between some of them, each sorted, in the order of their first faces.
    pub fn groups(&self, members: &[u32], joins: impl Fn(u32, u32) -> bool) -> Vec<Vec<u32>> {
        let mut root: Vec<usize> = (0..members.len()).collect();
        fn find(root: &mut [usize], mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        for i in 0..members.len() {
            for j in i + 1..members.len() {
                let (a, b) = (find(&mut root, i), find(&mut root, j));
                if a != b && joins(members[i], members[j]) {
                    root[a.max(b)] = a.min(b);
                }
            }
        }
        let mut groups: Vec<(usize, Vec<u32>)> = Vec::new();
        for (i, &face) in members.iter().enumerate() {
            let top = find(&mut root, i);
            match groups.iter_mut().find(|g| g.0 == top) {
                Some(group) => group.1.push(face),
                None => groups.push((top, vec![face])),
            }
        }
        let mut groups: Vec<Vec<u32>> = groups.into_iter().map(|g| g.1).collect();
        groups.iter_mut().for_each(|g| g.sort_unstable());
        groups.sort();
        groups
    }

    pub fn adjacent(&self, a: u32, b: u32) -> bool {
        self.faces[a as usize].next.iter().any(|&(other, _)| other == b)
    }

    /// The edges between two faces.
    pub fn between(&self, a: u32, b: u32) -> impl Iterator<Item = u32> + '_ {
        self.faces[a as usize].next.iter().filter(move |&&(other, _)| other == b).map(|&(_, edge)| edge)
    }

    /// Whether a face bends towards its outside across: a fillet in an inner corner does.
    pub fn concave(&self, face: u32) -> Result<bool> {
        let info = &self.faces[face as usize];
        Ok(match info.form {
            Form::Torus { .. } => info.reversed,
            Form::Cylinder { .. } | Form::Sphere { .. } => info.reversed,
            Form::Plane { .. } => false,
            Form::Cone { .. } | Form::Spline => {
                let Some(&(point, _)) = self.normals(face).first() else { return Ok(false) };
                let spot = self.s.spot(face, point)?;
                self.s.bend(&spot)?.is_some_and(|bend| bend.least + bend.most < 0.0)
            }
        })
    }
}
