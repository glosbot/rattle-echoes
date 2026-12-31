// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A sheet between two outlines that lie one above the other: ducts, hoods, hoppers, transitions from square to round.
//!
//! The outlines are matched where they run the same way. So every straight line from one to the other touches both of them in
//! one plane, the surface can be unrolled without stretching it, and parts of it that lie between two sides are flat.

mod body;
mod chain;
mod flat;

use crate::flat::in_reach;
use crate::rule::Rule;
use area2d::Border;
use geom::Frame;
use num::{Error, Result, Vec2, Vec3};

/// How the round parts are made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoftStyle {
    /// Rolled evenly.
    Bent,
    /// Folded on a press brake along straight lines, with flat facets between. No fold turns the outlines by more than this
    /// angle, in radians.
    Facets(f64),
}

/// A sheet between two outlines in parallel planes.
#[derive(Clone, Debug, PartialEq)]
pub struct LoftedFlange {
    /// Thickness, and the K factor or the bend table. The radii are those of the outlines.
    pub rule: Rule,
    /// Where the lower outline lies: in x and y of this frame, at z = 0.
    pub place: Frame,
    /// Lines and arcs, one after the other: closed, or open with two ends. It may turn only one way. The seam of a closed one
    /// is where it begins: best in the middle of a side.
    pub lower: Border,
    /// The same for the upper one, in the same x and y.
    pub upper: Border,
    /// Between the two planes, in millimetres.
    pub height: f64,
    /// How the round parts are made.
    pub style: LoftStyle,
    /// The outlines are the inner side of the sheet, which lies outside of them. Otherwise it lies inside: then no round part
    /// may be tighter than the thickness.
    pub outside: bool,
    /// How wide the seam of a closed one is open at its widest place, in millimetres; 0 for one that is welded shut.
    pub gap: f64,
}

/// What a point of an outline does while the direction turns.
#[derive(Clone, Copy, Debug)]
struct Round {
    centre: Vec2,
    /// 0 at a corner.
    radius: f64,
}

/// A part of the surface: `turn` holds the directions of both outlines at its beginning and its end.
#[derive(Clone, Copy, Debug)]
enum Part {
    /// Between two sides, or a side and a point.
    Flat { turn: f64, lower: [Vec2; 2], upper: [Vec2; 2] },
    /// Between two arcs, or an arc and a point, or around a line between two corners.
    Round { turn: [f64; 2], lower: Round, upper: Round },
}

/// The straight line from the lower to the upper outline at one place of a layer of the sheet, with derivatives by the turn.
#[derive(Clone, Copy, Debug)]
struct Ruling {
    ends: [Vec3; 2],
    ways: [Vec3; 2],
    /// Out of the sheet, away from the inside of the outlines.
    normal: Vec3,
}

fn heading(turn: f64) -> Vec2 {
    let quarters = turn / std::f64::consts::FRAC_PI_2;
    if (quarters - quarters.round()).abs() < 1e-12 {
        let all = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
        let (x, y) = all[quarters.round().rem_euclid(4.0) as usize];
        return Vec2::new(x, y);
    }
    let (sin, cos) = turn.sin_cos();
    Vec2::new(cos, sin)
}

impl Round {
    fn at(&self, turn: f64) -> Vec2 {
        let way = heading(turn);
        self.centre + Vec2::new(way.y, -way.x) * self.radius
    }
}

fn raised(p: Vec2, z: f64) -> Vec3 {
    Vec3::new(p.x, p.y, z)
}

impl LoftedFlange {
    /// The usual one: bent, outside of its outlines, with a seam as wide as the gap of the rule.
    pub fn new(rule: &Rule, lower: Border, upper: Border, height: f64) -> LoftedFlange {
        LoftedFlange {
            rule: rule.clone(),
            place: Frame::WORLD,
            lower,
            upper,
            height,
            style: LoftStyle::Bent,
            outside: true,
            gap: rule.gap,
        }
    }

    /// How far the other side of the sheet lies from the outlines, along the normal.
    fn over(&self) -> f64 {
        if self.outside { self.rule.thickness } else { -self.rule.thickness }
    }

    fn check(&self) -> Result<()> {
        self.rule.check()?;
        if !(self.height > 1e-3 && self.height < 1e6 && self.gap >= 0.0 && self.gap < 1e6) {
            return Err(Error::refused("a lofted flange needs a height above 0, and a gap of 0 or more"));
        }
        if let LoftStyle::Facets(angle) = self.style
            && !(angle > 1e-3 && angle < std::f64::consts::PI)
        {
            return Err(Error::refused("facets need a largest angle between 0.001 and half a turn"));
        }
        in_reach([&self.lower, &self.upper])?;
        let Frame { origin, x, y, z } = self.place;
        let unit = |v: Vec3| (v.length() - 1.0).abs() < 1e-9;
        if !(origin.is_finite() && unit(x) && unit(y) && (x.cross(y) - z).length() < 1e-9) {
            return Err(Error::refused("a lofted flange needs a right-handed place"));
        }
        Ok(())
    }

    /// The line between the outlines at this turn, on the layer that lies `over` outside of them. It ends in the two planes.
    fn ruling(&self, turn: f64, lower: Round, upper: Round, over: f64) -> Result<Ruling> {
        let way = raised(heading(turn), 0.0);
        let side = Vec3::new(-way.y, way.x, 0.0);
        let (p, q) = (raised(lower.at(turn), 0.0), raised(upper.at(turn), self.height));
        let (speed_p, speed_q) = (way * lower.radius, way * upper.radius);
        let (along, along_way) = (q - p, speed_q - speed_p);
        let (m, m_way) = (way.cross(along), side.cross(along) + way.cross(along_way));
        let size = m.length();
        if size < 1e-9 {
            return Err(Error::refused("the two outlines meet in a line that runs along them"));
        }
        let normal = m / size;
        let normal_way = (m_way - normal * normal.dot(m_way)) / size;
        // From the layer back along the line into the planes
        let back = -over * normal.z / self.height;
        let back_way = -over * normal_way.z / self.height;
        let shift = normal * over + along * back;
        let shift_way = normal_way * over + along_way * back + along * back_way;
        Ok(Ruling { ends: [p + shift, q + shift], ways: [speed_p + shift_way, speed_q + shift_way], normal })
    }
}
