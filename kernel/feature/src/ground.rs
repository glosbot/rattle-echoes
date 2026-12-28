// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface under a face, for many questions about places near it.

use geom::{Finder, Foot, SplineSurface, Surface};
use num::Vec3;

/// A surface that has prepared its search for nearest places.
pub(crate) struct Ground<'a> {
    pub surface: &'a Surface,
    net: Option<Net<'a>>,
}

struct Net<'a> {
    net: &'a SplineSurface,
    finder: Box<Finder<'a>>,
    /// Whether it goes around in u, and in v.
    closed: [bool; 2],
}

impl<'a> Ground<'a> {
    pub fn new(surface: &'a Surface) -> Ground<'a> {
        let net = match surface {
            Surface::Spline(net) => {
                Some(Net { net, finder: Box::new(net.finder()), closed: [net.is_closed_u(), net.is_closed_v()] })
            }
            _ => None,
        };
        Ground { surface, net }
    }

    /// The nearest place of the surface. With `from` it stays on the side of the surface from which it came, even where
    /// another part is nearer: on a spline surface it is the place that is reached by walking from these parameters, far
    /// quicker than a search, and on a cone it stays before or behind the tip.
    pub fn nearest(&self, place: Vec3, from: Option<(f64, f64)>) -> Foot {
        let Some(Net { net, finder, closed }) = &self.net else {
            return match (self.surface, from) {
                (Surface::Cone { .. }, Some((_, v))) => on_side(self.surface, v, place),
                _ => self.surface.nearest(place),
            };
        };
        let Some((u, v)) = from else { return finder.nearest(place) };
        let foot = net.nearest_from(place, u, v);
        // A walk stops at the seam of a closed surface. The other side of the seam goes on
        let Some((u, v)) = beyond(net, *closed, foot.u, foot.v) else { return foot };
        let other = net.nearest_from(place, u, v);
        if other.distance.abs() < foot.distance.abs() { other } else { foot }
    }
}

/// This near to its tip, in millimetres, a cone ends for `on_side`: the tip itself lies on both sides.
const TIP: f64 = 1e-9;

/// The nearest place of a cone on that side of its tip where `v` lies. The distance is told as if the lines of that side
/// went on beyond the tip, for so do those of the surfaces parallel to it.
fn on_side(cone: &Surface, v: f64, place: Vec3) -> Foot {
    let foot = cone.nearest(place);
    let Surface::Cone { frame, radius, half_angle } = cone else { return foot };
    let (sin, cos) = half_angle.sin_cos();
    let wide = |v: f64| radius * cos + v * sin;
    if wide(foot.v) * wide(v) >= 0.0 {
        return foot;
    }
    let side = wide(v).signum();
    let local = frame.local(place);
    let out = side * local.x.hypot(local.y);
    let u = (side * local.y).atan2(side * local.x);
    let v = ((out - radius) * sin + local.z * cos) * cos;
    let v = if side * wide(v) < TIP { (side * TIP - radius * cos) / sin } else { v };
    Foot { u, v, distance: side * ((out - radius) * cos - local.z * sin) }
}

/// The same place on the other side of the seam, when this one lies on it.
fn beyond(net: &SplineSurface, closed: [bool; 2], u: f64, v: f64) -> Option<(f64, f64)> {
    let other = |t: f64, (first, last): (f64, f64)| {
        if t <= first {
            last
        } else if t >= last {
            first
        } else {
            t
        }
    };
    let there =
        (if closed[0] { other(u, net.domain_u()) } else { u }, if closed[1] { other(v, net.domain_v()) } else { v });
    (there != (u, v)).then_some(there)
}
