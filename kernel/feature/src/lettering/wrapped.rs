// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Letters bent around a cylinder or a cone without stretching.
//!
//! The wall of a cylinder or a cone can be unrolled into a plane without changing a length. The letters are laid on that
//! plane and rolled up again: on a cylinder x of the flat letters becomes the way around, on a cone the flat letters
//! lie on the tangent plane, which unrolls into a sector. A letter is the solid between the face and the surface at the
//! height beside it (and a little through the face, see `SUNK`), its walls stand on the face at a right angle. Both of its round faces are exact, walls along
//! straight lines of the surface and across a cylinder are planes, all others are ruled spline surfaces whose two edges
//! are fitted with common knots to `FIT`.

use super::{Relief, asked};
use crate::checks::{finite, known, missing};
use body::faces::{Piece, sew};
use body::{Body, Shapes, Topology, cut, join, topology};
use geom::{Curve, DISTANCE, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use sketch::Area;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// Where on a face a wrapped text stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// The point of the face where the origin of the flat letters lands, in millimetres.
    pub point: Vec3,
    /// Where x of the flat letters leads from there, the direction in which they read. Its part along the face counts.
    /// Seen from outside the body, y of the letters is to the left of it.
    pub direction: Vec3,
}

/// How exactly the edges of bent letters follow the true curves, in millimetres.
const FIT: f64 = 5e-7;

/// How far the two borders of neighbouring walls of one letter may lie apart, in millimetres.
const SEWN: f64 = 1e-5;

/// How far a point given on the face may lie beside it, in millimetres.
const BESIDE: f64 = 1e-3;

/// So often a step of a fitted curve can be halved.
const HALVINGS: u32 = 30;

/// How far the letter solids reach through the face, in millimetres: into the body under raised letters, out of it over
/// cut ones. Faces of a body and of a tool that lie on one curved surface are not joined cleanly, and the facets, up to
/// 0.002 mm off, need some room. A wall thinner than this cannot take raised letters.
const SUNK: f64 = 0.02;

/// How much further than the wall its spline surface reaches on both sides, as a part of its width.
const MORE: f64 = 0.25;

/// So many points of every border piece are looked at to see whether it lies on the face.
const LOOKS: usize = 24;

/// The body with letters bent around one of its faces, which has to be a cylinder or a cone, on its outer or inner side.
///
/// `face` is the number of the face in `body::topology`. The areas lie in the plane z = 0 (as `sketch::letters::draw`
/// gives them): their origin lands on `seat.point`, their x runs along `seat.direction` and their y to the left of it
/// seen from outside. `height` is the distance from the face, above 0, in millimetres.
///
/// Refused: a face of another shape (a sphere and a torus cannot be wrapped without stretching, `letters_straight`
/// works on them), a letter that does not lie on the face with all of its area, a text longer than once around, on a
/// cone a letter that reaches over or behind the tip, and a height that passes the axis.
pub fn letters_wrapped(
    shapes: &mut Shapes,
    body: &Body,
    face: u32,
    areas: &[Area],
    seat: &Seat,
    height: f64,
    relief: Relief,
) -> Result<Body> {
    known(shapes, Some(body), None)?;
    asked(areas, height)?;
    if !body.solid {
        return Err(Error::refused("letters need a solid body"));
    }
    let found = topology(shapes, body)?;
    let wrap = Wrap::new(shapes, &found, face, seat, height, relief)?;
    wrap.check(body, &found, face, areas)?;
    let mut tools = Vec::with_capacity(areas.len());
    for area in areas {
        let pieces = wrap.solid(area)?;
        tools.push(sew(shapes, &pieces, SEWN)?.body);
    }
    let tools: Vec<&Body> = tools.iter().collect();
    match relief {
        Relief::Raised => {
            let all: Vec<&Body> = std::iter::once(body).chain(tools).collect();
            join(shapes, &all)
        }
        Relief::Cut => cut(shapes, body, &tools),
    }
}

/// How the flat letters are laid onto the face.
struct Wrap {
    /// The surface beyond the face, `sunk` from it, where the letter solids begin.
    base: Surface,
    /// The surface at the height beside it.
    top: Surface,
    /// z is the axis; on a cone it opens along z.
    frame: Frame,
    /// Half of the opening of a cone, 0 for a cylinder.
    half: f64,
    /// The radius of the cylinder, or of the cone at the height of `frame.origin`.
    radius: f64,
    /// The angle of the seat.
    angle: f64,
    /// The height of the seat on a cylinder, its distance from the tip along the wall on a cone.
    along: f64,
    /// The flat letter at (u, v) lies `u * x + v * y` from the seat, as (around, along the wall).
    x: Vec2,
    y: Vec2,
    /// The way from the face to the height beside it, along the outward normal of the surface.
    rise: f64,
    /// The same way to where the letter solids begin, on the other side of the face.
    sunk: f64,
}

impl Wrap {
    fn new(shapes: &Shapes, found: &Topology, face: u32, seat: &Seat, height: f64, relief: Relief) -> Result<Wrap> {
        let face = found.faces.get(face as usize);
        let face = face.ok_or_else(|| Error::refused("the body has no face with this number"))?;
        let surface = shapes.surfaces.get(face.surface as usize);
        let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
        let (frame, radius, half) = match *surface {
            Surface::Cylinder { frame, radius } => (frame, radius, 0.0),
            Surface::Cone { frame, radius, half_angle } if half_angle > 0.0 => (frame, radius, half_angle),
            Surface::Cone { frame, radius, half_angle } => {
                (Frame { y: -frame.y, z: -frame.z, ..frame }, radius, -half_angle)
            }
            Surface::Sphere { .. } | Surface::Torus { .. } => {
                return Err(Error::refused(
                    "letters cannot be wrapped around a sphere or a torus without stretching; push them straight onto it",
                ));
            }
            Surface::Plane { .. } => return Err(Error::refused("a flat face takes letters pushed straight onto it")),
            Surface::Spline(_) => return Err(missing("letters wrapped around a spline surface")),
        };
        if !(finite(seat.point) && finite(seat.direction)) {
            return Err(Error::refused("the seat of a text is not a number"));
        }
        let local = frame.local(seat.point);
        let out = local.x.hypot(local.y);
        let there = radius + local.z * half.tan();
        if !(((out - there) * half.cos()).abs() <= BESIDE && there > BESIDE) {
            return Err(Error::refused("the seat of the text does not lie on the face"));
        }
        let angle = local.y.atan2(local.x);
        // Outwards from the body, then the ways around and up along the wall
        let side = if face.reversed { -1.0 } else { 1.0 };
        let (sin, cos) = angle.sin_cos();
        let ray = frame.vector(Vec3::new(cos, sin, 0.0));
        let around = frame.vector(Vec3::new(-sin, cos, 0.0));
        let up = ray * half.sin() + frame.z * half.cos();
        let normal = (ray * half.cos() - frame.z * half.sin()) * side;
        let flat = seat.direction - normal * seat.direction.dot(normal);
        let x = flat.unit().filter(|_| flat.length() > 1e-6 * seat.direction.length());
        let x = x.ok_or_else(|| Error::refused("the direction of the text does not run along the face"))?;
        let y = normal.cross(x);
        let on = |v: Vec3| Vec2::new(v.dot(around), v.dot(up));
        let rise = side * if relief == Relief::Raised { height } else { -height };
        let along = if half > 0.0 { there / half.sin() } else { local.z };
        let sunk = -SUNK.copysign(rise);
        let beside = |by: f64| {
            if half > 0.0 {
                let apex = -radius / half.tan() - by / half.sin();
                let origin = frame.origin + frame.z * apex;
                Ok(Surface::Cone { frame: Frame { origin, ..frame }, radius: 0.0, half_angle: half })
            } else if radius + by > SEWN {
                Ok(Surface::Cylinder { frame, radius: radius + by })
            } else {
                Err(Error::refused(format!("a height of {height} mm passes the axis of the cylinder")))
            }
        };
        let (base, top) = (beside(sunk)?, beside(rise)?);
        Ok(Wrap { base, top, frame, half, radius, angle, along, x: on(x), y: on(y), rise, sunk })
    }

    /// Where a point of the flat letters and its derivative go: the angle and the place along the wall (height on a
    /// cylinder, distance from the tip on a cone), and both derivatives.
    fn roll(&self, at: Vec3, way: Vec3) -> Result<[Vec2; 2]> {
        let lay = |p: Vec3| self.x * p.x + self.y * p.y;
        let (p, d) = (lay(at), lay(way));
        if self.half == 0.0 {
            let angle = self.angle + p.x / self.radius;
            return Ok([Vec2::new(angle, self.along + p.y), Vec2::new(d.x / self.radius, d.y)]);
        }
        // Unrolled, the tip is the middle of a sector; x of `q` leads from it through the seat
        let q = Vec2::new(self.along + p.y, p.x);
        let dq = Vec2::new(d.y, d.x);
        let far = q.x.hypot(q.y);
        if !(far > SEWN) {
            return Err(Error::refused("a letter reaches over the tip of the cone"));
        }
        let turn = q.y.atan2(q.x);
        let sin = self.half.sin();
        Ok([Vec2::new(self.angle + turn / sin, far), Vec2::new(q.cross(dq) / (far * far) / sin, q.dot(dq) / far)])
    }

    /// The point of the face and the direction from the axis, both in the frame, with their derivatives.
    fn foot(&self, at: Vec3, way: Vec3) -> Result<[Vec3; 4]> {
        let [p, d] = self.roll(at, way)?;
        let (sin, cos) = p.x.sin_cos();
        let ray = Vec3::new(cos, sin, 0.0);
        let turning = Vec3::new(-sin, cos, 0.0) * d.x;
        let (out, z, dz, dout) = if self.half == 0.0 {
            (self.radius, p.y, d.y, 0.0)
        } else {
            let (s, c) = self.half.sin_cos();
            let apex = -self.radius / self.half.tan();
            (p.y * s, p.y * c + apex, d.y * c, d.y * s)
        };
        if self.half > 0.0 && !(out > SEWN && out + self.rise * self.half.cos() > SEWN) {
            return Err(Error::refused("the height of a letter passes the axis of the cone"));
        }
        Ok([ray * out + Vec3::Z * z, turning * out + ray * dout + Vec3::Z * dz, ray, turning])
    }

    /// The place `by` millimetres beside a point of the face, from its foot and direction.
    fn raise(&self, foot: Vec3, ray: Vec3, by: f64) -> Vec3 {
        let (s, c) = self.half.sin_cos();
        foot + (ray * c - Vec3::Z * s) * by
    }

    /// Every letter has to lie on the face with all of its area, and they all together within one turn.
    fn check(&self, body: &Body, found: &Topology, face: u32, areas: &[Area]) -> Result<()> {
        let face = &found.faces[face as usize];
        let sin = if self.half > 0.0 { self.half.sin() } else { 1.0 };
        // Triangles and corners of borders of the face as (angle, place along the wall)
        let unroll = |p: Vec3| {
            let q = self.frame.local(p);
            let along = if self.half > 0.0 {
                (q.x.hypot(q.y) * self.half.sin() + (q.z + self.radius / self.half.tan()) * self.half.cos()).abs()
            } else {
                q.z
            };
            Vec2::new(q.y.atan2(q.x), along)
        };
        let radius_at = |along: f64| if self.half > 0.0 { along * sin } else { self.radius };
        let near = |p: Vec2, at: Vec2| {
            let turn = (p.x - at.x + PI).rem_euclid(TAU) - PI;
            Vec2::new(turn * radius_at(at.y), p.y - at.y)
        };
        let triangles: Vec<[Vec2; 3]> = face
            .triangles
            .iter()
            .map(|t| body.mesh.triangles[*t as usize].map(|i| unroll(body.mesh.points[i as usize])))
            .collect();
        let slack = 4.0 * DISTANCE;
        let on_face = |at: Vec2| {
            triangles.iter().any(|t| {
                let p = t.map(|corner| near(corner, at));
                let wide = p.iter().any(|a| p.iter().any(|b| (a.x - b.x).abs() > PI * radius_at(at.y)));
                !wide && distance_to_triangle(p) <= slack
            })
        };
        let mut rims = Vec::new();
        for ring in &face.loops {
            for &(edge, _) in &ring.edges {
                let piece = &found.edges[edge as usize].curve;
                for i in 0..4 * LOOKS {
                    let t = piece.start + (piece.end - piece.start) * i as f64 / (4 * LOOKS) as f64;
                    rims.push(unroll(piece.curve.point(t)));
                }
            }
        }
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for area in areas {
            if area.place != Frame::WORLD {
                return Err(Error::refused("letters to be wrapped have to lie in the plane z = 0"));
            }
            let mut outlines: Vec<Vec<Vec2>> = Vec::new();
            let mut tips = Vec::new();
            for border in &area.borders {
                let mut outline = Vec::new();
                for (_, piece) in border {
                    for i in 0..LOOKS {
                        let t = piece.start + (piece.end - piece.start) * i as f64 / LOOKS as f64;
                        let at = piece.curve.point(t);
                        if at.z != 0.0 {
                            return Err(Error::refused("letters to be wrapped have to lie in the plane z = 0"));
                        }
                        let [p, _] = self.roll(at, Vec3::X)?;
                        (low, high) = (low.min(p.x), high.max(p.x));
                        outline.push(p);
                        let flat = self.x * at.x + self.y * at.y;
                        tips.push(Vec2::new(self.along + flat.y, flat.x));
                    }
                }
                if self.half > 0.0 {
                    let behind = |w: &[Vec2]| w[0].x < 0.0 && (w[0].y >= 0.0) != (w[1].y >= 0.0);
                    let mut steps: Vec<Vec2> = tips.clone();
                    steps.extend(tips.first().copied());
                    if steps.windows(2).any(behind) {
                        return Err(Error::refused("a letter reaches behind the tip of the cone"));
                    }
                    tips.clear();
                }
                outlines.push(outline);
            }
            if high - low >= TAU - 1e-9 {
                return Err(Error::refused("the text is longer than once around: it would overlap itself"));
            }
            let off =
                || Error::refused("a letter does not lie on the face with all of its area: it reaches over a rim");
            if !outlines.iter().flatten().all(|p| on_face(*p)) {
                return Err(off());
            }
            // A hole of the face, or a corner of its border, inside of a letter
            let inside = |at: Vec2| {
                let mut odd = false;
                let mut least = f64::INFINITY;
                for outline in &outlines {
                    for (i, a) in outline.iter().enumerate() {
                        let (a, b) = (near(*a, at), near(outline[(i + 1) % outline.len()], at));
                        least = least.min(distance_to_side(a, b));
                        if (a.y > 0.0) != (b.y > 0.0) && (a.x * b.y - a.y * b.x) / (b.y - a.y) > 0.0 {
                            odd = !odd;
                        }
                    }
                }
                odd && least > slack
            };
            if rims.iter().any(|p| inside(*p)) {
                return Err(off());
            }
        }
        Ok(())
    }

    /// The faces of the solid of one letter.
    fn solid(&self, area: &Area) -> Result<Vec<Piece>> {
        let mut faces = vec![
            Piece { surface: self.base.clone(), borders: Vec::new() },
            Piece { surface: self.top.clone(), borders: Vec::new() },
        ];
        // To the left of a border lies the letter; a face whose normal points against the surface's sees it mirrored
        let mirrored = self.x.cross(self.y) < 0.0;
        for border in &area.borders {
            let mut low = Vec::with_capacity(border.len());
            let mut high = Vec::with_capacity(border.len());
            for (_, piece) in border {
                let (below, above, wall) = self.wall(piece)?;
                low.push(below);
                high.push(above);
                faces.push(wall);
            }
            if mirrored {
                for chain in [&mut low, &mut high] {
                    chain.reverse();
                    for piece in chain.iter_mut() {
                        *piece = piece.reversed();
                    }
                }
            }
            faces[0].borders.push(low);
            faces[1].borders.push(high);
        }
        Ok(faces)
    }

    /// The two edges that one piece of a flat border becomes, on the face and beside it, and the wall between them.
    fn wall(&self, piece: &Segment) -> Result<(Segment, Segment, Piece)> {
        let (from, to) = (piece.start_point(), piece.end_point());
        let straight = matches!(piece.curve, Curve::Line { .. });
        let way = to - from;
        let [a, b] = [self.roll(from, way)?, self.roll(to, way)?];
        let ends = |at: Vec3| -> Result<[Vec3; 2]> {
            let [foot, _, ray, _] = self.foot(at, Vec3::X)?;
            let [below, above] = [self.sunk, self.rise].map(|by| self.frame.point(self.raise(foot, ray, by)));
            Ok([below, above])
        };
        let [[low_a, high_a], [low_b, high_b]] = [ends(from)?, ends(to)?];
        // Along a straight line of the surface: the wall is flat
        let level = if self.half == 0.0 {
            (a[0].x - b[0].x).abs() * self.radius < FIT
        } else {
            let [p, q] = [from, to].map(|p| {
                let flat = self.x * p.x + self.y * p.y;
                Vec2::new(self.along + flat.y, flat.x)
            });
            p.cross(q).abs() < FIT * (q - p).length()
        };
        if straight && level {
            let below = line(low_a, low_b)?;
            let above = line(high_a, high_b)?;
            let normal = (low_b - low_a).cross(high_a - low_a);
            let plane = Frame::around(low_a, normal);
            let plane = plane.ok_or_else(|| Error::refused("a piece of a letter is too short to be bent"))?;
            let border = vec![below.clone(), line(low_b, high_b)?, above.reversed(), line(high_a, low_a)?];
            let wall = Piece { surface: Surface::Plane { frame: plane }, borders: vec![border] };
            return Ok((below, above, wall));
        }
        // Across a cylinder: both edges are arcs and the wall is flat
        if straight && self.half == 0.0 && (a[0].y - b[0].y).abs() < FIT {
            let arc = |radius: f64| {
                let frame = Frame { origin: self.frame.origin + self.frame.z * a[0].y, ..self.frame };
                Segment { curve: Curve::Circle { frame, radius }, start: a[0].x, end: b[0].x }
            };
            let (below, above) = (arc(self.radius + self.sunk), arc(self.radius + self.rise));
            // Seen along the axis the wall is a sector of a ring
            let turn = (b[0].x - a[0].x) * (self.rise - self.sunk);
            let normal = self.frame.z * if turn > 0.0 { -1.0 } else { 1.0 };
            let plane = Frame::around(low_a, normal).ok_or_else(|| Error::broken("an axis without a direction"))?;
            let border = vec![below.clone(), line(low_b, high_b)?, above.reversed(), line(high_a, low_a)?];
            let wall = Piece { surface: Surface::Plane { frame: plane }, borders: vec![border] };
            return Ok((below, above, wall));
        }
        let (knots, feet, rays) = self.fitted(piece)?;
        let beside = |by: f64| -> Vec<Vec3> {
            feet.iter().zip(&rays).map(|(p, ray)| self.frame.point(self.raise(*p, *ray, by))).collect()
        };
        let (low, high) = (beside(self.sunk), beside(self.rise));
        let edge = |points: &[Vec3]| {
            let spline = Spline { degree: 3, knots: knots.clone(), points: points.to_vec(), weights: Vec::new() };
            let (start, end) = spline.domain();
            Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
        };
        let surface = SplineSurface {
            degree_u: 3,
            degree_v: 1,
            knots_u: knots.clone(),
            knots_v: vec![0.0, 0.0, 1.0, 1.0],
            // Further than the wall on both sides: at the very end of a surface the kernel finds places badly
            points: low.iter().zip(&high).flat_map(|(a, b)| [*a - (*b - *a) * MORE, *b + (*b - *a) * MORE]).collect(),
            weights: Vec::new(),
        };
        let (below, above) = (edge(&low), edge(&high));
        let last = low.len() - 1;
        let border = vec![below.clone(), line(low[last], high[last])?, above.reversed(), line(high[0], low[0])?];
        let wall = Piece { surface: Surface::Spline(Arc::new(surface)), borders: vec![border] };
        Ok((below, above, wall))
    }

    /// Cubic splines through the feet and the directions from the axis of one flat curve, with common knots: the knots,
    /// the points of the feet and those of the directions, both in the frame.
    #[allow(clippy::type_complexity)] // three lists, named in the comment above
    fn fitted(&self, piece: &Segment) -> Result<(Vec<f64>, Vec<Vec3>, Vec<Vec3>)> {
        let span = piece.end - piece.start;
        // Of t from 0 to 1 along the piece
        let true_at = |t: f64| -> Result<[Vec3; 4]> {
            let at = piece.start + span * t;
            let [point, way, _] = piece.curve.derivatives(at);
            self.foot(point, way * span)
        };
        let scale = self.radius.abs().max(self.along.abs() * self.half.sin()) + self.rise.abs();
        let mut steps = vec![0.0];
        let mut open = vec![(1.0, 0), (0.75, 0), (0.5, 0), (0.25, 0)];
        let mut from = 0.0;
        while let Some(&(to, depth)) = open.last() {
            let (a, b) = (true_at(from)?, true_at(to)?);
            let width = to - from;
            let mut off: f64 = 0.0;
            for i in 1..8 {
                let s = i as f64 / 8.0;
                let (r, square) = (1.0 - s, s * s);
                let t = true_at(from + width * s)?;
                let cubic = |p: usize| {
                    a[p] * (r * r * (1.0 + 2.0 * s))
                        + b[p] * (square * (3.0 - 2.0 * s))
                        + (a[p + 1] * (s * r * r) - b[p + 1] * (square * r)) * width
                };
                off = off.max((cubic(0) - t[0]).length()).max((cubic(2) - t[2]).length() * scale);
            }
            if off <= 0.8 * FIT {
                open.pop();
                steps.push(to);
                from = to;
            } else if depth < HALVINGS {
                open.pop();
                open.extend([(to, depth + 1), (from + width / 2.0, depth + 1)]);
            } else {
                return Err(Error::refused(format!("a letter could not be bent to {FIT} mm")));
            }
        }
        let mut knots = vec![0.0; 4];
        let (mut feet, mut rays) = (Vec::new(), Vec::new());
        for (i, ends) in steps.windows(2).enumerate() {
            let (a, b) = (true_at(ends[0])?, true_at(ends[1])?);
            let third = (ends[1] - ends[0]) / 3.0;
            if i == 0 {
                feet.push(a[0]);
                rays.push(a[2]);
            }
            feet.extend([a[0] + a[1] * third, b[0] - b[1] * third]);
            rays.extend([a[2] + a[3] * third, b[2] - b[3] * third]);
            if i + 2 == steps.len() {
                feet.push(b[0]);
                rays.push(b[2]);
                knots.extend([ends[1]; 4]);
            } else {
                knots.extend([ends[1]; 2]);
            }
        }
        Ok((knots, feet, rays))
    }
}

fn line(a: Vec3, b: Vec3) -> Result<Segment> {
    let direction = (b - a).unit().ok_or_else(|| Error::refused("a piece of a letter is too short to be bent"))?;
    Ok(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}

/// How far the origin lies from the side between two points.
fn distance_to_side(a: Vec2, b: Vec2) -> f64 {
    let d = b - a;
    let t = (-a.dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (a + d * t).length()
}

/// How far the origin lies from a triangle, 0 inside of it.
fn distance_to_triangle([a, b, c]: [Vec2; 3]) -> f64 {
    let sides = [(a, b), (b, c), (c, a)];
    let turns = sides.map(|(p, q)| p.cross(q));
    if turns.iter().all(|t| *t > 0.0) || turns.iter().all(|t| *t < 0.0) {
        return 0.0;
    }
    sides.iter().map(|(p, q)| distance_to_side(*p, *q)).fold(f64::INFINITY, f64::min)
}
