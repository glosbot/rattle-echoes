// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a thread is: its size, its shape on both sides, and the limits that a standard gives for it.

use num::{Error, Result};

/// The families of threads for which there is a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// ISO metric, coarse and fine: M10, M10x1.
    Metric,
    /// Unified inch threads: 1/4-20 UNC, 1/4-28 UNF.
    Unified,
    /// Whitworth pipe threads that do not seal in the thread, parallel on both sides: G 1/2.
    Pipe,
    /// Whitworth pipe threads that seal in the thread, outside on a cone of 1:16: R 1/2, inside Rc 1/2 or Rp 1/2.
    TaperedPipe,
    /// ISO metric trapezoidal: Tr 40x7, with two starts Tr 40x14 P7.
    Trapezoid,
    /// ACME, general purpose: 1-5 ACME.
    Acme,
    /// Metric buttress: S 40x7.
    Buttress,
    /// Square, by diameter and pitch.
    Square,
    /// Round threads: Rd 40x1/6.
    Round,
    /// Round threads of glass and plastic bottles and their caps.
    Bottle,
}

/// The side of the pair to which a thread belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// The bolt.
    Outside,
    /// The nut.
    Inside,
}

/// How a ridge or a groove ends, in the plane through the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tip {
    /// Flat, with sharp corners.
    Flat,
    /// Flat, with corners rounded by this radius in millimetres.
    Eased(f64),
    /// One arc with this radius in millimetres that touches both flanks. The flanks alone say where it lies.
    Full(f64),
}

/// One side of a pair. All diameters in millimetres; those of a tapered thread are at its gauge plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The largest diameter: of the ridges of a bolt, of the grooves of a nut.
    pub major: f64,
    /// Where the ridge is as thick as `Size::ridge` says.
    pub pitch: f64,
    /// The smallest diameter: of the grooves of a bolt, of the ridges of a nut.
    pub minor: f64,
    /// The shape at the largest diameter.
    pub at_major: Tip,
    /// The shape at the smallest diameter.
    pub at_minor: Tip,
}

/// A thread as a table holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Size {
    /// The table it is from.
    pub family: Family,
    /// The standards for its shape and its sizes, such as `ISO 68-1, ISO 261, ISO 724`.
    pub standard: &'static str,
    /// As it is written on a drawing, without the class: `M10x1.5`.
    pub name: String,
    /// The nominal diameter, in millimetres.
    pub diameter: f64,
    /// From one ridge to the next, along the axis, in millimetres.
    pub pitch: f64,
    /// How many ridges run beside each other. One turn moves the nut by this many pitches.
    pub starts: u32,
    /// The angles of the flanks, in radians, against the plane across the axis: first the one that looks to the free
    /// end of the bolt, then the one that looks to its head.
    pub flanks: [f64; 2],
    /// How thick the ridge of the bolt is at the pitch diameter, along the axis, in millimetres. Half a pitch for most.
    pub ridge: f64,
    /// By how much the radius grows per millimetre towards the head of the bolt: 1/32 for a cone of 1:16.
    pub taper: f64,
    /// The bolt without tolerance. `None` when the standard has none of this name.
    pub outside: Option<Shape>,
    /// The nut without tolerance.
    pub inside: Option<Shape>,
}

/// What a class allows for the three diameters: the smallest and the largest, in millimetres. `None` where the standard
/// gives no limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Of `Shape::major`.
    pub major: [Option<f64>; 2],
    /// Of `Shape::pitch`.
    pub pitch: [Option<f64>; 2],
    /// Of `Shape::minor`.
    pub minor: [Option<f64>; 2],
}

/// Where within the limits a thread is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// The thickest bolt, the narrowest nut.
    Tight,
    /// Halfway between the limits.
    Middle,
    /// The thinnest bolt, the widest nut.
    Loose,
}

impl Size {
    /// One side without tolerance.
    pub fn shape(&self, side: Side) -> Result<Shape> {
        let shape = match side {
            Side::Outside => self.outside,
            Side::Inside => self.inside,
        };
        shape.ok_or_else(|| {
            Error::refused(format!("{}: the standard has no thread of this name on that side", self.name))
        })
    }

    /// The diameters of a thread made within the limits of a class. The crest and the ground follow the pitch diameter
    /// where no limit holds them. A crest or ground that is one arc between the flanks goes with them.
    pub fn made(&self, side: Side, class: &str, fit: Fit) -> Result<Shape> {
        let (shape, limits) = (self.shape(side)?, self.limits(side, class)?);
        // Bolts are loose when they are small, nuts when they are large
        let share = match (fit, side) {
            (Fit::Middle, _) => 0.5,
            (Fit::Tight, Side::Outside) | (Fit::Loose, Side::Inside) => 1.0,
            (Fit::Loose, Side::Outside) | (Fit::Tight, Side::Inside) => 0.0,
        };
        let within = |limit: [Option<f64>; 2]| match limit {
            [Some(low), Some(high)] => Some(low + (high - low) * share),
            _ => None,
        };
        let pitch = within(limits.pitch).unwrap_or(shape.pitch);
        let moved = pitch - shape.pitch;
        // One limit alone may not be passed
        let free = |basic: f64, limit: [Option<f64>; 2]| {
            let wish = basic + moved;
            within(limit).unwrap_or_else(|| {
                wish.max(limit[0].unwrap_or(f64::NEG_INFINITY)).min(limit[1].unwrap_or(f64::INFINITY))
            })
        };
        Ok(Shape { major: free(shape.major, limits.major), pitch, minor: free(shape.minor, limits.minor), ..shape })
    }

    /// How far one turn moves the nut, in millimetres.
    pub fn lead(&self) -> f64 {
        self.pitch * f64::from(self.starts)
    }
}
