// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where shapes lie. A place is a row of moves, and two shapes are in the same place when their rows are the same.

use super::text::Words;
use crate::Error;
use num::{Matrix, Vec3};
use std::collections::BTreeMap;

/// Longer rows than this belong to a damaged file.
const LONG: usize = 1000;

/// All places that were asked for, by number. Number 0 moves nothing.
pub struct Places {
    /// The moves that the file has.
    moves: Vec<Matrix>,
    /// The rows of the table in the file, by number of the file.
    rows: Vec<Row>,
    known: Vec<(Row, Matrix)>,
    numbers: BTreeMap<Row, u32>,
}

/// The numbers of moves, each with how often it is done; the last one is done first.
type Row = Vec<(u32, i64)>;

impl Places {
    /// Reads the table.
    pub fn read(words: &mut Words) -> Result<Places, Error> {
        let count = words.section("Locations")?;
        let mut places = Places {
            moves: Vec::new(),
            rows: vec![Row::new()],
            known: vec![(Row::new(), Matrix::IDENTITY)],
            numbers: BTreeMap::from([(Row::new(), 0)]),
        };
        for _ in 0..count {
            let row = match words.count()? {
                1 => {
                    let mut rows = [[0.0; 4]; 3];
                    for number in rows.iter_mut().flatten() {
                        *number = words.number()?;
                    }
                    let column = |i: usize| Vec3::new(rows[0][i], rows[1][i], rows[2][i]);
                    let matrix = Matrix { x: column(0), y: column(1), z: column(2), origin: column(3) };
                    if matrix.even_scale().is_none() || matrix.origin.length() > super::shared::FAR {
                        return Err(words.error("a place that does not keep the shape of things"));
                    }
                    places.moves.push(matrix);
                    vec![(places.moves.len() as u32 - 1, 1)]
                }
                2 => {
                    let mut row = Row::new();
                    loop {
                        let number = words.count()?;
                        if number == 0 {
                            break;
                        }
                        let times = words.whole()?;
                        let Some(base) = places.rows.get(number) else {
                            return Err(words.error(format!("the place {number} is not there yet")));
                        };
                        if base.len() as u64 * times.unsigned_abs() > LONG as u64 {
                            return Err(words.error("a place made of too many others"));
                        }
                        let turned: Row =
                            if times < 0 { base.iter().rev().map(|&(i, n)| (i, -n)).collect() } else { base.clone() };
                        for _ in 0..times.unsigned_abs() {
                            row = joined(&row, &turned);
                        }
                        if row.len() > LONG {
                            return Err(words.error("a place made of too many others"));
                        }
                    }
                    row
                }
                kind => return Err(words.error(format!("a kind of place that is not known: {kind}"))),
            };
            places.rows.push(row);
        }
        Ok(places)
    }

    /// The place that the file means by a number, inside of another place.
    pub fn inside(&mut self, outer: u32, number: usize) -> Result<u32, String> {
        let row = self.rows.get(number).ok_or_else(|| format!("the place {number} does not exist"))?;
        if row.is_empty() {
            return Ok(outer);
        }
        let row = joined(&self.known[outer as usize].0, row);
        if let Some(&known) = self.numbers.get(&row) {
            return Ok(known);
        }
        let mut matrix = Matrix::IDENTITY;
        for &(number, times) in row.iter().rev() {
            let one = self.moves[number as usize];
            let one = if times < 0 { back(&one) } else { one };
            for _ in 0..times.unsigned_abs().min(LONG as u64) {
                matrix = matrix.then(&one);
            }
        }
        let number = self.known.len() as u32;
        self.known.push((row.clone(), matrix));
        self.numbers.insert(row, number);
        Ok(number)
    }

    /// Whether a number of the file means no move. One that does not exist counts as a move, and is refused later.
    pub fn is_still(&self, number: usize) -> bool {
        self.rows.get(number).is_some_and(Vec::is_empty)
    }

    /// The matrix of a place that `inside` gave.
    pub fn matrix(&self, place: u32) -> &Matrix {
        &self.known[place as usize].1
    }
}

/// One row behind another. What goes there and back falls out.
fn joined(one: &Row, other: &Row) -> Row {
    let mut row = one.clone();
    for &(number, times) in other {
        match row.last_mut() {
            Some(last) if last.0 == number => {
                last.1 = last.1.saturating_add(times);
                if last.1 == 0 {
                    row.pop();
                }
            }
            _ => row.push((number, times)),
        }
    }
    row
}

/// The way back of a matrix that keeps shapes.
fn back(matrix: &Matrix) -> Matrix {
    let scale = matrix.x.dot(matrix.x);
    let [x, y, z] = [matrix.x / scale, matrix.y / scale, matrix.z / scale];
    let turned = Matrix {
        x: Vec3::new(x.x, y.x, z.x),
        y: Vec3::new(x.y, y.y, z.y),
        z: Vec3::new(x.z, y.z, z.z),
        origin: Vec3::ZERO,
    };
    Matrix { origin: -turned.vector(matrix.origin), ..turned }
}
