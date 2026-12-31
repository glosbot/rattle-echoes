// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How the area moves on its way up, and the curves and surfaces that follow from it.

use super::on_axis;
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

/// How closely a smooth twisted wall follows the helix, in millimetres.
const FIT: f64 = 1e-7;
/// The most pieces of a wall along the height.
const MOST_SPANS: f64 = 2000.0;

/// How the area moves on its way up.
pub(super) struct Motion {
    pub height: f64,
    pub twist: f64,
    pub scale: [f64; 2],
    /// The largest distance of a point of a border, or of its control net, from the axis.
    pub reach: f64,
}

/// Where the axes of the plane go at one share of the height.
#[derive(Clone, Copy)]
pub(super) struct Place {
    x: Vec2,
    y: Vec2,
    z: f64,
}

impl Place {
    pub(super) fn of(&self, p: Vec2) -> Vec3 {
        let q = self.x * p.x + self.y * p.y;
        Vec3::new(q.x, q.y, self.z)
    }
}

impl Motion {
    fn factors(&self, t: f64) -> [f64; 2] {
        self.scale.map(|s| if t == 1.0 { s } else { 1.0 + (s - 1.0) * t })
    }

    pub(super) fn place(&self, t: f64, twist: f64) -> Place {
        let [a, b] = self.factors(t);
        let (sin, cos) = (twist * t).sin_cos();
        Place { x: Vec2::new(a * cos, b * sin), y: Vec2::new(-a * sin, b * cos), z: self.height * t }
    }

    /// The place with its first and second derivatives by the share.
    fn derivatives(&self, t: f64, twist: f64) -> [Place; 3] {
        let [a, b] = self.factors(t);
        let [da, db] = self.scale.map(|s| s - 1.0);
        let (s, c) = (twist * t).sin_cos();
        let w = twist;
        let v = Vec2::new;
        [
            self.place(t, twist),
            Place {
                x: v(da * c - a * w * s, db * s + b * w * c),
                y: v(-da * s - a * w * c, db * c - b * w * s),
                z: self.height,
            },
            Place {
                x: v(-2.0 * da * w * s - a * w * w * c, 2.0 * db * w * c - b * w * w * s),
                y: v(-2.0 * da * w * c + a * w * w * s, -2.0 * db * w * s - b * w * w * c),
                z: 0.0,
            },
        ]
    }

    /// The pieces along the height that follow the helices within `FIT`, by the error of quintic Hermite pieces,
    /// h^6/46080 times the sixth derivative.
    pub(super) fn spans(&self) -> Result<usize> {
        let w = self.twist.abs();
        let most = self.scale[0].max(self.scale[1]).max(1.0);
        let slope = self.scale.map(|s| (s - 1.0).abs());
        let sixth = self.reach * (most * w.powi(6) + 6.0 * slope[0].max(slope[1]) * w.powi(5));
        let spans = (sixth / (46080.0 * FIT)).powf(1.0 / 6.0).max(w / FRAC_PI_2).ceil().max(1.0);
        if spans > MOST_SPANS {
            return Err(Error::limit("this twist needs too many pieces"));
        }
        Ok(spans as usize)
    }
}

/// A stretch of the height with its wall columns: one for a straight stretch between two places, several for a smooth
/// twisted one.
pub(super) struct Stretch {
    columns: Vec<Place>,
    pub(super) degree: usize,
    knots: Vec<f64>,
}

impl Stretch {
    pub(super) fn straight(from: Place, to: Place) -> Stretch {
        Stretch { columns: vec![from, to], degree: 1, knots: vec![0.0, 0.0, 1.0, 1.0] }
    }

    /// The quintic spline of the motion, C2 at its knots, from position, speed and acceleration at each of them.
    pub(super) fn helix(motion: &Motion, twist: f64, spans: usize) -> Stretch {
        let h = 1.0 / spans as f64;
        let mix = |a: Place, b: Place, x: f64, c: Place, y: f64| Place {
            x: a.x + b.x * x + c.x * y,
            y: a.y + b.y * x + c.y * y,
            z: a.z + b.z * x + c.z * y,
        };
        let data: Vec<[Place; 3]> = (0..=spans).map(|i| motion.derivatives(i as f64 / spans as f64, twist)).collect();
        let mut columns = Vec::with_capacity(3 * spans + 3);
        let mut knots = vec![0.0; 6];
        for i in 0..spans {
            let ([f0, d0, a0], [f1, d1, a1]) = (data[i], data[i + 1]);
            let zero = Place { x: Vec2::ZERO, y: Vec2::ZERO, z: 0.0 };
            let b1 = mix(f0, d0, h / 5.0, zero, 0.0);
            let b2 = mix(f0, d0, 2.0 * h / 5.0, a0, h * h / 20.0);
            let b4 = mix(f1, d1, -h / 5.0, zero, 0.0);
            let b3 = mix(f1, d1, -2.0 * h / 5.0, a1, h * h / 20.0);
            if i == 0 {
                columns.extend([f0, b1, b2, b3]);
            } else {
                columns.extend([b2, b3]);
            }
            if i + 1 < spans {
                // The point that both neighbours share: 2 b4 - b3
                columns.push(Place { x: b4.x * 2.0 - b3.x, y: b4.y * 2.0 - b3.y, z: b4.z * 2.0 - b3.z });
                knots.extend([(i + 1) as f64 / spans as f64; 3]);
            } else {
                columns.extend([b4, f1]);
            }
        }
        knots.extend([1.0; 6]);
        Stretch { columns, degree: 5, knots }
    }

    pub(super) fn first(&self) -> Place {
        self.columns[0]
    }

    pub(super) fn last(&self) -> Place {
        self.columns[self.columns.len() - 1]
    }

    /// The way of the point `p` of the plane up this stretch.
    pub(super) fn path(&self, p: Vec2) -> Segment {
        let points: Vec<Vec3> = self.columns.iter().map(|c| c.of(p)).collect();
        if self.degree == 1 || on_axis(p) {
            return line(points[0], points[points.len() - 1]);
        }
        let spline = Spline { degree: self.degree, knots: self.knots.clone(), points, weights: Vec::new() };
        Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
    }

    /// The wall over a piece of a border: exact across it.
    pub(super) fn wall(&self, piece: &Segment) -> Surface {
        let across = piece.to_spline();
        let (nu, nv) = (across.points.len(), self.columns.len());
        let mut points = Vec::with_capacity(nu * nv);
        let mut weights = Vec::new();
        for (i, p) in across.points.iter().enumerate() {
            points.extend(self.columns.iter().map(|c| c.of(Vec2::new(p.x, p.y))));
            if let Some(&w) = across.weights.get(i) {
                weights.extend(std::iter::repeat_n(w, nv));
            }
        }
        Surface::Spline(Arc::new(SplineSurface {
            degree_u: across.degree,
            degree_v: self.degree,
            knots_u: across.knots,
            knots_v: self.knots.clone(),
            points,
            weights,
        }))
    }
}

pub(super) fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    let direction = way.unit().unwrap_or(Vec3::Z);
    Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }
}

pub(super) fn plane_point(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.y)
}

/// The piece of a level: the piece of the border at that place. A line stays a line, a circle that only turns and grows
/// evenly stays a circle, everything else becomes the same spline with moved points.
pub(super) fn level_curve(piece: &Segment, at: Place) -> Segment {
    if let Curve::Line { .. } = piece.curve {
        return line(at.of(plane_point(piece.start_point())), at.of(plane_point(piece.end_point())));
    }
    let (size_x, size_y) = (at.x.length(), at.y.length());
    let even = (size_x - size_y).abs() < 1e-12 * size_x.max(1.0) && at.x.dot(at.y).abs() < 1e-12 * size_x * size_x;
    if let Curve::Circle { frame, radius } = &piece.curve
        && even
        && size_x > 0.0
    {
        let turn = |v: Vec3| {
            let q = at.x * v.x + at.y * v.y;
            Vec3::new(q.x, q.y, 0.0) * (1.0 / size_x)
        };
        let origin = at.of(plane_point(frame.origin));
        let (x, y) = (turn(frame.x), turn(frame.y));
        let frame = Frame { origin, x, y, z: x.cross(y) };
        return Segment { curve: Curve::Circle { frame, radius: radius * size_x }, start: piece.start, end: piece.end };
    }
    let mut spline = piece.to_spline();
    spline.points.iter_mut().for_each(|p| *p = at.of(plane_point(*p)));
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// How far a twisted wall reaches beyond its piece, as a share of the piece.
const BEYOND: f64 = 0.05;

/// The piece a little longer at both ends. A wall that ends exactly at its edge gives no place to a point that lies a hair
/// beyond it, and `body::measure` then searches for seconds where the edge runs.
pub(super) fn longer(piece: &Segment) -> Segment {
    let more = (piece.end - piece.start) * BEYOND;
    match piece.curve {
        Curve::Line { .. } => {}
        // A whole circle has no ends
        Curve::Circle { .. } if (piece.end - piece.start).abs() * (1.0 + 2.0 * BEYOND) < std::f64::consts::TAU => {}
        _ => return piece.clone(),
    }
    Segment { curve: piece.curve.clone(), start: piece.start - more, end: piece.end + more }
}
