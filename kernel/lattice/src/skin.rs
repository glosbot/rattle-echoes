// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Skins that repeat in space: gyroid, primitive and diamond, as walls or as one of the halves of space beside them.

use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// A smooth surface that repeats along x, y and z and divides space into two halves which hang together, each in itself.
/// X, Y and Z are whole turns for each cell. The functions come near the minimal surfaces of A. Schoen, "Infinite Periodic
/// Minimal Surfaces without Self-Intersections", 1970, and of H. A. Schwarz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    /// sin X cos Y + sin Y cos Z + sin Z cos X. Without a straight line and without a mirror: the usual filling.
    Gyroid,
    /// cos X + cos Y + cos Z. Round rooms with a tunnel to each of their six neighbours.
    Primitive,
    /// cos X cos Y cos Z - sin X sin Y sin Z. Tunnels that meet in fours, as the bonds in a diamond.
    Diamond,
}

/// What of a skin is material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wall {
    /// A wall of this thickness in millimetres, with the surface in its middle.
    Thick(f64),
    /// The half of space where the function of the skin is below 0.
    Below,
    /// The half where it is above 0.
    Above,
}

/// No skin grows faster than this, for each radian of a turn: the length of its slope is nowhere more than the root of 3.
const STEEPEST: f64 = 1.7321;
/// So many times a point of the wall looks for its foot on the surface. Each time the error shrinks by the square of the
/// distance as a part of the radius in which the surface bends.
const LOOKS: usize = 5;

impl Skin {
    /// The value of the function at a place given in turns, in radians, and how fast it grows along each of them.
    fn at(self, turns: Vec3) -> (f64, Vec3) {
        let ((sx, cx), (sy, cy), (sz, cz)) = (turns.x.sin_cos(), turns.y.sin_cos(), turns.z.sin_cos());
        match self {
            Skin::Gyroid => {
                (sx * cy + sy * cz + sz * cx, Vec3::new(cx * cy - sz * sx, cy * cz - sx * sy, cz * cx - sy * sz))
            }
            Skin::Primitive => (cx + cy + cz, Vec3::new(-sx, -sy, -sz)),
            Skin::Diamond => (
                cx * cy * cz - sx * sy * sz,
                Vec3::new(-sx * cy * cz - cx * sy * sz, -cx * sy * cz - sx * cy * sz, -cx * cy * sz - sx * sy * cz),
            ),
        }
    }
}

/// How far a place is from the surface, by its foot there: below 0 on the side where the function is. Right near the
/// surface; farther away the sign is right and the number grows with the distance, up to about a quarter of a cell.
///
/// `value` gives the function and its slope for each millimetre; `turn` is the number of radians for each millimetre where
/// the turns are quickest.
fn distance(p: Vec3, value: impl Fn(Vec3) -> (f64, Vec3), turn: f64, looks: usize) -> f64 {
    // The slope is 0 at some places, but never on the surface: the second part keeps the quotient finite there.
    let part = |(value, slope): (f64, Vec3)| {
        let long = (slope.dot(slope) + (0.6 * turn * value).powi(2)).sqrt();
        (value / long, slope * (1.0 / long))
    };
    let first = value(p);
    let (mut far, mut normal) = part(first);
    if looks == 0 {
        return far;
    }
    let mut foot = p - normal * far;
    for _ in 0..looks {
        // The plane that touches the surface near the foot: the distance to it, and its foot
        let (off, now) = part(value(foot));
        normal = now;
        far = normal.dot(p - foot) + off;
        foot = p - normal * far;
    }
    // Far from the surface the search can end anywhere. But the surface is nowhere nearer than the slope allows.
    let least = first.0.abs() / (STEEPEST * turn);
    far.abs().max(least).copysign(first.0)
}

fn wall_of(wall: Wall, distance: impl Fn(usize) -> f64) -> f64 {
    match wall {
        Wall::Thick(thickness) => distance(LOOKS).abs() - thickness / 2.0,
        Wall::Below => distance(0),
        Wall::Above => -distance(0),
    }
}

/// A skin with cells of this size, in millimetres along x, y and z, as a function for [`mesh`](crate::mesh()) and
/// [`fill`](crate::fill()): below 0 in the material. One corner of a cell is the origin.
///
/// A wall is as thick as asked for, measured at right angles to the surface: right to a thousandth of the thickness as long
/// as it is at most a tenth of the smallest side of a cell, and to a hundredth up to a fifth. A thicker one is refused:
/// it would soon close the tunnels, which `Below` and `Above` describe better.
///
/// `Argument` for a cell without a size, and a wall that is none.
pub fn skin(kind: Skin, cell: Vec3, wall: Wall) -> Result<impl Fn(Vec3) -> f64 + Sync + Copy> {
    let least = cell.x.min(cell.y).min(cell.z);
    if !(cell.is_finite() && least > 0.0) {
        return Err(Error::argument("a skin: its cells have to be larger than 0 along x, y and z"));
    }
    if let Wall::Thick(thickness) = wall
        && !(thickness > 0.0 && thickness <= 0.2 * least)
    {
        return Err(Error::argument(format!(
            "a skin with a wall of {thickness} mm: it has to be above 0 and at most a fifth of the cell of {least} mm"
        )));
    }
    let turns = Vec3::new(TAU / cell.x, TAU / cell.y, TAU / cell.z);
    let each = |a: Vec3, b: Vec3| Vec3::new(a.x * b.x, a.y * b.y, a.z * b.z);
    let value = move |p: Vec3| {
        let (value, slope) = kind.at(each(p, turns));
        (value, each(slope, turns))
    };
    let turn = TAU / least;
    Ok(move |p: Vec3| wall_of(wall, |looks| distance(p, value, turn, looks)))
}

/// A skin that changes from place to place. `cells` tells how many cells lie between the origin and a place, along each of
/// the three directions of the skin: `|p| p * (1.0 / 8.0)` are even cells of 8 mm, and cells that wrap around an axis or
/// grow outwards are as short to write. It has to be continuous, but for steps by whole cells, as where an angle starts
/// again. `wall` is asked at each place, too.
///
/// It takes some twenty times as long as [`skin`], because the slope is measured. A thickness is right as long as the cells
/// change little over it. A wall or a cell that is no number gives a value that is none, which `mesh` refuses.
pub fn skin_by(
    kind: Skin,
    cells: impl Fn(Vec3) -> Vec3 + Sync,
    wall: impl Fn(Vec3) -> Wall + Sync,
) -> impl Fn(Vec3) -> f64 + Sync {
    move |p: Vec3| {
        // A short way beside a place, but long enough for the digits that it has
        let step = 1e-5 * (1.0 + p.length()).sqrt();
        let slopes = |p: Vec3| {
            let along = |axis: Vec3| {
                let way = cells(p + axis * step) - cells(p - axis * step);
                // Over the seam of an angle whole cells are left out.
                let short = |way: f64| (way - way.round()) * (TAU / 2.0 / step);
                Vec3::new(short(way.x), short(way.y), short(way.z))
            };
            [along(Vec3::X), along(Vec3::Y), along(Vec3::Z)]
        };
        let own = slopes(p);
        let turn = own.iter().map(|way| way.dot(*way)).sum::<f64>().sqrt();
        let value = |q: Vec3| {
            let (value, slope) = kind.at(cells(q) * TAU);
            let [x, y, z] = slopes(q).map(|way| way.dot(slope));
            (value, Vec3::new(x, y, z))
        };
        match wall(p) {
            Wall::Thick(thickness) if !(thickness >= 0.0) => f64::NAN,
            wall => wall_of(wall, |looks| distance(p, value, turn, looks.min(3))),
        }
    }
}
