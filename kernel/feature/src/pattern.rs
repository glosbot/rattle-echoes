// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patterns: where copies go, and what they do to a body.
//!
//! Every arrangement is a list of matrices, the original first with the identity: `rows`, `grid`, `circle`,
//! `circle_level`, `screw`, `along` a path, `onto_points`. `combined`, `without` and `varied` change such a list. Then `copies`
//! gives the bodies, `joined` makes one of them, `repeated` does steps again on a body, and `repeated_faces` finds out
//! by itself which step has made some faces.

mod area;
mod caps;
mod copies;
mod faces;
mod features;
mod mixed;
mod path;
mod places;
mod reach;

pub use area::{hexagonal, random, square};
pub use copies::{copies, joined, mirrored};
pub use faces::{Feature, feature_of, repeated_faces};
pub use features::{Operation, Step, repeated};
pub use path::{Along, Distance, along};
pub use places::{Change, circle_level, combined, grid, onto_frames, onto_points, screw, varied, without};

use crate::checks::finite;
use crate::{Axis, turn};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;

/// The most places in one list, as in a sketch: a wrong number would fill the memory.
const MOST: usize = 100_000;

/// Copies in a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// Along the row, of any length but 0.
    pub direction: Vec3,
    /// How many there are together with the original, at least 1. A pattern has 100,000 copies at most.
    pub count: u32,
    /// From one copy to the next, in millimetres. A negative one goes against `direction`; 0 is refused when there is
    /// more than the original.
    pub spacing: f64,
    /// Puts the original in the middle instead of at the beginning. An even `count` has no middle one: then one copy more
    /// lies on the side to which `direction` and `spacing` lead. That is chosen, and not compared with Fusion.
    pub symmetric: bool,
}

impl Row {
    /// A row whose first and last copy are `total` millimetres apart. Refused for a single one, which has no length.
    pub fn over(direction: Vec3, count: u32, total: f64, symmetric: bool) -> Result<Row> {
        if count < 2 {
            return Err(Error::argument("a row with a total length needs at least two copies"));
        }
        Ok(Row { direction, count, spacing: total / (count - 1) as f64, symmetric })
    }

    /// How far each copy is from the original, from one end of the row to the other.
    fn steps(&self) -> Result<Vec<Vec3>> {
        let direction = self.direction.unit().filter(|_| self.spacing.is_finite());
        let direction = direction.ok_or_else(|| Error::argument("a pattern needs a direction and a distance"))?;
        let steps = steps(self.count, self.symmetric)?;
        if self.count > 1 && self.spacing == 0.0 {
            return Err(same_place());
        }
        let steps: Vec<Vec3> = steps.map(|k| direction * (self.spacing * k as f64)).collect();
        if !steps.iter().all(|step| finite(*step)) {
            let spacing = self.spacing;
            return Err(Error::argument(format!("a pattern with the spacing {spacing} goes beyond all numbers")));
        }
        Ok(steps)
    }
}

/// Where the copies of a pattern go, the original first with the identity. Of two rows, the second one is walked
/// first: all copies along it follow each other. `moved` puts a body there.
pub fn rows(first: &Row, second: Option<&Row>) -> Result<Vec<Matrix>> {
    match second {
        Some(second) => grid(&[*first, *second]),
        None => grid(&[*first]),
    }
}

/// The same around an axis, for `count` copies with the original. `total` is the angle over all of them in radians, up
/// to one turn in either direction: a full turn is shared evenly, a smaller one has a copy at its end. `symmetric` puts
/// the original in the middle of a smaller one; of an even number one more lies on the side to which `total` leads.
pub fn circle(axis: &Axis, count: u32, total: f64, symmetric: bool) -> Result<Vec<Matrix>> {
    let full = (total.abs() - TAU).abs() < 1e-9;
    if !(finite(axis.origin) && total.is_finite() && (full || total.abs() < TAU)) {
        return Err(Error::argument("a pattern around an axis needs an angle up to one turn"));
    }
    if count > 1 && total == 0.0 {
        return Err(same_place());
    }
    // Around a full turn both ways give the same places.
    let steps = steps(count, symmetric && !full)?;
    let share = if full { count } else { (count - 1).max(1) } as f64;
    original_first(steps.map(|k| turn(axis, total * k as f64 / share)).collect::<Result<Vec<_>>>()?)
}

fn steps(count: u32, symmetric: bool) -> Result<impl Iterator<Item = i64>> {
    if count == 0 {
        return Err(Error::argument("a pattern counts at least the original"));
    }
    not_too_many(count as usize)?;
    // Of an even number, one more lies ahead of the original than behind it.
    let before = if symmetric { (count as i64 - 1) / 2 } else { 0 };
    Ok(-before..count as i64 - before)
}

/// Refuses a pattern of more copies than `MOST`.
fn not_too_many(count: usize) -> Result<()> {
    if count > MOST {
        return Err(Error::limit(format!("a pattern of {count} copies; {MOST} are the most")));
    }
    Ok(())
}

fn same_place() -> Error {
    Error::refused("the copies of a pattern would all lie in the same place")
}

fn original_first(mut all: Vec<Matrix>) -> Result<Vec<Matrix>> {
    let own = all.iter().position(|matrix| *matrix == Matrix::IDENTITY);
    all[..=own.ok_or_else(|| Error::argument("a pattern too far away for its numbers"))?].rotate_right(1);
    Ok(all)
}
