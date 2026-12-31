// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges and corners of the surface: where it folds in a face of a tetrahedron, and where such folds meet inside one.
//!
//! The idea to look for folds on the faces, so that both cells beside a face see the same one, is that of C.-C. Ho,
//! F.-C. Wu, B.-Y. Chen, Y.-Y. Chuang and M. Ouhyoung, "Cubical Marching Squares", 2005, there for cubes.

use super::decide::slope;
use super::grid::{Grid, Node};
use num::{Result, Vec3, solve};

/// A line between two crossings may lie this part of the limit beside the surface before a fold is looked for.
const BESIDE: f64 = 0.3;
/// The smallest angle of a fold, as a tangent: 6 degrees. Less is as well followed by smooth triangles.
const FOLD: f64 = 0.1;
/// So near to the border of a face or a tetrahedron, as a part of it, no point is put: the triangles would be needles.
const RIM: f64 = 0.01;
/// So many times farther than two steps of the search may differ, its result may lie beside the surface.
const ON: f64 = 30.0;
/// So many steps the search for a fold takes at most.
const STEPS: usize = 10;

/// What the search for an edge or a corner has found.
#[derive(Clone, Copy, Debug)]
pub enum Found {
    /// The surface is smooth there, or it could not be followed.
    Nothing,
    /// A point in the face or in the tetrahedron.
    Here(Vec3),
    /// A point beside it, or on its border. The surface crosses one of its sides twice.
    Beside(Vec3),
}

/// The shares of the three corners of a triangle in a point of its plane.
fn shares([a, b, c]: [Vec3; 3], p: Vec3) -> [f64; 3] {
    let normal = (b - a).cross(c - a);
    let square = normal.dot(normal);
    let second = (p - a).cross(c - a).dot(normal) / square;
    let third = (b - a).cross(p - a).dot(normal) / square;
    [1.0 - second - third, second, third]
}

/// Where a function of a number changes its sign, between two numbers with their values, one below 0 and one not.
///
/// The false position with the change that is known as "Illinois", and a halving where that gets on too slowly.
pub fn change(ask: impl Fn(f64) -> Result<f64>, mut low: (f64, f64), mut high: (f64, f64), close: f64) -> Result<f64> {
    let first_in = low.1 < 0.0;
    let mut last = f64::INFINITY;
    for step in 0..80 {
        if high.0 - low.0 <= close || low.1 == 0.0 || high.1 == 0.0 {
            break;
        }
        let straight = low.0 + (high.0 - low.0) * (low.1 / (low.1 - high.1));
        let is_fair = straight > low.0 && straight < high.0 && step % 4 != 3;
        let next = if is_fair { straight } else { (low.0 + high.0) / 2.0 };
        let value = ask(next)?;
        if (value < 0.0) == first_in {
            low = (next, value);
            high.1 /= 2.0;
        } else {
            high = (next, value);
            low.1 /= 2.0;
        }
        if value == 0.0 || (is_fair && (next - last).abs() <= close / 4.0) {
            return Ok(next);
        }
        last = next;
    }
    Ok(if low.1 == 0.0 {
        low.0
    } else if high.1 == 0.0 {
        high.0
    } else {
        (low.0 + high.0) / 2.0
    })
}

/// A smooth piece of the surface as its plane at one point.
#[derive(Clone, Copy)]
struct Piece {
    at: Vec3,
    normal: Vec3,
}

/// A walk on the surface: everywhere, or in the plane at a right angle to `flat`.
struct Walk<'a> {
    grid: &'a Grid<'a>,
    flat: Option<Vec3>,
    size: f64,
}

impl Walk<'_> {
    fn slope(&self, p: Vec3, value: f64) -> Result<Vec3> {
        let slope = slope(self.grid, p, value, 1e-5 * self.size)?;
        Ok(self.flat.map_or(slope, |flat| slope - flat * slope.dot(flat)))
    }

    /// The piece next to a point: the function leads there.
    fn piece(&self, mut p: Vec3) -> Result<Option<Piece>> {
        for _ in 0..4 {
            let value = self.grid.at(p)?;
            let slope = self.slope(p, value)?;
            let square = slope.dot(slope);
            let step = slope * (value / square);
            // Also where the slope is 0 and the step no number
            if !(step.length() < self.size) {
                return Ok(None);
            }
            p = p - step;
            if step.length() <= 1e-6 * self.size {
                return Ok(slope.unit().map(|normal| Piece { at: p, normal }));
            }
        }
        let slope = self.slope(p, self.grid.at(p)?)?;
        Ok(slope.unit().map(|normal| Piece { at: p, normal }))
    }

    /// Goes on from planes to the place where they cross, takes each piece nearer to it and looks again, as round pieces
    /// need it. `cross` gives the crossing, `None` where there is none. `None` as well where the crossing is not on the surface.
    fn follow(
        &self,
        pieces: &mut [Piece],
        close: f64,
        cross: impl Fn(&[Piece]) -> Option<Vec3>,
    ) -> Result<Option<Vec3>> {
        let Some(mut place) = cross(pieces) else { return Ok(None) };
        for _ in 0..STEPS {
            for own in pieces.iter_mut() {
                // As long as the way there stays on the piece
                if let Some(next) = self.piece(own.at + (place - own.at) * 0.9)?
                    && next.normal.dot(own.normal) > 0.8
                {
                    *own = next;
                }
            }
            let Some(next) = cross(pieces) else { return Ok(None) };
            let is_settled = (next - place).length() <= close;
            place = next;
            if is_settled {
                break;
            }
        }
        // The pieces may cross beside the surface, where a third one covers them, or not have come to rest.
        let value = self.grid.at(place)?;
        let steep = slope(self.grid, place, value, 1e-5 * self.size)?.length();
        Ok((value.abs() <= ON * close * steep).then_some(place))
    }
}

/// The point of a face in which the surface folds. `alone` is the corner on the other side of the surface than `others`,
/// and `ends` are the crossings on the ways to them. `Nothing` where it runs on smoothly, or as near to the line between the
/// crossings as the limit asks.
pub fn fold(grid: &Grid, alone: Node, others: [Node; 2], ends: [Vec3; 2], limit: f64) -> Result<Found> {
    let corners = [alone, others[0], others[1]].map(|node| grid.spot(node));
    let way = ends[1] - ends[0];
    let middle = grid.at(ends[0] + way * 0.5)?;
    let value = grid.value(alone);
    let steep = |i: usize| (grid.value(others[i]) - value).abs() / (corners[i + 1] - corners[0]).length();
    if middle.abs() <= BESIDE * limit * steep(0).max(steep(1)) || way.length() <= limit {
        return Ok(Found::Nothing);
    }
    let Some(flat) = (corners[1] - corners[0]).cross(corners[2] - corners[0]).unit() else {
        return Ok(Found::Nothing);
    };
    let size = (corners[1] - corners[0]).length().max((corners[2] - corners[0]).length());
    let walk = Walk { grid, flat: Some(flat), size };
    // A little inside of the face, because the sides are the likeliest places for other edges
    let from = |i: usize| walk.piece(ends[i] + (ends[1 - i] - ends[i]) * 1e-3);
    let (Some(one), Some(other)) = (from(0)?, from(1)?) else { return Ok(Found::Nothing) };
    let cross = |pieces: &[Piece]| {
        let [one, other] = pieces else { return None };
        // The sine of the angle between them. A round surface hardly turns any more when both points are near its middle.
        let turn = one.normal.cross(other.normal).dot(flat);
        let along = one.normal.cross(flat);
        let part = other.normal.dot(other.at - one.at) / other.normal.dot(along);
        let place = one.at + along * part;
        (turn.abs() > FOLD && (place - ends[0]).length() < 2.0 * size).then_some(place)
    };
    let Some(point) = walk.follow(&mut [one, other], 1e-3 * limit, cross)? else { return Ok(Found::Nothing) };
    let is_in = shares(corners, point).iter().all(|share| *share > RIM);
    Ok(if is_in { Found::Here(point) } else { Found::Beside(point) })
}

/// The point of a tetrahedron in which its folds meet: where the planes through `on`, one point on each smooth piece of the
/// surface, cross. `Nothing` where they do not.
pub fn corner(grid: &Grid, tet: [Node; 4], on: &[Vec3], folds: &[Vec3], limit: f64) -> Result<Found> {
    let corners = tet.map(|node| grid.spot(node));
    let size = (corners[1] - corners[0]).length();
    let walk = Walk { grid, flat: None, size };
    let mut pieces = Vec::with_capacity(on.len());
    for &p in on {
        let Some(piece) = walk.piece(p)? else { return Ok(Found::Nothing) };
        pieces.push(piece);
    }
    let start = folds.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / folds.len() as f64;
    let cross = |pieces: &[Piece]| {
        let mut matrix = [[0.0; 3]; 3];
        let mut right = [0.0; 3];
        for piece in pieces {
            let n = [piece.normal.x, piece.normal.y, piece.normal.z];
            for i in 0..3 {
                for j in 0..3 {
                    matrix[i][j] += n[i] * n[j];
                }
                right[i] += n[i] * piece.normal.dot(piece.at - start);
            }
        }
        // Planes that hardly cross in one point leave it near the folds.
        (0..3).for_each(|i| matrix[i][i] += 1e-6);
        let [x, y, z] = solve(matrix, right)?;
        let way = Vec3::new(x, y, z);
        (way.length() < 2.0 * size).then_some(start + way)
    };
    let Some(place) = walk.follow(&mut pieces, 1e-3 * limit, cross)? else { return Ok(Found::Nothing) };
    let volume = |[a, b, c, d]: [Vec3; 4]| (b - a).cross(c - a).dot(d - a);
    let whole = volume(corners);
    let is_in = (0..4).all(|i| {
        let mut part = corners;
        part[i] = place;
        volume(part) / whole > RIM
    });
    Ok(if is_in { Found::Here(place) } else { Found::Beside(place) })
}
