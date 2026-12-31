// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the facets of carried walls end: as few rows and columns as keep every triangle within `geom::DISTANCE`.
//!
//! A triangle lies beside its surface by what the surface bends across itself; how unevenly its parameters run counts
//! nothing. The columns of a round wall stand at regular angles and mostly closer together than they have to. The rows
//! get what the columns leave. Rows stand where the way bends and not at every knot, of which a curve that is only
//! followed can have many: between two knots at which the way has no crease the bend is all that matters.

use geom::{DISTANCE, SplineSurface};

/// Room for what the second derivatives do not tell.
const ROOM: f64 = 0.95;
/// The columns take at most this share of the distance, and the ways of all points another half: the box of a body is that
/// of its facets, and with more it would be over 0.001 mm too small.
pub(crate) const COLUMNS: f64 = 0.5;
/// The rows have at least this share, whatever the columns say.
const ROWS: f64 = 0.2;
/// A twisted cell lies to one side of its wall all over, and gets at most this share: otherwise the volume of the mesh
/// would be off by what many cells together leave out.
const TWIST: f64 = 1.0 / 3.0;
/// The way turns by no more than this from one row to the next: a twenty-fourth of a turn, as on circles.
const TURN: f64 = std::f64::consts::TAU / 24.0;
/// Cells are not made more than so many times longer along the way than across because of a twist.
const SLENDER: f64 = 8.0;

/// How a wall bends in each of its pieces, per unit of its parameters.
pub(crate) struct Bends {
    /// The pieces between two knots, along the strand and along the way.
    spans_u: Vec<[f64; 2]>,
    spans_v: Vec<[f64; 2]>,
    cells: Vec<Cell>,
}

/// The largest second derivatives across the wall in one piece.
#[derive(Clone, Copy, Default)]
struct Cell {
    along_u: f64,
    twist: f64,
    along_v: f64,
    /// The same of the ways in which the wall ends, to all sides.
    ends: f64,
    /// How fast the direction of the way changes.
    turn: f64,
    /// How long a unit of u is here, and one of v.
    long: [f64; 2],
}

fn spans(knots: &[f64]) -> Vec<[f64; 2]> {
    knots.windows(2).filter(|ends| ends[0] < ends[1]).map(|ends| [ends[0], ends[1]]).collect()
}

/// How the columns of a wall stand.
pub(crate) enum Columns<'a> {
    /// At these places of the strand.
    At(&'a [f64]),
    /// On a circle, so far beside it at most, and so far from each other as shares of the strand.
    Round { beside: f64, step: f64 },
}

impl Bends {
    /// The parameters of the surface run from knot to knot without a crease between them.
    pub fn new(surface: &SplineSurface) -> Bends {
        let (spans_u, spans_v) = (spans(&surface.knots_u), spans(&surface.knots_v));
        let mut cells = Vec::with_capacity(spans_u.len() * spans_v.len());
        for v in &spans_v {
            for (i, u) in spans_u.iter().enumerate() {
                let mut cell = Cell::default();
                for (k, part_u) in [1e-6, 0.5, 1.0 - 1e-6].into_iter().enumerate() {
                    for part_v in [1e-6, 0.5, 1.0 - 1e-6] {
                        let d = surface.derivatives(u[0] + (u[1] - u[0]) * part_u, v[0] + (v[1] - v[0]) * part_v);
                        let size = |v: num::Vec3| v.dot(v).sqrt();
                        let (long_u, long_v) = (size(d.u), size(d.v));
                        cell.long = [cell.long[0].max(long_u), cell.long[1].max(long_v)];
                        if long_v > 0.0 {
                            cell.turn = cell.turn.max(size(d.vv) / long_v);
                        }
                        let is_end = i == 0 && k == 0 || i + 1 == spans_u.len() && k == 2;
                        if is_end && long_v > 0.0 {
                            let way = d.v / long_v;
                            cell.ends = cell.ends.max(size(d.vv - way * d.vv.dot(way)));
                        }
                        // Where the wall has no normal all of it counts
                        let across = d.u.cross(d.v).unit();
                        let part = |v: num::Vec3| across.map_or_else(|| size(v), |normal| v.dot(normal).abs());
                        cell.along_u = cell.along_u.max(part(d.uu));
                        cell.twist = cell.twist.max(part(d.uv));
                        cell.along_v = cell.along_v.max(part(d.vv));
                    }
                }
                cells.push(cell);
            }
        }
        Bends { spans_u, spans_v, cells }
    }

    /// The cells between two knots of the way.
    fn row(&self, j: usize) -> &[Cell] {
        let count = self.spans_u.len();
        &self.cells[j * count..(j + 1) * count]
    }

    /// Where the wall asks for columns. For a circle, whose own bend is known without it, only a twist does.
    pub fn cuts(&self, is_round: bool) -> Vec<f64> {
        let mut result = vec![self.spans_u[0][0]];
        for (i, span) in self.spans_u.iter().enumerate() {
            let mut step = span[1] - span[0];
            for j in 0..self.spans_v.len() {
                let cell = self.row(j)[i];
                if cell.along_u > 0.0 && !is_round {
                    step = step.min((8.0 * COLUMNS * DISTANCE / cell.along_u).sqrt());
                }
                // Half of the distance is for the bend of the way, another part for the twist
                let long = self.spans_v[j][1] - self.spans_v[j][0];
                let half = ROOM * DISTANCE / 2.0;
                let most = |bend: f64| if bend > 0.0 { (8.0 * half / bend).sqrt() } else { f64::INFINITY };
                let high = most(cell.along_v).min(if cell.turn > 0.0 { TURN / cell.turn } else { f64::INFINITY });
                if cell.twist > 0.0 {
                    let cell_size = 4.0 * TWIST * DISTANCE / cell.twist;
                    let even = (cell_size * cell.long[1] / (SLENDER * cell.long[0]).max(f64::MIN_POSITIVE)).sqrt();
                    step = step.min((cell_size / high.min(long.max(even))).max(even));
                }
            }
            let count = ((span[1] - span[0]) / step).ceil().max(1.0);
            result.extend((1..count as usize).map(|k| span[0] + (span[1] - span[0]) * k as f64 / count));
            result.push(span[1]);
        }
        result
    }

    /// The highest step along the way that is allowed in each piece of it.
    fn highest(&self, columns: &Columns) -> Vec<f64> {
        let widest: Vec<f64> = match columns {
            Columns::Round { step, .. } => vec![*step; self.spans_u.len()],
            Columns::At(places) => {
                let widest = |span: &[f64; 2]| {
                    let inside = places.windows(2).filter(|pair| pair[0] < span[1] && pair[1] > span[0]);
                    inside.map(|pair| pair[1] - pair[0]).fold(0.0, f64::max)
                };
                self.spans_u.iter().map(widest).collect()
            }
        };
        let of_piece = |j: usize| {
            let mut most = f64::INFINITY;
            for (cell, wide) in self.row(j).iter().zip(&widest) {
                let beside = match columns {
                    Columns::Round { beside, .. } => *beside,
                    Columns::At(_) => cell.along_u * wide * wide / 8.0,
                };
                let rest = (ROOM * DISTANCE - beside).max(ROWS * DISTANCE);
                // bend h² + 2 twist h = 8 rest
                let twist = cell.twist * wide;
                let down = twist + (twist * twist + 8.0 * cell.along_v * rest).sqrt();
                if down > 0.0 {
                    most = most.min(8.0 * rest / down);
                }
                if twist > 0.0 {
                    most = most.min(4.0 * TWIST * DISTANCE / twist);
                }
                let bend = cell.ends.max(cell.along_v);
                if bend > 0.0 {
                    most = most.min((4.0 * DISTANCE / bend).sqrt());
                }
                if cell.turn > 0.0 {
                    most = most.min(TURN / cell.turn);
                }
            }
            most
        };
        (0..self.spans_v.len()).map(of_piece).collect()
    }
}

/// Where rows stand on a way with these knots, for all walls and their columns together. A row stands at every place of
/// `creases`; both ends are among them.
pub(crate) fn rows(walls: &[(&Bends, Columns)], creases: &[f64]) -> Vec<f64> {
    let Some((first, _)) = walls.first() else { return creases.to_vec() };
    let spans = &first.spans_v;
    let mut highest = vec![f64::INFINITY; spans.len()];
    for (bends, columns) in walls {
        for (all, own) in highest.iter_mut().zip(bends.highest(columns)) {
            *all = all.min(own);
        }
    }
    let mut result = vec![creases[0]];
    for part in creases.windows(2) {
        // The fewest rows, and then all of them as much closer together as that number allows
        let (mut low, mut high) = (0.5, 1.0);
        let mut best = march(spans, &highest, [part[0], part[1]], 1.0);
        for _ in 0..24 {
            let share = (low + high) / 2.0;
            let other = march(spans, &highest, [part[0], part[1]], share);
            if other.len() == best.len() {
                (best, high) = (other, share);
            } else {
                low = share;
            }
        }
        result.extend(best);
    }
    result
}

/// The rows behind `from` up to `to`, each as far from the one before as the pieces between them allow.
fn march(spans: &[[f64; 2]], highest: &[f64], [from, to]: [f64; 2], share: f64) -> Vec<f64> {
    let mut rows = Vec::new();
    let mut here = from;
    let mut at = spans.partition_point(|span| span[1] <= from);
    while at < spans.len() {
        let mut most = f64::INFINITY;
        let mut next = here;
        // On into the next pieces as long as their steps are high enough to have begun here
        for (span, high) in spans[at..].iter().zip(&highest[at..]) {
            most = most.min(high * share);
            if here + most <= span[0] {
                break;
            }
            next = (here + most).min(span[1]);
            if next < span[1] {
                break;
            }
        }
        // A step that is lost in the rounding would never come to the end
        if next >= to || next <= here + 1e-12 * (to - from) {
            break;
        }
        rows.push(next);
        here = next;
        at += spans[at..].partition_point(|span| span[1] <= here);
    }
    // No row a hair before the end
    if rows.last().is_some_and(|last| to - last <= 1e-9 * (to - from)) {
        rows.pop();
    }
    rows.push(to);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_keep_to_the_pieces_that_they_touch() {
        let spans = [[0.0, 0.3], [0.3, 0.32], [0.32, 1.0]];
        let highest = [0.2, 0.05, 0.4];
        let rows = march(&spans, &highest, [0.0, 1.0], 1.0);
        let mut from = 0.0;
        for &row in &rows {
            let touched =
                spans.iter().zip(&highest).filter(|(span, _)| span[0] < row - 1e-12 && span[1] > from + 1e-12);
            let most = touched.map(|(_, high)| *high).fold(f64::INFINITY, f64::min);
            assert!(row > from && row - from <= most + 1e-12, "{rows:?}");
            from = row;
        }
        assert_eq!(from, 1.0);
    }

    #[test]
    fn a_way_without_a_bend_has_two_rows() {
        assert_eq!(march(&[[0.0, 0.5], [0.5, 1.0]], &[f64::INFINITY; 2], [0.0, 1.0], 1.0), [1.0]);
    }
}
