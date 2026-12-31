// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A surface as the integrals over a face see it: by two parameters, with bounds beside the real line.
//!
//! The first parameter runs along the borders, the second from a fixed start to them: u and v, or v and u.

use super::bezier::{Part, Shares, breaks};
use super::normal::{Near, Normal};
use crate::measure::ground::Ground;
use geom::{Frame, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::cell::OnceCell;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// Complex places around a real one: up to `far` from it, and up to `side` beside the real line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Around {
    pub middle: f64,
    pub far: f64,
    pub side: f64,
}

/// Bounds of a surface on such places.
#[derive(Clone, Copy, Debug)]
pub(super) struct Size {
    /// How far the places are from the point from which they are counted.
    pub place: f64,
    /// Of the derivatives along the first and the second parameter.
    pub ways: [f64; 2],
}

/// The knots of a spline surface in one direction, and whether it goes around there.
struct Knots {
    breaks: Vec<f64>,
    closed: bool,
}

struct Net {
    spline: Arc<SplineSurface>,
    knots: [Knots; 2],
    shares: [Shares; 2],
    parts: Vec<OnceCell<Part>>,
    normals: Vec<OnceCell<Normal>>,
}

/// The step between two knots in which a place lies. It counts on beyond the seam of a closed surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cell(pub [i64; 2]);

pub(super) struct Chart {
    /// The surface of the face. A sphere can have other poles than in `Shapes`, a spline u and v exchanged.
    surface: Surface,
    /// Places are counted from here.
    base: Vec3,
    /// The first parameter is v, the angle around the tube of a torus.
    turned: bool,
    net: Option<Net>,
}

impl Chart {
    /// `turned` makes v the first parameter; only a torus and a spline can go around in v. `poles` is the axis of a
    /// sphere.
    pub fn new(surface: &Surface, base: Vec3, turned: bool, poles: Option<Vec3>) -> Result<Chart> {
        let surface = match (surface, poles) {
            (Surface::Sphere { frame, radius }, Some(axis)) => {
                let frame = Frame::around(frame.origin, axis).ok_or_else(|| Error::broken("a sphere has no poles"))?;
                Surface::Sphere { frame, radius: *radius }
            }
            (Surface::Spline(spline), _) if turned => Surface::Spline(Arc::new(spline.swapped())),
            _ => surface.clone(),
        };
        let net = if let Surface::Spline(spline) = &surface {
            let u = Knots { breaks: breaks(&spline.knots_u, spline.degree_u), closed: spline.is_closed_u() };
            let v = Knots { breaks: breaks(&spline.knots_v, spline.degree_v), closed: spline.is_closed_v() };
            let shares = [
                Shares::new(&spline.knots_u, spline.degree_u, &u.breaks),
                Shares::new(&spline.knots_v, spline.degree_v, &v.breaks),
            ];
            let count = (u.breaks.len() - 1) * (v.breaks.len() - 1);
            let parts = (0..count).map(|_| OnceCell::new()).collect();
            let normals = (0..count).map(|_| OnceCell::new()).collect();
            Some(Net { spline: Arc::clone(spline), knots: [u, v], shares, parts, normals })
        } else {
            None
        };
        Ok(Chart { surface, base, turned, net })
    }

    /// Whether v had better be the first parameter of a spline surface: when only v goes around, or when the borders would
    /// have to be followed from the start through more steps along v than along u.
    pub fn across(surface: &Surface) -> bool {
        let Surface::Spline(spline) = surface else { return false };
        match (spline.is_closed_u(), spline.is_closed_v()) {
            (true, false) => false,
            (false, true) => true,
            _ => breaks(&spline.knots_v, spline.degree_v).len() > breaks(&spline.knots_u, spline.degree_u).len(),
        }
    }

    pub fn ground(&self) -> Ground<'_> {
        Ground::new(&self.surface)
    }

    pub fn is_spline(&self) -> bool {
        self.net.is_some()
    }

    /// Whether the two parameters are exchanged here, not in the surface.
    fn is_exchanged(&self) -> bool {
        self.turned && self.net.is_none()
    }

    /// 1 when the normal from the first parameter towards the second is that of the face's surface, otherwise -1.
    pub fn hand(&self) -> f64 {
        if self.turned { -1.0 } else { 1.0 }
    }

    /// The parameters of the place nearest to a point that lies on the surface or close to it.
    pub fn foot(&self, ground: &Ground, p: Vec3) -> [f64; 2] {
        let foot = ground.place(p);
        if self.is_exchanged() { [foot.v, foot.u] } else { [foot.u, foot.v] }
    }

    /// The step after which each parameter starts over.
    pub fn periods(&self) -> [Option<f64>; 2] {
        match &self.net {
            Some(net) => [0, 1].map(|way| {
                let Knots { breaks, closed } = &net.knots[way];
                closed.then(|| breaks[breaks.len() - 1] - breaks[0])
            }),
            None => match self.surface {
                Surface::Torus { .. } => [Some(TAU); 2],
                Surface::Plane { .. } | Surface::Spline(_) => [None; 2],
                _ => [Some(TAU), None],
            },
        }
    }

    /// The first and the last value of the second parameter where the whole surface is bounded, for a surface that goes
    /// around in the first one: then a face can cover all of it, without a border at its ends. `None` for all others.
    pub fn whole(&self) -> Option<[f64; 2]> {
        match (&self.surface, &self.net) {
            (Surface::Sphere { .. }, _) => Some([-FRAC_PI_2, FRAC_PI_2]),
            (Surface::Torus { .. }, _) => Some([0.0, TAU]),
            (Surface::Spline(_), Some(net)) if net.knots[0].closed => {
                let breaks = &net.knots[1].breaks;
                Some([breaks[0], breaks[breaks.len() - 1]])
            }
            _ => None,
        }
    }

    /// Where the second parameter begins, when the surface says it: at a pole, a tip or its first knot.
    pub fn start(&self) -> Option<f64> {
        match (&self.surface, &self.net) {
            (_, Some(net)) => Some(net.knots[1].breaks[0]),
            (Surface::Sphere { .. }, _) => Some(-FRAC_PI_2),
            (Surface::Torus { .. }, _) => Some(0.0),
            _ => None,
        }
    }

    /// The height of the tip of a cone.
    pub fn tip(&self) -> Option<f64> {
        let Surface::Cone { radius, half_angle, .. } = self.surface else { return None };
        (half_angle != 0.0).then(|| -radius / half_angle.tan())
    }

    /// Whether the second parameter counts angles: over a long way the integral has to be divided.
    pub fn bends(&self) -> bool {
        matches!(self.surface, Surface::Sphere { .. } | Surface::Torus { .. })
    }

    /// The knots of a spline along one parameter that lie between two values, beyond a seam as well.
    pub fn breaks_between(&self, way: usize, low: f64, high: f64) -> Vec<f64> {
        let Some(net) = &self.net else { return Vec::new() };
        let (mut found, first) = (Vec::new(), self.step(way, low));
        for step in first..=self.step(way, high) {
            let at = net.knots[way].edges(step)[0];
            if low < at && at < high {
                found.push(at);
            }
        }
        found
    }

    /// The number of the step between two knots that holds a value.
    pub fn step(&self, way: usize, value: f64) -> i64 {
        self.net.as_ref().map_or(0, |net| net.knots[way].step(value))
    }

    /// The first and the last value of a step.
    pub fn edges(&self, way: usize, step: i64) -> [f64; 2] {
        self.net.as_ref().map_or([f64::NEG_INFINITY, f64::INFINITY], |net| net.knots[way].edges(step))
    }

    /// The part of a spline in a cell, and by how much the parameters there are larger than its own.
    fn part(&self, net: &Net, cell: Cell) -> (usize, [f64; 2]) {
        let mut at = [0usize; 2];
        let mut shift = [0.0; 2];
        for way in 0..2 {
            let Knots { breaks, .. } = &net.knots[way];
            let count = breaks.len() as i64 - 1;
            at[way] = cell.0[way].rem_euclid(count) as usize;
            shift[way] = cell.0[way].div_euclid(count) as f64 * (breaks[count as usize] - breaks[0]);
        }
        let number = at[0] * (net.knots[1].breaks.len() - 1) + at[1];
        net.parts[number].get_or_init(|| {
            let breaks = [&net.knots[0].breaks[..], &net.knots[1].breaks[..]];
            Part::of_surface(&net.spline, self.base, [&net.shares[0], &net.shares[1]], breaks, at)
        });
        (number, shift)
    }

    /// The place, seen from `base`, and the derivatives along the first and the second parameter.
    pub fn at(&self, cell: Cell, a: f64, b: f64) -> (Vec3, Vec3, Vec3) {
        if let Some(net) = &self.net {
            let (number, shift) = self.part(net, cell);
            if let Some(part) = net.parts[number].get() {
                return part.at(a - shift[0], b - shift[1]);
            }
        }
        let (u, v) = if self.turned { (b, a) } else { (a, b) };
        let (origin, p, by_u, by_v) = self.local(u, v);
        let p = origin + p;
        if self.turned { (p, by_v, by_u) } else { (p, by_u, by_v) }
    }

    /// The same for a surface that is no spline: its origin seen from `base`, and the place seen from that origin. So
    /// no digits are lost far away.
    fn local(&self, u: f64, v: f64) -> (Vec3, Vec3, Vec3, Vec3) {
        let still = |frame: &Frame| Frame { origin: Vec3::ZERO, ..*frame };
        let surface = match &self.surface {
            Surface::Plane { frame } => Surface::Plane { frame: still(frame) },
            Surface::Cylinder { frame, radius } => Surface::Cylinder { frame: still(frame), radius: *radius },
            Surface::Cone { frame, radius, half_angle } => {
                Surface::Cone { frame: still(frame), radius: *radius, half_angle: *half_angle }
            }
            Surface::Sphere { frame, radius } => Surface::Sphere { frame: still(frame), radius: *radius },
            Surface::Torus { frame, major, minor } => {
                Surface::Torus { frame: still(frame), major: *major, minor: *minor }
            }
            // Never asked for: a spline has a net.
            Surface::Spline(spline) => Surface::Spline(Arc::clone(spline)),
        };
        let d = surface.derivatives(u, v);
        (self.origin(), d.point, d.u, d.v)
    }

    /// The origin of the surface, seen from `base`.
    fn origin(&self) -> Vec3 {
        match &self.surface {
            Surface::Plane { frame }
            | Surface::Cylinder { frame, .. }
            | Surface::Cone { frame, .. }
            | Surface::Sphere { frame, .. }
            | Surface::Torus { frame, .. } => frame.origin - self.base,
            Surface::Spline(_) => Vec3::ZERO,
        }
    }

    /// The normal of a spline around a box, with half widths; `None` for all other surfaces, whose two derivatives stand
    /// at a right angle and have the bounds of `size`.
    pub fn near(&self, cell: Cell, a: [f64; 2], b: [f64; 2]) -> Option<Near> {
        let net = self.net.as_ref()?;
        let (number, shift) = self.part(net, cell);
        let part = net.parts[number].get()?;
        let normal = net.normals[number].get_or_init(|| Normal::new(part));
        Some(normal.near([a[0] - shift[0], a[1]], [b[0] - shift[1], b[1]], shift))
    }

    /// Bounds for all complex places around `a` and `b`, the first and the second parameter. Infinite where there are none.
    pub fn size(&self, cell: Cell, a: Around, b: Around) -> Size {
        let size = if let Some(net) = &self.net { self.spline_size(net, cell, a, b) } else { self.plain_size(a, b) };
        // Not a number where nothing is multiplied by infinity.
        let sound = |x: f64| if x.is_nan() { f64::INFINITY } else { x };
        Size { place: sound(size.place), ways: size.ways.map(sound) }
    }

    fn plain_size(&self, a: Around, b: Around) -> Size {
        let (u, v) = if self.turned { (b, a) } else { (a, b) };
        // For a complex angle x + i y the vector (cos, sin) has the length √cosh 2y, and each of them is at most cosh y.
        let round = |angle: Around| (2.0 * angle.side).cosh().sqrt();
        let axis = |frame: &Frame| (self.origin() + frame.z * v.middle).length() + v.far;
        let (place, ways) = match &self.surface {
            Surface::Plane { frame } => {
                ((self.origin() + frame.x * u.middle + frame.y * v.middle).length() + u.far + v.far, [1.0, 1.0])
            }
            Surface::Cylinder { frame, radius } => (axis(frame) + radius * round(u), [radius * round(u), 1.0]),
            Surface::Cone { frame, radius, half_angle } => {
                let slope = half_angle.tan().abs();
                let out = ((radius + v.middle * half_angle.tan()).abs() + v.far * slope) * round(u);
                (axis(frame) + out, [out, (slope * round(u)).hypot(1.0)])
            }
            Surface::Sphere { radius, .. } => {
                let (out, high) = (radius * v.side.cosh() * round(u), radius * round(v));
                (self.origin().length() + out + radius * v.side.cosh(), [out, high * round(u)])
            }
            Surface::Torus { major, minor, .. } => {
                let out = (major + minor * v.side.cosh()) * round(u);
                (self.origin().length() + out + minor * v.side.cosh(), [out, minor * round(v) * round(u)])
            }
            Surface::Spline(_) => (f64::INFINITY, [f64::INFINITY; 2]),
        };
        Size { place, ways: if self.turned { [ways[1], ways[0]] } else { ways } }
    }

    fn spline_size(&self, net: &Net, cell: Cell, a: Around, b: Around) -> Size {
        let (number, shift) = self.part(net, cell);
        let none = Size { place: f64::INFINITY, ways: [f64::INFINITY; 2] };
        let Some(part) = net.parts[number].get() else { return none };
        let moved = |around: Around, shift: f64| [around.middle - shift, around.far, around.side];
        let extent = part.extent(moved(a, shift[0]), moved(b, shift[1]));
        if !extent.from_centre.is_finite() {
            return none;
        }
        // Around the middle: how far the place and the derivatives can move from there.
        let (p, by_a, by_b) = part.at(a.middle - shift[0], b.middle - shift[1]);
        let place = (part.centre().length() + extent.from_centre).min(p.length() + extent.u * a.far + extent.v * b.far);
        let (near_a, near_b) = (extent.uu * a.far + extent.uv * b.far, extent.uv * a.far + extent.vv * b.far);
        let ways = [extent.u.min(by_a.length() + near_a), extent.v.min(by_b.length() + near_b)];
        Size { place, ways }
    }
}

impl Knots {
    fn step(&self, value: f64) -> i64 {
        let count = self.breaks.len() - 1;
        let (first, last) = (self.breaks[0], self.breaks[count]);
        let turns = if self.closed { ((value - first) / (last - first)).floor() } else { 0.0 };
        let own = value - turns * (last - first);
        let step = self.breaks[1..count].partition_point(|&at| at <= own);
        turns as i64 * count as i64 + step as i64
    }

    fn edges(&self, step: i64) -> [f64; 2] {
        let count = self.breaks.len() as i64 - 1;
        let (turn, own) = (step.div_euclid(count) as f64, step.rem_euclid(count) as usize);
        let shift = turn * (self.breaks[count as usize] - self.breaks[0]);
        [self.breaks[own] + shift, self.breaks[own + 1] + shift]
    }
}
