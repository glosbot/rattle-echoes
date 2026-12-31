// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The middle line of a body that looks like a pipe.

use super::mm;
use super::runs::{Found, found};
use super::slice::{Cut, Slicer};
use body::{Body, Shapes, Topology};
use geom::{Frame, Segment};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

/// A line that lies this near to the true middle everywhere is good, in millimetres.
const GOOD: f64 = 2e-4;
/// More cuts than any pipe needs. It ends the walk through a body that leads nowhere.
const MOST: usize = 4000;
/// How often the line is looked over and gets more places where it is still beside the middle.
const ROUNDS: usize = 9;

/// A cut on the way through the pipe.
#[derive(Clone, Debug)]
pub(super) struct Station {
    /// The direction across which the cut was made.
    pub across: Vec3,
    pub cut: Cut,
}

/// The middle line of a body that looks like a pipe: from the centre of one flat end face to that of the other, as lines,
/// arcs and splines, with the largest distance that was measured between it and the true middle.
///
/// The middle is made of the centres of the areas inside the outer outlines of cuts square to the line. A bore does not
/// change it, wherever it lies. Straight pieces between walls of one direction, and bends around one axis, are found as
/// exact lines and arcs, also where the path has a sharp corner; everything else becomes splines.
///
/// `ends` are the numbers of the end faces in `topology`. Refused: end faces that are not flat, a body in which the way
/// from the first does not lead to the second one, and one that is no pipe: where the area of the cuts times the way
/// between them is not the volume, as beside a branch.
pub fn middle_line(shapes: &Shapes, body: &Body, topology: &Topology, ends: [u32; 2]) -> Result<(Vec<Segment>, f64)> {
    if ends[0] == ends[1] {
        return Err(Error::argument("a middle line runs between two different faces"));
    }
    if !body.solid {
        return Err(Error::refused("a middle line needs a solid, not a surface body"));
    }
    let slicer = Slicer::new(shapes, body, topology, ends)?;
    // What the triangles hold; it is compared to a thousandth only
    let volume = slicer.volume();
    // Long steps first. Where they passed over something, the volume does not fit, and short ones follow
    let quick = walk(&slicer, 4.0).ok().filter(|way| off(way, volume) < 1e-3);
    let mut way = match quick {
        Some(way) => way,
        None => {
            let way = walk(&slicer, 0.3)?;
            let off = off(&way, volume);
            if off > 0.02 {
                let text = format!(
                    "the body is no pipe between these faces: along its middle its volume would be {:.1} % off",
                    off * 100.0
                );
                return Err(Error::refused(text));
            }
            way
        }
    };
    polish(&slicer, &mut way);
    let mut best: Option<Found> = None;
    let mut idle = 0;
    for _ in 0..ROUNDS {
        let line = found(&slicer, &way)?;
        let far = missed(&slicer, &line, &mut way);
        let line = Found { far, ..line };
        let known = best.as_ref().map_or(f64::INFINITY, |known| known.far);
        idle = if far < 0.7 * known { 0 } else { idle + 1 };
        if far < known {
            best = Some(line);
        }
        if far <= GOOD || idle == 3 {
            break;
        }
    }
    let best = best.ok_or_else(|| Error::broken("a pipe without a middle line"))?;
    let wide = way[0].cut.area.sqrt();
    if best.far > 0.01 * wide {
        return Err(Error::limit(format!("the middle line was found only within {} mm", mm(best.far))));
    }
    Ok((best.pieces, best.far))
}

/// How far the volume along the way is from that of the body, as a part of it.
fn off(way: &[Station], volume: f64) -> f64 {
    let along = way.windows(2).map(|pair| {
        let step = pair[1].cut.centre - pair[0].cut.centre;
        let [a, b] = [&pair[0], &pair[1]].map(|station| station.cut.net * station.across.dot(step).max(0.0));
        // As for a cone between both cuts
        (a + b + (a * b).sqrt()) / 3.0
    });
    (along.sum::<f64>() / volume - 1.0).abs()
}

/// From one end face to the other, with steps of at most `longest` times the width of the pipe.
fn walk(slicer: &Slicer, longest: f64) -> Result<Vec<Station>> {
    let ((out, first), (last_out, last)) = (slicer.end(0)?, slicer.end(1)?);
    let wide = first.area.sqrt();
    let shortest = 1e-3 * wide;
    let mut way = vec![Station { across: -out, cut: first }];
    let mut step = 0.05 * wide;
    while way.len() < MOST {
        let now = &way[way.len() - 1];
        let (at, across) = (now.cut.centre, now.across);
        let size = now.cut.area.sqrt();
        // The other end may be nearer than the next step
        let steep = across.dot(last_out);
        if steep > 0.02 {
            let ahead = (last.centre - at).dot(last_out) / steep;
            let beside = (at + across * ahead - last.centre).length();
            if ahead > -shortest && ahead <= step.max(0.1 * size) && beside <= 0.1 * size + ahead {
                way.push(Station { across: last_out, cut: last });
                return Ok(way);
            }
        }
        let next = narrowest(slicer, at + across * step, across, 1.6 * size * size, None);
        let fits = |next: &Station| {
            let moved = next.cut.centre - at;
            let turned = next.across.cross(across).length().atan2(next.across.dot(across));
            let grown = next.cut.area / now.cut.area;
            moved.length() <= 1.5 * step
                && moved.dot(across + next.across) > 0.0
                && (step <= 0.02 * size || (turned < 0.35 && (0.7..1.4).contains(&grown)))
        };
        match next.filter(fits) {
            Some(next) => {
                way.push(next);
                step = (step * 1.6).min(longest * size);
            }
            None if step > shortest => step /= 2.0,
            None => {
                let text = format!("the middle of the body ends or jumps at ({} {} {})", at.x, at.y, at.z);
                return Err(Error::refused(format!("{text}, before the other end face")));
            }
        }
    }
    Err(Error::limit(format!("a middle line through more than {MOST} cuts")))
}

/// The smallest cut through a point whose direction is near to the given one. Across a pipe that is the one square to it;
/// close to a slanted end or a sharp corner it is the first one that stays clear of what lies behind. With `only` its outline
/// lies on these walls alone.
fn narrowest(slicer: &Slicer, at: Vec3, across: Vec3, roomy: f64, only: Option<&BTreeSet<u32>>) -> Option<Station> {
    let turned = |from: &Frame, tilt: f64, side: f64| {
        let (sin, cos) = tilt.sin_cos();
        from.z * cos + (from.x * side.cos() + from.y * side.sin()) * sin
    };
    let area = |way: Vec3| slicer.quick(at, way, only).map_or(f64::INFINITY, |cut| cut.area);
    let start = Frame::around(at, across)?;
    let mut best = (area(start.z), start.z);
    if best.0 > roomy {
        for ring in 1..8 {
            for side in 0..12 {
                let way = turned(&start, f64::from(ring) * PI / 18.0, f64::from(side) * TAU / 12.0);
                let found = area(way);
                if found < best.0 {
                    best = (found, way);
                }
            }
        }
    }
    if !best.0.is_finite() {
        return None;
    }
    // Across a straight pipe the area grows with 1 / cos of the tilt, so 1 / area is linear in the direction, and its slope
    // shows the way of the pipe. Along a bend that is nearly so, and a second look settles it
    let mut tilt = 0.15;
    for _ in 0..4 {
        let frame = Frame::around(at, best.1)?;
        let share = |side: f64| 1.0 / area(turned(&frame, 0.05, side * PI / 2.0));
        let shares = [0.0, 1.0, 2.0, 3.0].map(share);
        // Without a cut on one side something lies behind it, and the long search has to decide
        if shares.contains(&0.0) {
            break;
        }
        let (sin, cos) = 0.05f64.sin_cos();
        let slopes = [(shares[0] - shares[2]) / (2.0 * sin), (shares[1] - shares[3]) / (2.0 * sin)];
        let along = shares.iter().sum::<f64>() / (4.0 * cos);
        let Some(way) = frame.vector(Vec3::new(slopes[0], slopes[1], along)).unit() else { break };
        let turned = way.cross(best.1).length();
        let found = area(way);
        if found < best.0 && way.dot(across) > 0.0 {
            best = (found, way);
        } else if turned > 5e-3 {
            break;
        }
        if turned < 5e-3 {
            tilt = 0.0;
            break;
        }
    }
    for _ in 0..80 {
        if tilt < 5e-3 {
            break;
        }
        let frame = Frame::around(at, best.1)?;
        let mut better = None;
        for side in 0..8 {
            let way = turned(&frame, tilt, f64::from(side) * TAU / 8.0);
            let found = area(way);
            if found < better.map_or(best.0 * (1.0 - 1e-8), |(least, _)| least) {
                better = Some((found, way));
            }
        }
        match better {
            Some(found) if found.1.dot(across) > 0.0 => best = found,
            _ => tilt /= 2.0,
        }
    }
    Some(Station { across: best.1, cut: slicer.quick(at, best.1, only)? })
}

/// Measures the cuts on the exact surfaces and turns each one square to the circle through its centre and those of its
/// neighbours, as far as it stays clear of the ends and corners there.
fn polish(slicer: &Slicer, way: &mut [Station]) {
    for round in 0..4 {
        let centres: Vec<Vec3> = way.iter().map(|station| station.cut.centre).collect();
        for i in 1..way.len() - 1 {
            let across =
                if round == 0 { Some(way[i].across) } else { tangent([centres[i - 1], centres[i], centres[i + 1]]) };
            let Some(across) = across else { continue };
            let Some(cut) = slicer.exact(centres[i], across) else { continue };
            if round == 0 || (cut.area < 1.001 * way[i].cut.area && across.dot(way[i].across) > 0.95) {
                way[i] = Station { across, cut };
            }
        }
    }
}

/// The direction in the middle of three points of a circle or a line.
fn tangent([a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    let (one, two) = (b - a, c - b);
    let (long, short) = (one.length(), two.length());
    if !(long > 0.0 && short > 0.0) {
        return None;
    }
    (one * (short / long) + two * (long / short)).unit()
}

/// The largest distance of the line from the middle. Where it is too large, new cuts are added to the way. Endless when no
/// cut can be made at more than half of the places, because then nobody knows.
fn missed(slicer: &Slicer, line: &Found, way: &mut Vec<Station>) -> f64 {
    let mut far = 0.0f64;
    let mut seen = [0usize; 2];
    let mut more: Vec<(f64, Station)> = Vec::new();
    // Where along the line each cut stands that is known already
    let known: Vec<f64> = way.iter().map(|station| line.place(station.cut.centre)).collect();
    let mut last = way[0].clone();
    let looks = line.looks(&known, way[0].cut.area.sqrt());
    for ((piece, only), places) in line.pieces.iter().zip(&line.walls).zip(looks) {
        for t in places {
            let at = piece.curve.point(t);
            let Some(across) = piece.curve.tangent(t) else { continue };
            let across = if piece.end < piece.start { -across } else { across };
            let plain = slicer.exact(at, across).map(|cut| Station { across, cut });
            let area = last.cut.area;
            let clear = |station: &Station| {
                let own = only.as_ref().is_none_or(|only| station.cut.walls.is_subset(only));
                own && station.cut.area < 1.05 * area && station.cut.area > area / 1.6
            };
            // Beside a corner or a slanted end the cut square to the line runs into what lies behind
            let station = plain.filter(clear).or_else(|| {
                let found = narrowest(slicer, at, across, 1.2 * area, only.as_ref())?;
                Some(Station { cut: slicer.exact(at, found.across)?, ..found })
            });
            seen[usize::from(station.is_some())] += 1;
            let Some(station) = station else { continue };
            let beside = line.distance(station.cut.centre);
            far = far.max(beside);
            if beside > GOOD {
                more.push((line.place(station.cut.centre), station.clone()));
            }
            last = station;
        }
    }
    if !more.is_empty() {
        // Cuts on free pieces are measured again, across the line as it is now
        let mut all: Vec<(f64, Station)> = known.iter().copied().zip(way.drain(..)).collect();
        let (first, end) = (all[0].1.clone(), all[all.len() - 1].1.clone());
        for (place, station) in &mut all {
            if let Some(across) = line.free_direction(*place)
                && let Some(cut) = slicer.exact(station.cut.centre, across)
                && cut.area < 1.001 * station.cut.area
            {
                *station = Station { across, cut };
            }
        }
        let inner = all.len() - 1;
        all = all.into_iter().take(inner).skip(1).chain(more).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        way.push(first);
        for (_, station) in all.into_iter().take(MOST) {
            let near = |other: &Station| (station.cut.centre - other.cut.centre).length() < 1e-3;
            if !near(&way[way.len() - 1]) && !near(&end) {
                way.push(station);
            }
        }
        way.push(end);
    }
    if seen[0] > seen[1] { f64::INFINITY } else { far }
}
