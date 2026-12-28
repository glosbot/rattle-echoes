// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Darker corners: the more of the room a wall sees blocked by what stands beside it, the darker it is there. This is worked
//! out on a coarse copy of the picture, so only what is seen in the picture darkens its surroundings.
//!
//! The method is that of Loos and Sloan (Volumetric obscurance, 2010): half a ball lies on the wall, and counted is how much
//! of it lies behind what the eye sees. For each direction in which the eye looks through the half ball that is a length,
//! worked out and not gathered, so few directions are enough.
//!
//! Its four numbers were fitted to five pictures that a CAD program had drawn of a scene whose measures are known. They meet
//! the brightness of its walls within 4 % (root of the mean square), in corners and in the open. In narrow holes seen from
//! straight above that program darkens less.

use crate::camera::View;
use crate::draw::crossing;
use crate::normal::Normals;
use crate::raster::{Band, NOTHING, PATTERN, ROWS, Shelves, facets};
use crate::scene::Scene;
use num::Vec3;
use num::functions::{cos, sin};
use std::f64::consts::TAU;
use std::ops::RangeInclusive;

/// A cell of the copy is this many dots wide and high.
const STEP: usize = 4;
/// The place of a cell that is looked at. The copy is moved so that the middle of the cell lies there.
const PLACE: usize = 6;
/// The radius of the half ball, in heights of the picture.
const REACH: f64 = 0.118;
/// How much of its brightness a wall loses when all of its half ball is blocked.
const STRENGTH: f64 = 0.92;
/// What blocks reaches so far back from what is seen, in radii. More could be free again: nobody sees it.
const THICK: f64 = 2.0;
/// What rises less than this over a wall, in radii, blocks nothing.
const LOW: f64 = 0.08;
/// Through each half ball the eye looks in this many directions. They are others in each of 3 x 3 cells, whose mean is taken
/// then: with the same ones the far end of a shadow would be striped.
const WAYS: usize = 32;
const TILE: i64 = 3;
/// Turned by this angle from one to the next, points on a disc keep their distances from each other: the golden angle.
const GOLDEN: f64 = TAU * 0.381_966_011_250_105;
/// Cells that count less than this together say nothing about a place.
const FEW: f64 = 0.05;

/// What is seen in a cell.
#[derive(Clone, Copy)]
struct Cell {
    place: Vec3,
    /// The normal of the triangle there and the direction to the eye, each with length 1. They point to the same side.
    normal: Vec3,
    back: Vec3,
    /// The size of the cell there, in millimetres.
    size: f64,
    /// The share of its brightness that is left, from 0 to 1.
    left: f64,
}

/// How dark the walls in a picture are because of others.
pub(crate) struct Corners {
    width: usize,
    cells: Vec<Option<Cell>>,
}

impl Corners {
    /// `clear` says through which looks light comes: bodies with such a look darken nothing. The size is that of the picture.
    pub fn new(scene: &Scene, view: &View, clear: &[bool], width: usize, height: usize) -> Corners {
        let view = view.coarser(STEP as f64, PATTERN[PLACE]);
        let reach = REACH * height as f64 / STEP as f64;
        let [width, height] = [width, height].map(|dots| dots.div_ceil(STEP));
        let mut corners = Corners { width, cells: seen(scene, &view, clear, width, height) };
        let around: Vec<Vec<[i64; 2]>> =
            (0..TILE * TILE).map(|tile| disc(tile as f64 / (TILE * TILE) as f64, reach)).collect();
        corners.change(|corners, column, row, cell| {
            let around = &around[(row % TILE * TILE + column % TILE) as usize];
            corners.left(column, row, cell, around, reach, &view)
        });
        corners.change(|corners, column, row, cell| {
            corners
                .mean((column - 1..=column + 1, row - 1..=row + 1), cell.place, cell.normal, |_, _| 1.0)
                .unwrap_or(cell.left)
        });
        corners
    }

    /// The share of its brightness that a wall keeps at a place which is seen at `x` and `y` in the picture.
    pub fn at(&self, x: f64, y: f64, place: Vec3, normal: Vec3) -> f64 {
        let [x, y] = [x, y].map(|at| at / STEP as f64 - 0.5);
        let [column, row] = [x.floor() as i64, y.floor() as i64];
        let near = |reach: f64| {
            move |across: i64, down: i64| {
                let [x, y] = [x - across as f64, y - down as f64].map(|away| (1.0 - away.abs() / reach).max(0.0));
                x * y
            }
        };
        let beside = self.mean((column..=column + 1, row..=row + 1), place, normal, near(1.0));
        // A thin wall may lie between the cells
        let around = || self.mean((column - 1..=column + 2, row - 1..=row + 2), place, normal, near(2.0));
        beside.or_else(around).unwrap_or(1.0)
    }

    fn cell(&self, column: i64, row: i64) -> Option<&Cell> {
        let column = usize::try_from(column).ok().filter(|&column| column < self.width)?;
        self.cells.get(usize::try_from(row).ok()? * self.width + column)?.as_ref()
    }

    /// Gives each cell a new share, worked out from the old ones.
    fn change(&mut self, new: impl Fn(&Corners, i64, i64, &Cell) -> f64) {
        let shares: Vec<f64> = (0..self.cells.len())
            .map(|number| {
                let [column, row] = [number % self.width, number / self.width].map(|at| at as i64);
                self.cells[number].as_ref().map_or(1.0, |cell| new(self, column, row, cell))
            })
            .collect();
        for (cell, share) in self.cells.iter_mut().zip(shares) {
            if let Some(cell) = cell {
                cell.left = share;
            }
        }
    }

    /// What others leave of the brightness of a cell. `around` are the cells beside it, counted from it, through which the eye
    /// looks into its half ball, whose radius is `reach` cells.
    fn left(&self, column: i64, row: i64, own: &Cell, around: &[[i64; 2]], reach: f64, view: &View) -> f64 {
        let straight = own.normal.dot(own.back).max(1e-3);
        let (mut whole, mut blocked) = (0.0, 0.0);
        for &[across, down] in around {
            let [x, y] = [across, down].map(|cells| cells as f64);
            // The way through the ball, from the middle of it towards the eye, and where it leaves the wall
            let half = (reach * reach - x * x - y * y).max(0.0).sqrt() * own.size;
            let beside = view.direction(x, -y, 0.0) * own.size;
            whole += half - (-own.normal.dot(beside) / straight).clamp(-half, half);
            let Some(there) = self.cell(column + across, row + down) else { continue };
            let way = there.place - own.place;
            let front = way.dot(own.back);
            // On the wall itself this is `front`, also where perspective bends the way a little
            let wall = (front - way.dot(own.normal) / straight).clamp(-half, half);
            let radius = reach * own.size;
            let from = wall.max(front - THICK * radius);
            blocked += (half.min(front - LOW * radius) - from).max(0.0);
        }
        if whole > 0.0 { 1.0 - STRENGTH * (blocked / whole).min(1.0) } else { 1.0 }
    }

    /// The mean of the cells in some columns and rows that show the wall with this place and this normal, each counted as
    /// `weight` says. Nothing when there are too few.
    fn mean(
        &self,
        (columns, rows): (RangeInclusive<i64>, RangeInclusive<i64>),
        place: Vec3,
        normal: Vec3,
        weight: impl Fn(i64, i64) -> f64,
    ) -> Option<f64> {
        let (mut sum, mut all) = (0.0, 0.0);
        for row in rows {
            for column in columns.clone() {
                let Some(cell) = self.cell(column, row) else { continue };
                let off = (cell.place - place).dot(normal) / cell.size;
                let turned = cell.normal.dot(normal).max(0.0);
                let counts = weight(column, row) * turned * turned / (1.0 + 16.0 * off * off);
                sum += counts * cell.left;
                all += counts;
            }
        }
        (all > FEW).then(|| sum / all)
    }
}

/// Points spread evenly over a disc with this radius, as whole numbers. `turned`, from 0 to 1, gives others.
fn disc(turned: f64, radius: f64) -> Vec<[i64; 2]> {
    let point = |way: usize| {
        let away = radius * ((way as f64 + turned) / WAYS as f64).sqrt();
        let angle = GOLDEN * way as f64 + TAU * turned;
        [cos(angle), sin(angle)].map(|side| (away * side).round() as i64)
    };
    (0..WAYS).map(point).filter(|[x, y]| ((x * x + y * y) as f64) < radius * radius).collect()
}

/// What is seen in each cell, row by row.
fn seen(scene: &Scene, view: &View, clear: &[bool], width: usize, height: usize) -> Vec<Option<Cell>> {
    let normals = Normals::new(scene);
    let facets = facets(scene, view, clear, width, height);
    let lines = Shelves::new(width, height);
    let mut band = Band::new(width);
    let mut cells = Vec::with_capacity(width * height);
    for row in 0..height {
        if row % ROWS == 0 {
            band.fill(&facets, &lines, view, row);
        }
        for column in 0..width {
            let (numbers, near, _) = band.at(column, row % ROWS);
            let (number, near) = (numbers[PLACE], near[PLACE]);
            cells.push((number != NOTHING).then(|| {
                let facet = &facets.all[number as usize];
                let triangle = normals.triangle(facet.item, facet.triangle);
                let [x, y] = PATTERN[PLACE];
                let (from, direction) = view.ray(column as f64 + 0.5 + x, row as f64 + 0.5 + y);
                let normal = triangle.across / triangle.across.length();
                let normal = if normal.dot(direction) > 0.0 { -normal } else { normal };
                let place = crossing(&triangle, from, direction);
                Cell { place, normal, back: -direction, size: view.beyond(near).1, left: 1.0 }
            }));
        }
    }
    cells
}
