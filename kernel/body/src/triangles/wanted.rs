// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What somebody wants of the triangles, and how long a step may be for it.

use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The smallest distance that can be asked for, in millimetres. Below it rounding decides.
const LEAST: f64 = 1e-6;
/// No step on a round line turns by more than this, whatever is allowed: a third of a turn.
const WIDEST: f64 = TAU / 3.0;
/// No angle between two steps is allowed to be wider than this, a sixth of a turn, but where `steps` asks for fewer steps:
/// with three or four steps around a bore the net beside it would fold.
const OPEN: f64 = TAU / 6.0;

/// How the triangles lie on a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    /// As few as the limits allow: long ones where the face is straight. For a printer or a machine.
    Few,
    /// All sides about equally long and all angles near 60 degrees, for the calculation of strength. A side is at most
    /// `growth` times as long as its neighbours, so the triangles become smaller step by step towards small features.
    Even {
        /// From 1.05 to 4; 1.3 is usual.
        growth: f64,
    },
    /// Four-sided pieces wherever they fit, with the sizes of `Even`. A few triangles remain between them.
    Quads {
        /// As in `Even`.
        growth: f64,
    },
}

/// In how many steps a whole circle is divided, in place of a distance and an angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Steps {
    /// Always this many, at least 3. OpenSCAD calls it `$fn`.
    Count(u32),
    /// Steps of this angle, in radians, but none shorter than this length, in millimetres, and at least five.
    /// OpenSCAD calls them `$fa` and `$fs`; without a word it takes 12 degrees and 2 mm.
    Fragments {
        /// `$fa`, in radians.
        angle: f64,
        /// `$fs`, in millimetres along the circle.
        length: f64,
    },
}

/// Where the sides are to be shorter than elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finer {
    /// The place.
    pub at: Where,
    /// The longest side there, in millimetres.
    pub longest: f64,
}

/// A part of a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    /// A face with all of its borders, by its number in the topology.
    Face(u32),
    /// An edge, by its number in the topology.
    Edge(u32),
    /// All that lies in a ball.
    Ball {
        /// Its middle.
        centre: Vec3,
        /// In millimetres.
        radius: f64,
    },
}

/// How fine the triangles have to be. Every limit holds, so the narrowest decides; only `smallest` goes before the
/// others.
///
/// ```
/// use body::triangles::{Fineness, Pattern};
/// // For a printer: 0.01 mm beside the shape, and 5 degrees between two pieces of a circle
/// let print = Fineness { distance: 0.01, angle: 5f64.to_radians(), ..Fineness::default() };
/// // For the calculation of strength: even triangles with sides of 2 mm
/// let strength = Fineness { longest: 2.0, pattern: Pattern::Even { growth: 1.3 }, ..print };
/// assert_eq!(strength.distance, 0.01);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Fineness {
    /// How far a triangle may lie from the exact surface, and a side from its exact edge, in millimetres.
    pub distance: f64,
    /// The largest angle between two neighbouring pieces of an edge, and between the normals of the exact surface at the
    /// two ends of a side, in radians. More than 60 degrees count as 60, but for `steps`.
    pub angle: f64,
    /// Another distance and angle for what lies inside of the faces.
    pub inside: Option<[f64; 2]>,
    /// No side is longer, in millimetres.
    pub longest: f64,
    /// Nothing is divided into sides shorter than this, in millimetres, even if a distance or an angle asks for it.
    /// `Found` then tells what was reached. An edge of the body that is shorter stays, of course.
    pub smallest: f64,
    /// The longest side of a triangle divided by its height above it, at most. 1.15 is a triangle with equal sides.
    /// Triangles are divided until it holds, as far as `smallest` and the borders of the body allow.
    pub ratio: f64,
    /// Circles in so many steps. Then `distance` and `angle` count only on what is not a circle.
    pub steps: Option<Steps>,
    /// How the triangles lie.
    pub pattern: Pattern,
    /// Places with shorter sides.
    pub finer: Vec<Finer>,
    /// On how many processors at once; 0 for all of them. The result is the same, bit for bit.
    pub threads: usize,
}

impl Default for Fineness {
    /// 0.1 mm and 20 degrees, few triangles.
    fn default() -> Fineness {
        Fineness {
            distance: 0.1,
            angle: PI / 9.0,
            inside: None,
            longest: f64::INFINITY,
            smallest: 0.0,
            ratio: f64::INFINITY,
            steps: None,
            pattern: Pattern::Few,
            finer: Vec::new(),
            threads: 0,
        }
    }
}

impl Fineness {
    /// Within a distance alone.
    pub fn within(distance: f64) -> Fineness {
        Fineness { distance, angle: PI, ..Fineness::default() }
    }

    /// Within a part of the size of a body: `part` times the longest side of its box, for a picture for example. 0.001
    /// is usual there.
    pub fn of_size(part: f64, low: Vec3, high: Vec3) -> Fineness {
        let size = high - low;
        Fineness { distance: part * size.x.max(size.y).max(size.z), ..Fineness::default() }
    }

    /// Circles in so many steps.
    pub fn steps(steps: Steps) -> Fineness {
        Fineness { steps: Some(steps), ..Fineness::default() }
    }

    /// Refuses limits that say nothing, and names the first of them.
    pub(super) fn check(&self, faces: usize, edges: usize) -> Result<()> {
        let refuse = |what: String| Err(Error::refused(what));
        let inside = self.inside.unwrap_or([self.distance, self.angle]);
        for distance in [self.distance, inside[0]] {
            if !(distance >= LEAST) {
                return refuse(format!("triangles within {distance} mm; it must be {LEAST} mm or more"));
            }
        }
        for angle in [self.angle, inside[1]] {
            if !(angle >= 1e-4) {
                return refuse(format!("an angle of {angle} between two steps; it must be 0.0001 or more"));
            }
        }
        if !(self.longest >= LEAST) {
            return refuse(format!("sides of at most {} mm; it must be {LEAST} mm or more", self.longest));
        }
        if !(self.smallest >= 0.0 && self.smallest.is_finite()) {
            return refuse(format!("a smallest side of {} mm", self.smallest));
        }
        if self.smallest * 2.0 > self.longest {
            return refuse(format!(
                "sides of at least {} and at most {} mm; the longest must be twice the smallest or more",
                self.smallest, self.longest
            ));
        }
        if !(self.ratio >= 2.0) {
            return refuse(format!("a ratio of {} between length and height; it must be 2 or more", self.ratio));
        }
        match self.steps {
            Some(Steps::Count(count)) if !(3..=1_000_000).contains(&count) => {
                return refuse(format!("a circle in {count} steps; it must be 3 to 1000000"));
            }
            Some(Steps::Fragments { angle, length }) if !(angle >= 1e-4 && length >= LEAST) => {
                return refuse(format!("steps of {angle} and {length} mm; they must be 0.0001 and {LEAST} mm or more"));
            }
            _ => {}
        }
        if let Pattern::Even { growth } | Pattern::Quads { growth } = self.pattern
            && !(1.05..=4.0).contains(&growth)
        {
            return refuse(format!("neighbours {growth} times as long; it must be from 1.05 to 4"));
        }
        for finer in &self.finer {
            if !(finer.longest >= LEAST && finer.longest >= self.smallest) {
                return refuse(format!("sides of at most {} mm at a place", finer.longest));
            }
            match finer.at {
                Where::Face(face) if face as usize >= faces => return refuse(format!("the body has no face {face}")),
                Where::Edge(edge) if edge as usize >= edges => return refuse(format!("the body has no edge {edge}")),
                Where::Ball { centre, radius } if !(centre.is_finite() && radius > 0.0 && radius.is_finite()) => {
                    return refuse(format!("a ball of radius {radius} mm"));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// How much longer a side may be than one a millimetre away: 0 where nothing is said about neighbours.
    pub(super) fn slope(&self) -> Option<f64> {
        match self.pattern {
            Pattern::Few => None,
            Pattern::Even { growth } | Pattern::Quads { growth } => Some(growth - 1.0),
        }
    }

    /// The same limits with those for the inside of faces.
    pub(super) fn inner(&self) -> Limits {
        let [distance, angle] = self.inside.unwrap_or([self.distance, self.angle]);
        Limits { distance, angle: angle.min(OPEN), longest: self.longest, smallest: self.smallest, steps: self.steps }
    }

    /// The limits for edges.
    pub(super) fn outer(&self) -> Limits {
        let Fineness { distance, angle, longest, smallest, steps, .. } = *self;
        Limits { distance, angle: angle.min(OPEN), longest, smallest, steps }
    }

    /// The longest side that `finer` allows at a place on these faces or this edge.
    pub(super) fn near(&self, p: Vec3, faces: &[u32], edge: Option<u32>) -> f64 {
        let mut least = f64::INFINITY;
        for finer in &self.finer {
            let holds = match finer.at {
                Where::Face(face) => faces.contains(&face),
                Where::Edge(number) => edge == Some(number),
                Where::Ball { centre, radius } => {
                    // Around the ball the sides grow
                    let beyond = (size(p - centre) - radius).max(0.0);
                    least = least.min(finer.longest + beyond * self.slope().unwrap_or(0.5));
                    false
                }
            };
            if holds {
                least = least.min(finer.longest);
            }
        }
        least
    }
}

/// What decides about the length of one step.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limits {
    pub distance: f64,
    pub angle: f64,
    pub longest: f64,
    pub smallest: f64,
    pub steps: Option<Steps>,
}

impl Limits {
    /// Whether dividing a side would make steps shorter than the smallest one. The side has this length, lies so far from
    /// the surface in its middle, and the normals at its ends have this angle. A long side that runs around a surface only
    /// a little counts as the short step that it makes there: a bow of the angle t is t² r / 8 high and t r long.
    pub fn is_short(&self, length: f64, off: f64, turn: f64) -> bool {
        let least = 2.0 * self.smallest;
        self.smallest > 0.0 && (length < least || turn > 1e-6 && 8.0 * off / turn < least)
    }

    /// The largest angle of a step on a line that bends with this radius. `share` is the part of the distance that is
    /// left for it, `circle` whether `steps` counts there.
    pub fn turn(&self, radius: f64, share: f64, circle: bool) -> f64 {
        let radius = radius.abs().max(1e-12);
        if let Some(steps) = self.steps.filter(|_| circle) {
            return TAU / f64::from(count(steps, radius));
        }
        // From the middle of a step to its circle: r (1 - cos(turn / 2)) = 2 r sin²(turn / 4)
        let off = (self.distance * share / (2.0 * radius)).sqrt();
        let by_distance = if off < 1.0 { 4.0 * off.asin() } else { TAU };
        let half = |length: f64| if length < 2.0 * radius { 2.0 * (length / (2.0 * radius)).asin() } else { PI };
        let turn = by_distance.min(self.angle).max(half(self.smallest).min(FRAC_PI_2));
        turn.min(half(self.longest)).min(WIDEST)
    }
}

/// In how many steps a whole circle is divided. For `Fragments` that is the rule of OpenSCAD's handbook.
fn count(steps: Steps, radius: f64) -> u32 {
    match steps {
        Steps::Count(count) => count,
        Steps::Fragments { angle, length } => {
            // 360 degrees in steps of 12 are 30, although the division may say 30.000000000000004
            let whole = |x: f64| (x - 1e-9).ceil().clamp(5.0, 1e6) as u32;
            whole((TAU / angle).min(TAU * radius / length))
        }
    }
}

/// The length of a vector, with the same last digit from every compiler, which `Vec3::length` does not promise.
pub(super) fn size(v: Vec3) -> f64 {
    v.dot(v).sqrt()
}
