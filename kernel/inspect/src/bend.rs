// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a surface bends in a place.

use geom::{SplineSurface, Surface};
use num::Vec3;

/// A derivative this much shorter than the other one stands still: the place is a pole of the parameters.
const STILL: f64 = 1e-6;
/// The bends of the lines through a pole fit one surface this closely, in 1/mm for bends below 1/mm, as parts above.
const FITS: f64 = 1e-6;
/// So many lines through a pole are looked at.
const LINES: usize = 7;

/// The two main bends of a surface in one place, in 1/mm: the smallest and the largest of all directions, at right angles
/// to each other. **Above 0 the body is convex there**: a ball of radius r has 1/r in all directions, and a round hole
/// -1/r around itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// The smaller one.
    pub least: f64,
    /// The larger one.
    pub most: f64,
    /// The direction of the smaller one, with length 1.
    pub least_way: Vec3,
    /// The direction of the larger one, with length 1.
    pub most_way: Vec3,
}

impl Bend {
    /// The product of both: above 0 on a bowl or a dome, below 0 on a saddle, 0 where the surface can be unrolled.
    pub fn gauss(&self) -> f64 {
        self.least * self.most
    }

    /// The mean of both.
    pub fn mean(&self) -> f64 {
        0.5 * (self.least + self.most)
    }

    /// The bend along a direction, after Euler's formula. What the direction has along the normal does not count. `None`
    /// when nothing else is left of it.
    pub fn along(&self, way: Vec3) -> Option<f64> {
        let (a, b) = (way.dot(self.least_way), way.dot(self.most_way));
        let size = a * a + b * b;
        (size > 1e-24 * way.dot(way)).then(|| (self.least * a * a + self.most * b * b) / size)
    }

    /// The smallest radius with which the body bends away from its outside (convex), in millimetres. `None` when it does
    /// not.
    pub fn convex_radius(&self) -> Option<f64> {
        (self.most > 0.0).then(|| 1.0 / self.most)
    }

    /// The smallest radius with which it bends towards its outside (hollow), in millimetres: a ball mill has to be
    /// smaller. `None` when it does not.
    pub fn hollow_radius(&self) -> Option<f64> {
        (self.least < 0.0).then(|| -1.0 / self.least)
    }

    /// Of a surface at its parameters. With `reversed` the outside of the body lies against the normal of the surface.
    /// `None` where the surface has no normal, as in the tip of a cone.
    pub fn of(surface: &Surface, u: f64, v: f64, reversed: bool) -> Option<Bend> {
        let side = if reversed { -1.0 } else { 1.0 };
        let normal = surface.normal(u, v)?;
        if let Surface::Plane { frame } = surface {
            return Some(Bend { least: 0.0, most: 0.0, least_way: frame.x, most_way: frame.y });
        }
        if let Surface::Sphere { frame, radius } = surface {
            // At the poles the derivatives say nothing.
            let one = frame.y * u.cos() - frame.x * u.sin();
            return Some(Bend {
                least: side / radius,
                most: side / radius,
                least_way: one,
                most_way: normal.cross(one),
            });
        }
        let d = surface.derivatives(u, v);
        if let Surface::Spline(spline) = surface {
            let (long_u, long_v) = (d.u.length(), d.v.length());
            if long_u <= STILL * long_v || long_v <= STILL * long_u {
                return Bend::of_pole(spline, [u, v], long_u <= long_v, normal, side);
            }
        }
        let x = d.u.unit()?;
        let y = normal.cross(x);
        // The steps along u and v in the plane of x and y: (a, 0) and (b, c)
        let (a, b, c) = (d.u.dot(x), d.v.dot(x), d.v.dot(y));
        if a == 0.0 || c.abs() <= 1e-12 * d.v.length() {
            return None;
        }
        // The second derivatives along the normal, turned into that plane; a ball bends away from its normal.
        let (uu, uv, vv) = (-side * d.uu.dot(normal), -side * d.uv.dot(normal), -side * d.vv.dot(normal));
        let xx = uu / (a * a);
        let xy = (uv / a - xx * b) / c;
        let yy = (vv - 2.0 * b * c * xy - b * b * xx) / (c * c);
        Bend::of_form([xx, xy, yy], x, y, normal)
    }

    /// The two main bends of the form with these entries in the directions x and y of the tangent plane.
    fn of_form([xx, xy, yy]: [f64; 3], x: Vec3, y: Vec3, normal: Vec3) -> Option<Bend> {
        let (middle, half) = (0.5 * (xx + yy), 0.5 * (xx - yy));
        let away = half.hypot(xy);
        // The direction of the larger one has half the angle of (half, xy).
        let turn = 0.5 * xy.atan2(half);
        let most_way = x * turn.cos() + y * turn.sin();
        let bend = Bend { least: middle - away, most: middle + away, least_way: normal.cross(most_way), most_way };
        (bend.least.is_finite() && bend.most.is_finite()).then_some(bend)
    }

    /// In a smooth pole, where one parameter stands still: each line of the other parameter through it has its own
    /// direction, and its bend along the normal is that of the surface in this direction (Meusnier). Three of them give
    /// the form (Euler), and the others have to agree; else the pole is a tip.
    fn of_pole(spline: &SplineSurface, at: [f64; 2], u_still: bool, normal: Vec3, side: f64) -> Option<Bend> {
        let (low, high) = if u_still { spline.domain_u() } else { spline.domain_v() };
        let out = normal * side;
        let x = geom::Frame::around(Vec3::ZERO, normal)?.x;
        let y = normal.cross(x);
        let mut lines = Vec::with_capacity(LINES);
        for k in 0..LINES {
            let other = low + (high - low) * (k as f64 + 0.5) / LINES as f64;
            let d = if u_still { spline.derivatives(other, at[1]) } else { spline.derivatives(at[0], other) };
            let (first, second) = if u_still { (d.v, d.vv) } else { (d.u, d.uu) };
            let way = first.unit()?;
            if way.dot(out).abs() > STILL.sqrt() {
                return None;
            }
            let (c, s) = (way.dot(x), way.dot(y));
            lines.push(([c * c, 2.0 * c * s, s * s], -second.dot(out) / first.dot(first)));
        }
        let det = |[a, b, c]: [[f64; 3]; 3]| {
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
        };
        let mut best: Option<(f64, [usize; 3])> = None;
        for i in 0..LINES {
            for j in i + 1..LINES {
                for k in j + 1..LINES {
                    let size = det([lines[i].0, lines[j].0, lines[k].0]);
                    if best.is_none_or(|best| size.abs() > best.0.abs()) {
                        best = Some((size, [i, j, k]));
                    }
                }
            }
        }
        let (size, three) = best.filter(|best| best.0.abs() > 1e-6)?;
        let rows = three.map(|i| lines[i].0);
        let form = [0, 1, 2].map(|column| {
            let mut changed = rows;
            for (row, i) in changed.iter_mut().zip(three) {
                row[column] = lines[i].1;
            }
            det(changed) / size
        });
        let fits = |&(row, bend): &([f64; 3], f64)| {
            let found = row[0] * form[0] + row[1] * form[1] + row[2] * form[2];
            (found - bend).abs() <= FITS * (1.0 + bend.abs())
        };
        lines.iter().all(fits).then(|| Bend::of_form(form, x, y, normal)).flatten()
    }
}
