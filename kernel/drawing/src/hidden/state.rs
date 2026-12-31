// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether a piece of a curve between two stops is visible.

use super::cover::Cover;
use super::source::Source;
use super::stops::{Net, wider};
use super::table::{flat, on_line};
use num::{Error, Result, Vec2};

/// Curves this close to each other on the drawing that run the same way are one line there, in millimetres.
const SAME: f64 = 1e-5;
/// The sine between two such curves.
const PARALLEL: f64 = 1e-3;
/// Places in space this close to each other are one, in millimetres.
const ONE: f64 = 1e-4;
/// A place this far from all other curves is far enough from the ends of the triangles, in millimetres: they lie up to
/// 0.002 mm beside the exact edges.
const CLEAR: f64 = 0.01;
/// Where a piece is looked at, as shares of its length, the best places first.
const PLACES: [f64; 9] = [0.5, 0.31, 0.69, 0.17, 0.83, 0.42, 0.58, 0.07, 0.93];
/// So many places have to agree.
const AGREE: usize = 3;

/// What becomes of a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Visible,
    Hidden,
    /// Hidden, right under another line.
    Under,
    /// Another curve is at the same place and is drawn instead.
    Known,
}

/// What lies around a place of a curve on the drawing.
struct Beside {
    /// How far the nearest other curve is that does not run along this one, up to a little more than `CLEAR`.
    clear: f64,
    under: bool,
    known: bool,
}

/// The state of the piece between two stops.
pub(super) fn state(cover: &Cover, sources: &[Source], net: &Net, number: usize, ends: [f64; 2]) -> Result<State> {
    let source = &sources[number];
    let mut found: Vec<(f64, f64, Beside)> = Vec::new();
    for share in PLACES {
        let t = ends[0] + (ends[1] - ends[0]) * share;
        let beside = beside(cover, sources, net, number, t);
        found.push((beside.clear, t, beside));
        if found.iter().filter(|place| place.0 > CLEAR).count() == AGREE {
            break;
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.truncate(AGREE);
    let ask = |place: &(f64, f64, Beside)| {
        if place.2.known {
            return State::Known;
        }
        if place.2.under {
            return State::Under;
        }
        let inside = source.is_inside(cover, place.1) == Some(true);
        if inside || cover.hides(source.curve.curve.point(place.1)) { State::Hidden } else { State::Visible }
    };
    let states: Vec<State> = found.iter().map(ask).collect();
    if states.iter().all(|state| *state == states[0]) {
        return Ok(states[0]);
    }
    // Close to other curves the triangles do not tell; far from them they have to
    let clear: Vec<State> = found.iter().zip(&states).filter(|(place, _)| place.0 > CLEAR).map(|(_, s)| *s).collect();
    if clear.is_empty() || clear.iter().any(|state| *state != clear[0]) {
        let p = source.curve.curve.point(found[0].1);
        let (x, y, z) = (p.x, p.y, p.z);
        if clear.is_empty() {
            return Ok(states[0]);
        }
        return Err(Error::broken(format!(
            "a line of a view changes between visible and hidden near ({x:.4}, {y:.4}, {z:.4}), where nothing crosses it"
        )));
    }
    Ok(clear[0])
}

/// Which curves run along this one here, and how near the others are.
fn beside(cover: &Cover, sources: &[Source], net: &Net, number: usize, t: f64) -> Beside {
    let source = &sources[number];
    let sight = &cover.sight;
    let (seen, way) = source.over(sight).at(t);
    let (place, way) = (flat(seen), flat(way));
    let mut result = Beside { clear: 2.0 * CLEAR, under: false, known: false };
    for near in net.tree.meeting(&wider([place, place], 2.0 * CLEAR)) {
        let (other, j) = (net.pieces[near].0 as usize, net.pieces[near].1 as usize);
        let there = &sources[other];
        let table = &there.table;
        let [a, b] = table.chord(j);
        let (share, foot) = on_line(place, a, b);
        if (foot - place).length() > table.beside[j] + 2.0 * CLEAR {
            continue;
        }
        let guess = table.t[j] + (table.t[j + 1] - table.t[j]) * share;
        let (s, far) = there.over(sight).nearest(place, guess);
        if other == number && is_near(source, s, t) {
            continue;
        }
        let (at, along) = there.over(sight).at(s);
        if far > SAME || !runs_along(way, flat(along)) {
            result.clear = result.clear.min(far);
            continue;
        }
        let apart = there.curve.curve.point(s) - source.curve.curve.point(t);
        if apart.length() <= ONE {
            let rank = |i: usize| {
                (sources[i].kind == super::Kind::Smooth || sources[i].kind == super::Kind::Grid, sources[i].kind, i)
            };
            result.known |= other != number && rank(other) < rank(number);
        } else {
            result.under |= at.z > seen.z;
        }
    }
    result
}

/// Whether two parameters of one curve are the same place on it.
fn is_near(source: &Source, s: f64, t: f64) -> bool {
    let [p, q, middle] = [s, t, (s + t) / 2.0].map(|t| source.curve.curve.point(t));
    (p - middle).length() + (q - middle).length() <= 4.0 * CLEAR
}

fn runs_along(a: Vec2, b: Vec2) -> bool {
    a.cross(b).abs() <= PARALLEL * a.length() * b.length()
}
