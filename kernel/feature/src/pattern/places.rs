// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lists of places: made, put together and changed.

use super::{Row, circle, not_too_many, original_first, steps};
use crate::checks::finite;
use crate::outline::SAME;
use crate::{Axis, scale, turn};
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};

/// `rows` in any number of directions, three for a block of copies. The last row is walked first.
pub fn grid(rows: &[Row]) -> Result<Vec<Matrix>> {
    let mut all = vec![Vec3::ZERO];
    for row in rows {
        let steps = row.steps()?;
        not_too_many(all.len().saturating_mul(steps.len()))?;
        all = all.iter().flat_map(|a| steps.iter().map(move |b| *a + *b)).collect();
    }
    original_first(all.into_iter().map(shift).collect())
}

/// Copies around an axis that keep their direction: `centre`, a point of the original, travels on the circle and takes
/// the copy along without turning it. Count and angle as for `circle`. Refused when `centre` lies on the axis.
pub fn circle_level(axis: &Axis, centre: Vec3, count: u32, total: f64, symmetric: bool) -> Result<Vec<Matrix>> {
    let out = centre - axis.origin;
    if !finite(centre) || (count > 1 && (out - axis.direction * out.dot(axis.direction)).length() <= SAME) {
        return Err(Error::refused("copies that keep their direction need a point beside the axis"));
    }
    let places = circle(axis, count, total, symmetric)?;
    // The original does not move, whatever the rounding says.
    let way = |place: &Matrix| if *place == Matrix::IDENTITY { Vec3::ZERO } else { place.point(centre) - centre };
    Ok(places.iter().map(|place| shift(way(place))).collect())
}

/// Copies on a spiral staircase: each one turned around the axis by `angle` radians more and moved along it by `rise`
/// millimetres more than the one before. Here copies may go around more than once.
pub fn screw(axis: &Axis, count: u32, angle: f64, rise: f64, symmetric: bool) -> Result<Vec<Matrix>> {
    if !rise.is_finite() || !angle.is_finite() {
        return Err(Error::argument("a pattern needs numbers for its angle and its rise"));
    }
    if count > 1 && rise == 0.0 {
        return Err(Error::refused("a staircase needs a rise; around an axis alone go the copies of `circle`"));
    }
    let place = |k: i64| -> Result<Matrix> {
        let turned = turn(axis, angle * k as f64)?;
        Ok(turned.then(&shift(axis.direction * (rise * k as f64))))
    };
    let places: Vec<Matrix> = steps(count, symmetric)?.map(place).collect::<Result<_>>()?;
    if !places.iter().all(|place| finite(place.origin)) {
        return Err(Error::argument(format!("a staircase with the rise {rise} goes beyond all numbers")));
    }
    original_first(places)
}

/// One copy on each point, all in the same direction. `from` is the point of the original; when it is among the points
/// it stands for the original itself. Refused: two points in one place, within 1e-6 mm.
pub fn onto_points(from: Vec3, points: &[Vec3]) -> Result<Vec<Matrix>> {
    if !finite(from) || !points.iter().all(|p| finite(*p)) {
        return Err(Error::argument("a point of a pattern is not a finite number"));
    }
    if let Some([a, _]) = twice(points) {
        return Err(Error::refused(format!("two points of a pattern lie at {} {} {}", a.x, a.y, a.z)));
    }
    let others = points.iter().filter(|p| (**p - from).length() > SAME);
    Ok(std::iter::once(Matrix::IDENTITY).chain(others.map(|p| shift(*p - from))).collect())
}

/// One copy for each frame, turned with it: the copy lies in its frame as the original lies in `from`. Frames have axes
/// of length 1 at right angles. A frame that is `from` itself stands for the original.
pub fn onto_frames(from: &Frame, frames: &[Frame]) -> Result<Vec<Matrix>> {
    let own = Matrix { x: from.x, y: from.y, z: from.z, origin: from.origin };
    // The inverse of a turn has its rows as columns.
    let row = |pick: fn(Vec3) -> f64| Vec3::new(pick(from.x), pick(from.y), pick(from.z));
    let back = Matrix { x: row(|v| v.x), y: row(|v| v.y), z: row(|v| v.z), origin: Vec3::ZERO };
    let back = Matrix { origin: -back.vector(from.origin), ..back };
    let level = |m: &Matrix| finite(m.origin) && m.even_scale().is_some_and(|scale| (scale - 1.0).abs() < 1e-9);
    let mut all = vec![Matrix::IDENTITY];
    for frame in frames {
        let place = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
        if !level(&own) || !level(&place) {
            return Err(Error::argument("a pattern needs right-handed frames with axes of length 1"));
        }
        if frame != from {
            all.push(back.then(&place));
        }
    }
    Ok(all)
}

/// Each copy of the first pattern gets all copies of the second one, those of the original first: a row of circles is
/// `combined(row, circle)`. Copies that fall on each other are refused.
pub fn combined(first: &[Matrix], second: &[Matrix]) -> Result<Vec<Matrix>> {
    not_too_many(first.len().saturating_mul(second.len()))?;
    begins_with_original(first)?;
    begins_with_original(second)?;
    let all: Vec<Matrix> = first.iter().flat_map(|a| second.iter().map(move |b| b.then(a))).collect();
    // The images of three points settle a place; those of one point sort out most pairs.
    let same = |a: &Matrix, b: &Matrix| {
        [Vec3::X, Vec3::Y, Vec3::Z].iter().all(|p| (a.point(*p) - b.point(*p)).length() <= SAME)
    };
    for (i, a) in all.iter().enumerate() {
        if all[..i].iter().any(|b| same(a, b)) {
            return Err(Error::refused(format!("copy {i} of the two patterns together lies on another one")));
        }
    }
    Ok(all)
}

/// The places without some of them, named by their numbers in the list. The original has the number 0 and stays: what
/// is made of the list counts on it. The same number may come twice.
pub fn without(places: &[Matrix], left_out: &[usize]) -> Result<Vec<Matrix>> {
    if let Some(number) = left_out.iter().find(|number| **number >= places.len()) {
        let last = places.len().saturating_sub(1);
        return Err(Error::argument(format!("there is no copy {number} to leave out, the last one is {last}")));
    }
    if left_out.contains(&0) {
        return Err(Error::refused("the original of a pattern cannot be left out"));
    }
    let kept = places.iter().enumerate().filter(|(number, _)| !left_out.contains(number));
    Ok(kept.map(|(_, place)| *place).collect())
}

/// How a copy differs from the one before it in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    /// The point of the original around which it grows and turns, such as the middle of its foot.
    pub centre: Vec3,
    /// What is added to the size: with 0.1 the copies are 1.1, 1.2, 1.3 ... times as large as the original.
    pub growth: f64,
    /// The axis through `centre` around which a copy turns, of length 1.
    pub axis: Vec3,
    /// By how much each copy is turned further, in radians, right-handed around `axis`.
    pub angle: f64,
}

/// The same places for copies whose size or angle changes from one to the next, in the order of the list. Refused when a
/// copy would shrink to nothing.
pub fn varied(places: &[Matrix], change: &Change) -> Result<Vec<Matrix>> {
    let axis = Axis { origin: change.centre, direction: change.axis };
    let own = |(k, place): (usize, &Matrix)| -> Result<Matrix> {
        let size = 1.0 + change.growth * k as f64;
        if size <= 0.0 {
            return Err(Error::refused(format!("copy {k} of a pattern would have {size} times the size")));
        }
        Ok(match k {
            0 => *place,
            _ => scale(change.centre, size)?.then(&turn(&axis, change.angle * k as f64)?).then(place),
        })
    };
    places.iter().enumerate().map(own).collect()
}

pub(super) fn shift(by: Vec3) -> Matrix {
    Matrix { origin: by, ..Matrix::IDENTITY }
}

/// Two points in one place.
fn twice(points: &[Vec3]) -> Option<[Vec3; 2]> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x));
    for (i, a) in sorted.iter().enumerate() {
        let near = sorted[i + 1..].iter().take_while(|b| b.x - a.x <= SAME);
        if let Some(b) = near.into_iter().find(|b| (**b - *a).length() <= SAME) {
            return Some([*a, *b]);
        }
    }
    None
}

/// For lists that come from outside: is the original the first one?
pub(super) fn begins_with_original(places: &[Matrix]) -> Result<()> {
    match places.first() {
        Some(first) if *first == Matrix::IDENTITY => Ok(()),
        Some(_) => Err(Error::argument("the first place of a pattern is that of the original, the identity")),
        None => Err(Error::argument("a pattern counts at least the original")),
    }
}
