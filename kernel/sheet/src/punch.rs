// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Tools of a punching machine: holes of common shapes, one by one and in rows.

use crate::flat::{Axes, NEAR, circle, line, polygon, up};
use crate::part::Sheet;
use area2d::Border;
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The most holes of one call.
const MOST: usize = 100_000;

/// The shape of a hole. Sizes are in millimetres; the first one runs along the direction of the tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Punch {
    /// A round hole.
    Round {
        /// Its radius.
        radius: f64,
    },
    /// A hole with two round ends.
    Slot {
        /// From end to end.
        length: f64,
        /// Across, twice the radius of the ends.
        width: f64,
    },
    /// A rectangle, sharp or with round corners.
    Rectangle {
        /// Along the tool.
        length: f64,
        /// Across it.
        width: f64,
        /// Radius of the corners, 0 for sharp ones.
        corner: f64,
    },
    /// An even polygon. One of its sides lies square to the direction of the tool.
    Regular {
        /// How many sides, at least 3.
        sides: u32,
        /// From the middle to each side.
        radius: f64,
    },
    /// A round hole with one flat side, against turning. The flat side lies square to the direction of the tool.
    Flattened {
        /// Radius of the round part.
        radius: f64,
        /// From the middle to the flat side.
        flat: f64,
    },
}

impl Punch {
    /// The border of the hole at a place of the flat pattern, for [`Sheet::cut`]. `along` is the direction of the tool.
    pub fn outline(&self, at: Vec2, along: Vec2) -> Result<Border> {
        let axes = Axes::new(at, along)?;
        let sound = |sizes: &[f64]| {
            let fits = sizes.iter().all(|size| *size > NEAR && *size < 1e6);
            if fits { Ok(()) } else { Err(Error::refused("a punch needs sizes above 0")) }
        };
        match *self {
            Punch::Round { radius } => {
                sound(&[radius])?;
                Ok(circle(at, radius))
            }
            Punch::Slot { length, width } => {
                sound(&[length, width])?;
                if length <= width + NEAR {
                    return Err(Error::refused("a slot is longer than it is wide"));
                }
                rounded(&axes, length, width, width / 2.0)
            }
            Punch::Rectangle { length, width, corner } => {
                sound(&[length, width])?;
                if corner == 0.0 {
                    return axes.rectangle([-length / 2.0, length / 2.0], [-width / 2.0, width / 2.0]);
                }
                sound(&[corner])?;
                if 2.0 * corner > length.min(width) + NEAR {
                    return Err(Error::refused("the round corners of a punch meet each other"));
                }
                rounded(&axes, length, width, corner)
            }
            Punch::Regular { sides, radius } => {
                sound(&[radius])?;
                if !(3..=1000).contains(&sides) {
                    return Err(Error::refused("an even polygon has 3 to 1000 sides"));
                }
                let half = PI / f64::from(sides);
                let corner = |i: u32| {
                    let (sin, cos) = (half * f64::from(2 * i + 1)).sin_cos();
                    axes.point(radius / half.cos() * cos, radius / half.cos() * sin)
                };
                polygon(&(0..sides).map(corner).collect::<Vec<_>>())
            }
            Punch::Flattened { radius, flat } => {
                sound(&[radius])?;
                if !(flat.abs() < radius - NEAR) {
                    return Err(Error::refused("the flat side does not cut the round one"));
                }
                let from = (flat / radius).acos();
                let arc = arc(&axes, Vec2::ZERO, radius, from, TAU - from);
                let back = line(arc.end_point(), arc.start_point())?;
                Ok(vec![(0, arc), (0, back)])
            }
        }
    }
}

/// An arc around a place given in the axes, counter-clockwise, its angles counted from their direction.
fn arc(axes: &Axes, middle: Vec2, radius: f64, from: f64, to: f64) -> Segment {
    let x = up(axes.along);
    let frame = Frame { origin: up(axes.point(middle.x, middle.y)), x, y: Vec3::Z.cross(x), z: Vec3::Z };
    Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }
}

/// A rectangle with round corners. Sides without a length are left out.
fn rounded(axes: &Axes, length: f64, width: f64, corner: f64) -> Result<Border> {
    let (x, y) = ((length / 2.0 - corner).max(0.0), (width / 2.0 - corner).max(0.0));
    let turns = [(x, y), (-x, y), (-x, -y), (x, -y)];
    let quarter = |(i, (x, y)): (usize, &(f64, f64))| {
        let from = FRAC_PI_2 * i as f64;
        arc(axes, Vec2::new(*x, *y), corner, from, from + FRAC_PI_2)
    };
    let arcs: Vec<Segment> = turns.iter().enumerate().map(quarter).collect();
    let mut border = Vec::new();
    for (i, arc) in arcs.iter().enumerate() {
        let (from, to) = (arc.end_point(), arcs[(i + 1) % 4].start_point());
        border.push((0, arc.clone()));
        if (to - from).length() > NEAR {
            border.push((0, line(from, to)?));
        }
    }
    Ok(border)
}

/// Places in rows, for holes: `counts` along the direction and to its left, `steps` between them in millimetres. With
/// `shifted` every other row is moved on by half a step, as in a perforated plate.
pub fn rows(at: Vec2, along: Vec2, steps: [f64; 2], counts: [usize; 2], shifted: bool) -> Result<Vec<Vec2>> {
    let axes = Axes::new(at, along)?;
    if !steps.iter().all(|step| step.is_finite()) || counts[0].saturating_mul(counts[1]) > MOST {
        return Err(Error::refused(format!("rows of holes need finite steps and at most {MOST} places")));
    }
    // With no holes in a row there may be any number of rows: none of them is walked through
    if counts.contains(&0) {
        return Ok(Vec::new());
    }
    let place = |row: usize, i: usize| {
        let by = if shifted && row % 2 == 1 { 0.5 } else { 0.0 };
        axes.point((i as f64 + by) * steps[0], row as f64 * steps[1])
    };
    Ok((0..counts[1]).flat_map(|row| (0..counts[0]).map(move |i| place(row, i))).collect())
}

impl Sheet {
    /// The sheet with the same hole punched at many places of its flat pattern. `along` is the direction of the tool.
    ///
    /// Refused: what [`Sheet::cut`] refuses, and a hole that lies wholly beside the sheet.
    pub fn punch(&self, punch: &Punch, places: &[Vec2], along: Vec2) -> Result<Sheet> {
        let mut loops = Vec::with_capacity(places.len());
        for place in places {
            let border = punch.outline(*place, along)?;
            let misses = |areas: &Vec<Vec<Border>>| {
                Ok::<_, Error>(crate::flat::both(areas, std::slice::from_ref(&border))?.is_empty())
            };
            let mut hit = self.part_at(*place).is_ok();
            for (_, areas) in self.parts() {
                hit = hit || !misses(areas)?;
            }
            if !hit {
                return Err(Error::refused(format!("a hole at ({}, {}) lies beside the sheet", place.x, place.y)));
            }
            loops.push(border);
        }
        self.cut(&loops)
    }
}
