// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Springs of round wire: compression springs with their ends closed and ground, tension springs with hooks.

use super::{Across, Way, Wire, helix, room, stand, wire};
use crate::checks::{sized, sound_place};
use crate::outline::SAME;
use crate::primitive::{End, cone};
use crate::skin::{Outline, Ride, ridden};
use body::{Body, Shapes};
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// A spring of round wire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// The wire turns around its z axis. The spring stands on its origin; the first turn begins on its x axis.
    pub axis: Frame,
    /// The diameter of the wire in millimetres.
    pub wire: f64,
    /// The diameter of the coil, from the middle of the wire to the middle of the wire.
    pub diameter: f64,
    /// It climbs clockwise, seen from above.
    pub left: bool,
}

/// How a compression spring ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpringEnd {
    /// The wire is cut off, and the last turn climbs as all others do.
    Open,
    /// The last turns at each end lie on each other.
    Closed {
        /// How many at each end; one is usual. They come on top of the active turns.
        turns: f64,
        /// How much air is left between them, in millimetres. A solid cannot touch itself, so it is above 0.
        gap: f64,
    },
}

/// What a tension spring has at an end. Hooks begin with the direction in which the wire leaves the coil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hook {
    /// The wire is cut off.
    None,
    /// A straight leg in the direction of the wire, of this length: for a torsion spring.
    Leg(f64),
    /// A loop beside the axis, in the plane that touches the coil: with the radius of the coil, and through this angle.
    Side(f64),
    /// A loop in a plane through the axis, with its middle on it. The wire turns up in an arc with `bend` as radius of
    /// its middle, goes straight on for `rise`, then through the loop.
    Centre {
        /// In millimetres, at least the diameter of the wire.
        bend: f64,
        /// In millimetres; 0 for none. A loop that comes back to the coil needs about the radius of the coil.
        rise: f64,
        /// Through which angle the loop goes, in radians.
        angle: f64,
    },
}

/// By how many turns the pitch grows from that of the closed turns to that of the active ones.
const PASSAGE: f64 = 0.25;

/// A compression spring that is `length` high altogether, with so many `active` turns and the same ends on both sides.
/// `ground` cuts both ends flat across the axis: there the wire begins with its middle in the ground plane, so half of
/// it is left at the tip.
///
/// Refused: a length that the turns fill or more, and fewer than 0.6 active turns between closed ends.
pub fn compression(
    shapes: &mut Shapes,
    spring: &Spring,
    active: f64,
    length: f64,
    end: SpringEnd,
    ground: bool,
) -> Result<Body> {
    check(spring)?;
    let radius = spring.diameter / 2.0;
    let (dead, low) = match end {
        SpringEnd::Open => (0.0, 0.0),
        SpringEnd::Closed { turns, gap } => {
            if !(turns.is_finite() && turns > 0.0 && gap.is_finite() && gap > SAME) {
                return Err(Error::refused("closed ends need turns, and some air between them"));
            }
            (turns, close_pitch(radius, spring.wire + gap)?)
        }
    };
    let least = if dead > 0.0 { 2.0 * PASSAGE + 0.1 } else { 0.0 };
    if !(active.is_finite() && active > least && active + 2.0 * dead <= super::MOST_TURNS) {
        return Err(Error::refused(format!("a compression spring with {active} active turns")));
    }
    if !(length.is_finite() && length > 0.0) {
        return Err(Error::refused(format!("a spring with the length {length}")));
    }
    // The pitch of the active turns when the middle of the wire climbs so high from end to end
    let pitch = |climb: f64| {
        let passage = if dead > 0.0 { PASSAGE } else { 0.0 };
        (climb - low * (2.0 * dead + passage)) / (active - passage)
    };
    let mut climb = length;
    if !ground {
        // The end of the wire is a disc that leans with the climb
        for _ in 0..50 {
            let steep = if dead > 0.0 { low } else { pitch(climb) };
            climb = length - spring.wire * (steep / (TAU * radius)).atan().cos();
        }
    }
    let pitch = pitch(climb);
    if !(pitch >= low && pitch > 0.0) {
        return Err(Error::refused(format!("the turns of the spring do not fit into a length of {length} mm")));
    }
    let whole = (active + 2.0 * dead) * TAU;
    let first = if ground { 0.0 } else { (length - climb) / 2.0 };
    let way = |angle: f64| {
        let climbed = if dead == 0.0 {
            [pitch * angle / TAU, pitch / TAU]
        } else if angle <= whole / 2.0 {
            rising(angle, dead * TAU, low / TAU, pitch / TAU)
        } else {
            let [rest, speed] = rising(whole - angle, dead * TAU, low / TAU, pitch / TAU);
            [climb - rest, speed]
        };
        [radius, first + climbed[0], 0.0, climbed[1]]
    };
    let body = wound(shapes, spring, &way, whole, [Hook::None; 2])?;
    if !ground {
        return Ok(body);
    }
    let out = radius + spring.wire;
    let at = |height: f64| End { centre: spring.axis.point(Vec3::Z * height), radius: out };
    let between = cone(shapes, at(0.0), at(length))?;
    body::intersect(shapes, &body, &between)
}

/// Height and climb after an angle, when the closed turns end at `dead`. Up to the middle of the spring.
fn rising(angle: f64, dead: f64, low: f64, high: f64) -> [f64; 2] {
    let passage = PASSAGE * TAU;
    let t = (angle - dead) / passage;
    let (share, sum) = if t <= 0.0 {
        (0.0, 0.0)
    } else if t < 1.0 {
        (t * t * t * (t * (6.0 * t - 15.0) + 10.0), t * t * t * t * (t * (t - 3.0) + 2.5))
    } else {
        (1.0, t - 0.5)
    };
    [low * angle + (high - low) * sum * passage, low + (high - low) * share]
}

/// A tension spring: `turns` that lie on each other with `gap` millimetres of air between them, and a hook at the lower
/// and the upper end. A solid cannot touch itself, so the gap is above 0. The same function makes a torsion spring, with
/// two legs.
pub fn tension(shapes: &mut Shapes, spring: &Spring, turns: f64, gap: f64, hooks: [Hook; 2]) -> Result<Body> {
    check(spring)?;
    if !(turns.is_finite() && turns > 0.0 && turns <= super::MOST_TURNS && gap.is_finite() && gap > SAME) {
        return Err(Error::refused("a tension spring needs turns, and some air between them"));
    }
    for hook in hooks {
        let numbers = match hook {
            Hook::None => [0.0; 3],
            Hook::Leg(length) => [length, 0.0, 0.0],
            Hook::Side(angle) => [angle, 0.0, 0.0],
            Hook::Centre { bend, rise, angle } => [bend, rise, angle],
        };
        sized("a hook of a spring", &numbers)?;
    }
    let radius = spring.diameter / 2.0;
    let climb = close_pitch(radius, spring.wire + gap)? / TAU;
    let way = |angle: f64| [radius, climb * angle, 0.0, climb];
    wound(shapes, spring, &way, turns * TAU, hooks)
}

fn check(spring: &Spring) -> Result<()> {
    sound_place("a spring", &spring.axis)?;
    let Spring { wire, diameter, .. } = *spring;
    if !(wire > SAME && wire.is_finite() && diameter.is_finite() && diameter > wire * (1.0 + 1e-6)) {
        return Err(Error::refused(format!("a spring of {diameter} mm with a wire of {wire} mm")));
    }
    Ok(())
}

/// The pitch with which the middles of two turns are `apart` from each other, at their nearest places.
fn close_pitch(radius: f64, apart: f64) -> Result<f64> {
    // The square of the distance from a point to the turn above it, `angle` before the place straight above
    let nearest = |pitch: f64| {
        let climb = pitch / TAU;
        let mut angle = 0.0;
        for _ in 0..60 {
            // Where the distance does not change any more: r^2 sin(a) = c (p - c a)
            angle = (climb * (pitch - climb * angle) / (radius * radius)).min(1.0).asin();
        }
        let up: f64 = pitch - climb * angle;
        (2.0 * radius * (angle / 2.0).sin()).hypot(up)
    };
    let too_steep = || Error::refused("the wire is too thick for closed turns with this diameter");
    let (low, high) = (apart, apart * 2.0);
    if nearest(high) < apart {
        return Err(too_steep());
    }
    let (mut low, mut high) = (low, high);
    for _ in 0..200 {
        let middle = (low + high) / 2.0;
        if nearest(middle) < apart { low = middle } else { high = middle }
    }
    Ok(high)
}

/// The body of round wire along a way around the axis, with hooks at both ends.
fn wound(shapes: &mut Shapes, spring: &Spring, way: &Way, whole: f64, hooks: [Hook; 2]) -> Result<Body> {
    let border = wire(Wire::Round(spring.wire), super::Beside::On)?;
    let place = |angle: f64| stand(way, Across::Wire, spring.left, angle);
    room::check(&border, &place, spring.left, [0.0, whole])?;
    let outline = Outline::new(&Frame::WORLD, &[border], true)?;
    let middle = helix::wound(&spring.axis, 0.0, whole, spring.wire, &place)?;
    let mut rides: Vec<Ride> = Vec::new();
    // Walked away from the coil, then turned around
    for ride in hooked(spring, &middle.at(0.0), -1.0, hooks[0])? {
        rides.insert(0, ride.reversed()?);
    }
    let last = middle.at(1.0);
    rides.push(middle);
    rides.extend(hooked(spring, &last, 1.0, hooks[1])?);
    rides[0].smooth = false;
    ridden(shapes, &outline, &rides, false, true)
}

/// The rides of a hook that leaves the coil from a plane of the wire, `up` or down along the axis.
fn hooked(spring: &Spring, from: &Matrix, up: f64, hook: Hook) -> Result<Vec<Ride>> {
    let (axis, radius) = (spring.axis, spring.diameter / 2.0);
    let up = axis.z * up;
    // Planes look against the way of the wire or along it; the way goes up at the upper end and down at the lower one
    let ahead = if from.z.dot(up) > 0.0 { from.z } else { -from.z };
    let side = ahead.cross(up).unit().ok_or_else(|| Error::refused("the wire climbs straight up"))?;
    let inwards = side.cross(ahead);
    let steep = ahead.dot(up).asin();
    let bent = |middle: Vec3, turns: Vec3, angle: f64, start: Matrix| -> Result<Ride> {
        let frame = Frame::new(middle, turns, start.origin - middle);
        Ok(Ride::turn(&frame.ok_or_else(|| Error::broken("a hook without an axis"))?, angle, start))
    };
    // Its middle may come back to the end of the coil only as far as a wire and a tenth
    let free = |height: f64| {
        if height < 1.1 * spring.wire {
            return Err(Error::refused("the hook comes back to the coil: it needs a smaller angle or more rise"));
        }
        Ok(())
    };
    let right = |angle: f64| {
        if !(angle.is_finite() && angle > 1e-3 && angle < TAU - 1e-3) {
            return Err(Error::refused(format!("a hook that goes through {} degrees", angle.to_degrees())));
        }
        Ok(())
    };
    match hook {
        Hook::None => Ok(Vec::new()),
        Hook::Leg(length) => {
            if !(length.is_finite() && length > SAME) {
                return Err(Error::refused(format!("a leg with the length {length}")));
            }
            Ok(vec![Ride::push(ahead * length, *from)])
        }
        Hook::Side(angle) => {
            right(angle)?;
            if angle > FRAC_PI_2 {
                free(radius * (ahead.dot(up) * angle.sin() + inwards.dot(up) * (1.0 - angle.cos())))?;
            }
            Ok(vec![bent(from.origin + inwards * radius, side, angle, *from)?])
        }
        Hook::Centre { bend, rise, angle } => {
            right(angle)?;
            if !(bend.is_finite() && bend >= spring.wire && rise.is_finite() && rise >= 0.0) {
                return Err(Error::refused(format!("a hook with a bend of {bend} mm and a rise of {rise} mm")));
            }
            let mut rides = vec![bent(from.origin + inwards * bend, side, FRAC_PI_2 - steep, *from)?];
            if rise > SAME {
                rides.push(Ride::push(up * rise, rides[0].at(1.0)));
            }
            let start = rides[rides.len() - 1].at(1.0);
            let middle = axis.origin + axis.z * (start.origin - axis.origin).dot(axis.z);
            let height = (start.origin - from.origin).dot(up);
            let round = (middle - start.origin).length();
            let lowest = if angle > 1.5 * std::f64::consts::PI { -1.0 } else { angle.sin().min(0.0) };
            free(height + round * lowest)?;
            // From the way up over to the axis
            let turns = up.cross(middle - start.origin);
            // A loop of nearly a whole turn would run into its own beginning
            if angle > std::f64::consts::PI && 2.0 * round * ((TAU - angle) / 2.0).sin() < 1.1 * spring.wire {
                return Err(Error::refused("the hook comes back to its own beginning"));
            }
            rides.push(bent(middle, turns, angle, start)?);
            Ok(rides)
        }
    }
}
