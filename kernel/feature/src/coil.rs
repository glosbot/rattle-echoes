// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Coils: an outline carried around an axis and at the same time along it or away from it. `spring` builds on it.

pub(crate) mod facets;
pub(crate) mod helix;
pub(crate) mod room;
mod spring;

pub use spring::{Hook, Spring, SpringEnd, compression, tension};

use crate::checks::sound_place;
use crate::outline::SAME;
use crate::skin::{Outline, reach, ridden};
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};

/// An outline wound around an axis.
#[derive(Clone, Debug, PartialEq)]
pub struct Coil<'a> {
    /// The coil turns around its z axis. The origin of the outline begins on its x axis.
    pub axis: Frame,
    /// The borders of one area, the outer one first. Their x points away from the axis and their y along it. `wire`
    /// makes the usual ones.
    pub borders: &'a [Border],
    /// How far the origin of the outline is from the axis at the start, in millimetres.
    pub radius: f64,
    /// How long it is and how steep.
    pub size: CoilSize,
    /// The angle of the cone on which it lies, between its wall and its axis, in radians: above 0 it gets wider along z.
    pub taper: f64,
    /// How the outline stands.
    pub across: Across,
    /// It climbs clockwise, seen from above. The usual coil and the usual screw climb counter-clockwise.
    pub left: bool,
}

/// Two of the three sizes of a coil. All of them belong to the origin of the outline: the body is higher by the height
/// of the outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CoilSize {
    /// So many turns up to this height.
    TurnsHeight {
        /// Not only whole ones.
        turns: f64,
        /// In millimetres.
        height: f64,
    },
    /// So many turns with this height for each.
    TurnsPitch {
        /// Not only whole ones.
        turns: f64,
        /// In millimetres.
        pitch: f64,
    },
    /// As many turns as this height needs.
    HeightPitch {
        /// In millimetres.
        height: f64,
        /// In millimetres.
        pitch: f64,
    },
    /// A flat spiral: each turn is wider by the pitch and none of them climbs. It has no taper.
    Spiral {
        /// Not only whole ones.
        turns: f64,
        /// By how much the radius grows with each turn, in millimetres. Below 0 it winds inwards.
        pitch: f64,
    },
}

/// The plane in which the outline of a coil stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Across {
    /// Through the axis: a cut through the axis shows the outline itself, as with threads.
    Axis,
    /// Across the wire: a round outline gives a round wire, as with springs. Its x stays level.
    Wire,
}

/// The usual outlines of a coil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wire {
    /// By its diameter in millimetres.
    Round(f64),
    /// By its side.
    Square(f64),
    /// Three equal sides of this length, with the tip away from the axis.
    TipOut(f64),
    /// The same with the tip towards the axis.
    TipIn(f64),
}

/// Where the outline lies beside the radius of the coil.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    /// The radius is its outermost place.
    Inside,
    /// The radius goes through its middle, halfway between its innermost and its outermost place.
    On,
    /// The radius is its innermost place.
    Outside,
}

/// The border of a usual outline.
pub fn wire(kind: Wire, beside: Beside) -> Result<Border> {
    let size = match kind {
        Wire::Round(size) | Wire::Square(size) | Wire::TipOut(size) | Wire::TipIn(size) => size,
    };
    if !(size > SAME && size < 1e9) {
        return Err(Error::refused(format!("a wire cannot have the size {size}")));
    }
    let depth = if matches!(kind, Wire::TipOut(_) | Wire::TipIn(_)) { size * 0.75f64.sqrt() } else { size };
    let middle = match beside {
        Beside::Inside => -depth / 2.0,
        Beside::On => 0.0,
        Beside::Outside => depth / 2.0,
    };
    let (d, s) = (depth / 2.0, size / 2.0);
    let corners = match kind {
        Wire::Round(_) => {
            let frame = Frame { origin: Vec3::X * middle, ..Frame::WORLD };
            let curve = Curve::Circle { frame, radius: s };
            return Ok(vec![(0, Segment { curve, start: 0.0, end: TAU })]);
        }
        Wire::Square(_) => vec![(-d, -s), (d, -s), (d, s), (-d, s)],
        Wire::TipOut(_) => vec![(-d, -s), (d, 0.0), (-d, s)],
        Wire::TipIn(_) => vec![(d, -s), (d, s), (-d, 0.0)],
    };
    let at = |i: usize| Vec3::new(middle + corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    let line = |i: usize| {
        let (from, way) = (at(i), at(i + 1) - at(i));
        let curve = Curve::Line { origin: from, direction: way / way.length() };
        (i as u32, Segment { curve, start: 0.0, end: way.length() })
    };
    Ok((0..corners.len()).map(line).collect())
}

/// The way of the origin of an outline around the z axis: for each angle its distance from the axis and its height,
/// with their first derivatives. Smooth up to the third derivative.
pub(crate) type Way<'a> = dyn Fn(f64) -> [f64; 4] + 'a;

/// The plane of the outline at an angle: origin, x and y.
pub(crate) fn stand(way: &Way, across: Across, left: bool, angle: f64) -> [Vec3; 3] {
    let [out, height, grows, climbs] = way(angle);
    let (sin, cos) = if left { (-angle).sin_cos() } else { angle.sin_cos() };
    let away = Vec3::new(cos, sin, 0.0);
    let origin = away * out + Vec3::Z * height;
    match across {
        Across::Axis => [origin, away, Vec3::Z],
        Across::Wire => {
            let side = if left { Vec3::new(sin, -cos, 0.0) } else { Vec3::new(-sin, cos, 0.0) };
            let along = side * out + away * grows + Vec3::Z * climbs;
            // Level, across the wire and away from the axis
            let level = away * out - side * grows;
            let x = level / level.length();
            let y = if left { along.cross(x) } else { x.cross(along) };
            [origin, x, y / along.length()]
        }
    }
}

/// The coil. A path that brings two turns together or lets the outline reach the axis is refused. A solid ends flat, in
/// the planes in which the outline stands there.
pub fn coil(shapes: &mut Shapes, step: &Coil) -> Result<Body> {
    sound_place("a coil", &step.axis)?;
    let refused = |text: String| Err(Error::refused(text));
    let (turns, climb) = match step.size {
        CoilSize::TurnsHeight { turns, height } => (turns, height / turns),
        CoilSize::TurnsPitch { turns, pitch } => (turns, pitch),
        CoilSize::HeightPitch { height, pitch } => (height / pitch, pitch),
        CoilSize::Spiral { turns, .. } => (turns, 0.0),
    };
    if !(turns.is_finite() && turns > 1e-6 && climb.is_finite() && climb >= 0.0) {
        return refused(format!("a coil with {turns} turns and {climb} mm height for each"));
    }
    if turns > MOST_TURNS {
        return refused(format!("a coil with {turns} turns: more than {MOST_TURNS} are not made"));
    }
    if !(step.radius.is_finite() && step.radius > 0.0) {
        return refused(format!("a coil with the radius {}", step.radius));
    }
    let widens = match step.size {
        CoilSize::Spiral { .. } if step.taper != 0.0 => return refused("a flat spiral has no taper".into()),
        CoilSize::Spiral { pitch, .. } => pitch,
        _ if !(step.taper.abs() < FRAC_PI_2 - 1e-6) => {
            return refused(format!("a coil on a cone with {} degrees", step.taper.to_degrees()));
        }
        _ => climb * step.taper.tan(),
    };
    if !(widens.is_finite() && step.radius + widens * turns > 0.0) {
        return refused("the coil reaches its axis".into());
    }
    let (widens, climb) = (widens / TAU, climb / TAU);
    let way = |angle: f64| [step.radius + widens * angle, climb * angle, widens, climb];
    let outline = Outline::new(&Frame::WORLD, step.borders, true)?;
    if outline.rings.is_empty() {
        return refused("a coil needs an outline".into());
    }
    let whole = turns * TAU;
    let place = |angle: f64| stand(&way, step.across, step.left, angle);
    room::check(&step.borders[0], &place, step.left, [0.0, whole])?;
    let ride = helix::wound(&step.axis, 0.0, whole, reach(&outline), &place)?;
    ridden(shapes, &outline, &[ride], false, true)
}

/// More turns than any spring has. It keeps a slip of the pen from filling the memory.
const MOST_TURNS: f64 = 2000.0;
