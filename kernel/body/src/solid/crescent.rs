// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two round surfaces whose axes are almost one: a rod in the hole of a ring, but for a thousandth of a millimetre
//! beside its middle. They go into each other in a thin crescent that can reach around half of the ring, or in a band
//! all around it whose width changes.

use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The least number of places around the axis.
const LEAST: usize = 48;
/// So far the axes may lean against each other, as a sine.
const LEAN: f64 = 0.1;

/// Lines on the first surface, or close to it, where the two are deepest in each other and where they cross.
pub struct Crescent {
    pub deepest: Vec<Vec3>,
    /// Around the crescent, closed; or the two sides of a band.
    pub borders: Vec<Vec<Vec3>>,
    /// Does it go all around the axis?
    pub is_band: bool,
}

/// A tube around an axis, or a ball as a tube of the radius 0 around its middle.
struct Tube<'a> {
    frame: Frame,
    major: f64,
    minor: f64,
    other: &'a Surface,
    /// 1 if the other surface is outside of the tube at the place of touch, or -1.
    sign: f64,
    /// Around the tube, where the two come closest to each other on the whole.
    at: f64,
}

impl Tube<'_> {
    fn point(&self, around: f64, across: f64) -> Vec3 {
        let r = self.major + self.minor * across.cos();
        self.frame.point(Vec3::new(r * around.cos(), r * around.sin(), self.minor * across.sin()))
    }

    /// How far a point of the tube is from the other surface, below 0 where the tube has gone through it.
    fn gap(&self, around: f64, across: f64) -> f64 {
        self.sign * self.other.nearest(self.point(around, across)).distance
    }

    /// Where the tube is deepest in the other surface at one place around the axis, and how deep.
    fn deepest(&self, around: f64) -> (f64, f64) {
        let (mut low, mut high) = (self.at - 0.4, self.at + 0.4);
        for _ in 0..60 {
            let (one, two) = (low + (high - low) * 0.382, low + (high - low) * 0.618);
            if self.gap(around, one) < self.gap(around, two) { high = two } else { low = one }
        }
        let across = (low + high) / 2.0;
        (across, -self.gap(around, across))
    }

    /// Both places beside the deepest one at which the two cross.
    fn borders(&self, around: f64, across: f64) -> Option<[f64; 2]> {
        let find = |side: f64| {
            let (mut inside, mut outside) = (across, across + side * 0.8);
            if self.gap(around, outside) <= 0.0 {
                return None;
            }
            for _ in 0..60 {
                let middle = (inside + outside) / 2.0;
                if self.gap(around, middle) < 0.0 { inside = middle } else { outside = middle }
            }
            Some((inside + outside) / 2.0)
        };
        Some([find(-1.0)?, find(1.0)?])
    }

    fn new<'a>(tube: &Surface, other: &'a Surface) -> Option<Tube<'a>> {
        let axis = match other {
            Surface::Cylinder { frame, .. }
            | Surface::Cone { frame, .. }
            | Surface::Torus { frame, .. }
            | Surface::Plane { frame } => frame,
            _ => return None,
        };
        let is_plane = matches!(other, Surface::Plane { .. });
        let (frame, major, minor) = match tube {
            Surface::Torus { frame, major, minor } => (*frame, *major, *minor),
            Surface::Sphere { frame, radius } if !is_plane => (Frame::around(frame.origin, axis.z)?, 0.0, *radius),
            _ => return None,
        };
        let away = axis.local(frame.origin);
        if frame.z.cross(axis.z).length() > LEAN || !is_plane && away.x.hypot(away.y) > LEAN * minor {
            return None;
        }
        let mut found = Tube { frame, major, minor, other, sign: 1.0, at: 0.0 };
        // The other surface can be on either side of the tube. Closest to it is the place where the gap has its least
        // size over the whole way around.
        let size = |tube: &Tube, across: f64| (0..4).map(|k| tube.gap(FRAC_PI_2 * k as f64, across).abs()).sum::<f64>();
        let steps = if major > 0.0 { -32..32 } else { -15..16 };
        let tries = steps.map(|k| PI * f64::from(k) / 32.0);
        found.at = tries.min_by(|x, y| size(&found, *x).total_cmp(&size(&found, *y)))?;
        let beside = |tube: &Tube, way: f64| (0..4).map(|k| tube.gap(FRAC_PI_2 * k as f64, tube.at + way)).sum::<f64>();
        let bend = beside(&found, 0.4) + beside(&found, -0.4) - 2.0 * beside(&found, 0.0);
        found.sign = if bend < 0.0 { -1.0 } else { 1.0 };
        Some(found)
    }
}

/// The angles at which a face has corners, with others between them where they are too far apart. An edge from one of
/// these columns of corners to the next one crosses few others.
fn columns(tube: &Tube, corners: &[Vec3], step: f64) -> Vec<f64> {
    let own = corners.iter().map(|&p| {
        let p = tube.frame.local(p);
        p.y.atan2(p.x).rem_euclid(TAU)
    });
    let mut own: Vec<f64> = own.collect();
    own.sort_unstable_by(f64::total_cmp);
    own.dedup_by(|next, kept| *next - *kept < 0.05 * step);
    while own.len() > 1 && own[own.len() - 1] - own[0] > TAU - 0.05 * step {
        own.pop();
    }
    if own.is_empty() {
        own.push(0.0);
    }
    let mut found = Vec::new();
    for (i, &from) in own.iter().enumerate() {
        let to = own.get(i + 1).map_or(own[0] + TAU, |&next| next);
        let count = ((to - from) / step - 1e-6).ceil().max(1.0);
        found.extend((0..count as usize).map(|k| from + (to - from) * k as f64 / count));
    }
    found
}

/// `corners` are those of the first face near the second one. `None` where the two are nowhere deeper in each other than
/// `least`, or somewhere deeper than `most`.
pub fn crescent(
    [tube, other]: [&Surface; 2],
    corners: impl FnOnce() -> Vec<Vec3>,
    least: f64,
    most: f64,
) -> Option<Crescent> {
    let tube = Tube::new(tube, other)?;
    // Most pairs are nowhere near each other.
    if (0..LEAST).all(|i| tube.gap(TAU * i as f64 / LEAST as f64, tube.at).abs() > 4.0 * most) {
        return None;
    }
    let wide = tube.major + tube.minor * tube.at.cos();
    let step = 2.0 * (1.0 - (geom::DISTANCE / wide.abs().max(geom::DISTANCE)).min(1.0)).acos();
    let angles = columns(&tube, &corners(), step.min(TAU / LEAST as f64));
    let count = angles.len();
    let angle = |i: usize| angles[i % count];
    let places: Vec<(f64, f64)> = (0..count).map(|i| tube.deepest(angle(i))).collect();
    let deep = places.iter().map(|place| place.1).fold(f64::NEG_INFINITY, f64::max);
    if deep <= least || deep > most {
        return None;
    }
    let is_in = |i: usize| places[i % count].1 > least;
    // The first place of the crescent, and how many follow it. With more than one crescent the deepest one counts.
    let top = (0..count).max_by(|&i, &j| places[i].1.total_cmp(&places[j].1))?;
    let before = (1..count).take_while(|&k| is_in(top + count - k)).count();
    let after = (1..count).take_while(|&k| is_in(top + k)).count();
    let is_band = before + 1 >= count;
    let (first, length) = if is_band { (0, count) } else { (top + count - before, before + 1 + after) };
    let mut deepest = Vec::new();
    let mut sides = [Vec::new(), Vec::new()];
    for i in (first..first + length).map(|i| i % count) {
        let across = places[i].0;
        deepest.push(tube.point(angle(i), across));
        let borders = tube.borders(angle(i), across)?;
        for (side, border) in sides.iter_mut().zip(borders) {
            side.push(tube.point(angle(i), border));
        }
    }
    if is_band {
        return Some(Crescent { deepest, borders: sides.into(), is_band });
    }
    // Both tips: there the two only touch.
    let tip = |mut inside: f64, mut outside: f64| {
        for _ in 0..50 {
            let middle = (inside + outside) / 2.0;
            if tube.deepest(middle).1 > 0.0 { inside = middle } else { outside = middle }
        }
        tube.point(inside, tube.deepest(inside).0)
    };
    let last = first + length - 1;
    // The angle at a place, near another angle.
    let near = |i: usize, at: f64| at + (angle(i) - at + PI).rem_euclid(TAU) - PI;
    let (start, end) = (angle(first), angle(last));
    let tips = [tip(start, near(first + count - 1, start)), tip(end, near(last + 1, end))];
    let [one, mut two] = sides;
    two.reverse();
    let border = [vec![tips[0]], one, vec![tips[1]], two].concat();
    let deepest = [vec![tips[0]], deepest, vec![tips[1]]].concat();
    Some(Crescent { deepest, borders: vec![border], is_band })
}
