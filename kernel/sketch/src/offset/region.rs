// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The part of the plane where a question has the answer yes, when all curves are known on which the answer can change.

use area2d::Area;
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};

use super::left;
use super::near::{Reach, way_at};

/// A place in an area that is nearer than this to its border, in millimetres, does not always answer for all of it.
const THIN: f64 = 1e-4;

/// So many places along the border an area is entered from.
const TRIES: usize = 12;

/// Puts together all areas between the curves in which `is_in` is true. It is asked at places inside of each area, and
/// has to say the same at all of them.
pub(super) fn region(curves: &[(u32, Segment)], is_in: impl Fn(Vec3) -> bool) -> Result<Vec<Area>> {
    let parts = area2d::enclosed(curves)?;
    let mut wanted = Vec::new();
    for (number, part) in parts.iter().enumerate() {
        let places = places_inside(part);
        let Some(&(best, _)) = places.first() else {
            return Err(Error::broken("an area between curves at a distance has no inside"));
        };
        let answer = is_in(best);
        if places[1..].iter().any(|&(place, room)| room > THIN && is_in(place) != answer) {
            return Err(Error::missing(
                "sketch::offset where the flat end of a curve cuts through a place in which the curve bends more sharply \
                 than the distance",
                "sketch",
            ));
        }
        if answer {
            wanted.push(number);
        }
    }
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    Ok(area2d::together(curves, &wanted)?.into_iter().map(|(_, area)| area).collect())
}

/// A place with much room around it.
pub(crate) fn a_place_inside(area: &Area) -> Result<Vec3> {
    let place = places_inside(area).first().map(|&(place, _)| place);
    place.ok_or_else(|| Error::broken("an area between curves has no inside"))
}

/// Up to three places inside of an area, each with the distance to its border: the one with the most room first.
fn places_inside(area: &Area) -> Vec<(Vec3, f64)> {
    let border: Vec<(&Segment, Reach, f64)> =
        area.borders.iter().flatten().map(|(_, piece)| (piece, Reach::of(piece), length(piece))).collect();
    let size: f64 = border.iter().map(|(.., length)| length).sum();
    let room = |p: Vec3| {
        border.iter().fold(f64::INFINITY, |least, (piece, reach, _)| {
            if reach.distance(p) >= least { least } else { least.min((nearest(piece, p) - p).length()) }
        })
    };
    let mut longest: Vec<usize> = (0..border.len()).collect();
    longest.sort_by(|&a, &b| border[b].2.total_cmp(&border[a].2).then(a.cmp(&b)));
    let mut found: Vec<(Vec3, f64)> = Vec::new();
    'all: for part in [0.5, 0.21, 0.83, 0.05, 0.95] {
        for &i in &longest {
            if found.len() >= TRIES {
                break 'all;
            }
            let piece = border[i].0;
            let t = piece.start + (piece.end - piece.start) * part;
            let Some(way) = way_at(piece, t) else { continue };
            // The area lies to the left of its borders. A circle that touches the border here and nothing else of it has
            // its centre inside. Beyond the other side of a thin area it would miss the border by that much.
            let (from, inwards) = (piece.curve.point(t), left(way));
            let mut step = size / 4.0;
            for _ in 0..120 {
                let place = from + inwards * step;
                let room = room(place);
                if room >= step - (1e-9 * step + 1e-11) {
                    found.push((place, room));
                    break;
                }
                step = (step * 0.75).min(room.max(step * 0.1));
            }
        }
    }
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.truncate(3);
    found
}

fn nearest(piece: &Segment, p: Vec3) -> Vec3 {
    piece.curve.point(piece.nearest(p))
}

fn length(piece: &Segment) -> f64 {
    let width = (piece.end - piece.start).abs();
    match &piece.curve {
        Curve::Line { .. } => width,
        Curve::Circle { radius, .. } => radius * width,
        _ => {
            let place = |i: i32| piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / 8.0);
            (0..8).map(|i| (place(i + 1) - place(i)).length()).sum()
        }
    }
}
