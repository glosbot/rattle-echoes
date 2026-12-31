// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A long face that runs around a spline surface, as the wall of a tube: a regular grid between its two borders, and a band
//! beside each of them.
//!
//! Without the grid the first triangles would be as long as the tube. Along a coil they have to be divided so often, and in
//! such narrow pieces, that a face of some thousand triangles would need millions.

use super::net::OWN;
use super::outline::{Outline, Ring, between};
use super::sheet::Sheet;
use geom::DISTANCE;
use num::{Error, Result, Vec2};

/// A grid with fewer lines across the tube is not worth it.
const FEW: usize = 4;
/// No grid has more places.
const MOST: usize = 2_000_000;

/// The area between two borders that run around, laid out with `scale` millimetres for each unit of u and v. `None` when
/// the face is not longer than wide or has no such borders: then nothing is gained.
pub fn between_rings(rings: &[Ring], sheet: &Sheet) -> Result<Option<Outline>> {
    let Some((spline, scale)) = sheet.grid() else { return Ok(None) };
    let period = sheet.period();
    let [one, other] = rings else { return Ok(None) };
    if !one.runs_around() || !other.runs_around() || (one.turn + other.turn).length() > 1e-6 * one.turn.length() {
        return Ok(None);
    }
    // The way around the tube and the way along it
    let around = usize::from(one.turn.x.abs() < one.turn.y.abs());
    let get = |p: Vec2, way: usize| if way == 0 { p.x } else { p.y };
    let turn = period[around];
    if (get(one.turn, around).abs() - turn).abs() > 1e-6 * turn {
        return Ok(None);
    }
    // The face is to the left of its borders: above one that goes on in x, and before one that goes on in y
    let is_first = (get(one.turn, around) > 0.0) == (around == 0);
    let (first, last) = if is_first { (one, other) } else { (other, one) };
    let along = |ring: &Ring| ring.at.iter().map(|p| get(*p, 1 - around)).collect::<Vec<f64>>();
    let low = along(first).into_iter().fold(f64::NEG_INFINITY, f64::max);
    let mut high = along(last).into_iter().fold(f64::INFINITY, f64::min);
    let repeat = period[1 - around];
    let mut shift = 0.0;
    if repeat > 0.0 {
        shift = ((low - high) / repeat).ceil().max(0.0) * repeat;
        high += shift;
    }
    if high - low < 2.0 * turn {
        return Ok(None);
    }
    let (us, vs) = spline.facets(DISTANCE);
    let on_map = |places: Vec<f64>, way: usize| places.into_iter().map(|at| at * scale[way]).collect::<Vec<f64>>();
    let (us, vs) = (on_map(us, 0), on_map(vs, 1));
    let (columns, lines) = if around == 0 { (us, vs) } else { (vs, us) };
    // The lines of a surface that comes back to itself along the tube, too, go on behind its beginning
    let mut heights: Vec<f64> = if repeat > 0.0 {
        let start = ((low - lines[0]) / repeat).floor() as i64;
        let end = ((high - lines[0]) / repeat).ceil() as i64;
        let once = &lines[..lines.len() - 1];
        (start..=end).flat_map(|k| once.iter().map(move |at| at + k as f64 * repeat)).collect()
    } else {
        lines
    };
    let step = (columns[1] - columns[0]).min((high - low) / 8.0);
    heights.retain(|at| (low + step..=high - step).contains(at));
    let count = columns.len() - 1;
    if heights.len() < FEW || count < 3 {
        return Ok(None);
    }
    if heights.len() * count > MOST {
        return Err(Error::limit("a face needs more than four million triangles"));
    }
    let place = |across: f64, high: f64| if around == 0 { Vec2::new(across, high) } else { Vec2::new(high, across) };
    let whole = place(turn, 0.0);
    // The grid as one border that goes on around the tube, or back
    let line = |number: usize, forward: bool| {
        let mut names: Vec<usize> = (0..count).collect();
        if !forward {
            names.reverse();
        }
        Ring {
            at: names.iter().map(|j| place(columns[*j], heights[number])).collect(),
            points: names.iter().map(|j| OWN + (number * count + j) as u32).collect(),
            turn: if forward { whole } else { -whole },
        }
    };
    let rises = get(first.turn, around) > 0.0;
    let last = Ring { at: last.at.iter().map(|p| *p + place(0.0, shift)).collect(), ..last.clone() };
    let mut result = between(vec![first.clone(), line(0, !rises)], Vec::new(), period)?;
    let behind = between(vec![line(heights.len() - 1, rises), last], Vec::new(), period)?;
    let offset = result.at.len() as u32;
    let moved = |[a, b]: [u32; 2]| [a + offset, b + offset];
    result.at.extend(behind.at);
    result.points.extend(behind.points);
    result
        .loops
        .extend(behind.loops.into_iter().map(|ring| ring.into_iter().map(|i| i + offset).collect::<Vec<u32>>()));
    result.bridges.extend(behind.bridges.into_iter().map(|two| two.map(moved)));
    let offset = result.at.len() as u32;
    for (number, high) in heights.iter().enumerate() {
        for (j, column) in columns.iter().enumerate() {
            result.at.push(place(*column, *high));
            result.points.push(OWN + (number * count + j % count) as u32);
        }
    }
    let wide = count as u32 + 1;
    for number in 0..heights.len() as u32 - 1 {
        for j in 0..count as u32 {
            let a = offset + number * wide + j;
            let (b, c, d) = (a + 1, a + wide + 1, a + wide);
            let cell = if around == 0 { [[a, b, c], [a, c, d]] } else { [[a, c, b], [a, d, c]] };
            result.cells.extend(cell);
        }
    }
    result.own =
        heights.iter().flat_map(|high| columns[..count].iter().map(|at| sheet.foot(place(*at, *high)))).collect();
    Ok(Some(result))
}
