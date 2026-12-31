// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves cut off at the border of an area.

use super::{Piece, Taken};
use crate::Area;
use crate::plane::TOUCH;
use geom::crossing::curve_and_curve;
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// So many places between two crossings are looked at to find the one that is farthest from the border.
const LOOKS: usize = 9;
/// Pieces of a border that turn by less than this around a place, in radians, are seen from it as they are.
const TURN: f64 = 1.0;
/// The halvings of such a piece after which it goes through the place.
const DEEPEST: usize = 60;

impl Taken {
    /// Only what lies inside of an area of the sketch, or on its border: curves are cut where they cross it. With the area
    /// of the face on which a sketch lies ([`area_of_face`](crate::area_of_face)) nothing stands out over the face.
    ///
    /// Refused for an area beside the plane of the sketch, and where a curve runs so close beside the border that it cannot
    /// be settled whether they meet.
    pub fn within(&self, area: &Area) -> Result<Taken> {
        if area.place != geom::Frame::WORLD {
            return Err(Error::refused("the area does not lie in the plane of the sketch"));
        }
        let border: Vec<&Segment> = area.borders.iter().flatten().map(|(_, piece)| piece).collect();
        let mut found = Taken::default();
        for piece in &self.curves {
            for shape in cut(&piece.shape, &border)? {
                found.curves.push(Piece { shape, of: piece.of.clone() });
            }
        }
        let is_in = |p: Vec3| room(&border, p) <= TOUCH || is_inside(&border, p);
        found.points.extend(self.points.iter().filter(|point| is_in(point.shape)).cloned());
        Ok(found)
    }
}

/// How far a place is from the border.
fn room(border: &[&Segment], p: Vec3) -> f64 {
    let far = |piece: &&Segment| (piece.curve.point(piece.nearest(p)) - p).length();
    border.iter().map(far).fold(f64::INFINITY, f64::min)
}

/// The parts of a curve that are inside or on the border.
fn cut(own: &Segment, border: &[&Segment]) -> Result<Vec<Segment>> {
    let (low, high) = (own.start.min(own.end), own.start.max(own.end));
    let mut stops = vec![low, high];
    for piece in border {
        let met = curve_and_curve(own, piece).map_err(Error::refused)?;
        let places = met.places.iter().map(|place| place.t).chain(met.along.iter().flat_map(|&(a, b)| [a, b]));
        stops.extend(places.filter(|t| (low..=high).contains(t)));
    }
    stops.sort_by(f64::total_cmp);
    stops.dedup();
    let length = |from: f64, to: f64| Segment { curve: own.curve.clone(), start: from, end: to }.length();
    let mut parts: Vec<[f64; 2]> = Vec::new();
    let mut is_open = false;
    for two in stops.windows(2) {
        let (from, to) = (two[0], two[1]);
        // A crossing that is found from two pieces of the border gives two stops
        let is_in = if length(from, to) <= TOUCH {
            is_open
        } else {
            let place = |i: usize| own.curve.point(from + (to - from) * i as f64 / (LOOKS + 1) as f64);
            let looks = (1..=LOOKS).map(|i| (room(border, place(i)), place(i)));
            let (room, best) = looks.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, place(0)));
            room <= TOUCH || is_inside(border, best)
        };
        match parts.last_mut() {
            Some(last) if is_in && is_open => last[1] = to,
            _ if is_in => parts.push([from, to]),
            _ => {}
        }
        is_open = is_in;
    }
    let is_whole = own.curve.period().is_some() && high - low >= TAU - 1e-9;
    if is_whole && parts.len() > 1 && parts[0][0] == low && parts[parts.len() - 1][1] == high {
        let last = parts.remove(parts.len() - 1);
        parts[0][0] = last[0] - (high - low);
    }
    parts.retain(|[from, to]| length(*from, *to) > TOUCH);
    let piece = |[from, to]: [f64; 2]| {
        let (start, end) = if own.start <= own.end { (from, to) } else { (to, from) };
        Segment { curve: own.curve.clone(), start, end }
    };
    Ok(parts.into_iter().map(piece).collect())
}

/// Whether the borders go around a place that does not lie on them.
fn is_inside(border: &[&Segment], p: Vec3) -> bool {
    let turn: f64 =
        border.iter().map(|piece| quarters(piece).map(|[a, b]| turned(piece, p, a, b, 0)).sum::<f64>()).sum();
    turn.abs() > PI
}

/// Parameters between which a curve turns little enough that a chord and a bend of it are on one side of most places.
fn quarters(piece: &Segment) -> impl Iterator<Item = [f64; 2]> + use<> {
    let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
    let mut stops = vec![low];
    match &piece.curve {
        Curve::Line { .. } => {}
        Curve::Circle { .. } | Curve::Ellipse { .. } => {
            let count = ((high - low) / 0.5).ceil().max(1.0) as usize;
            stops.extend((1..count).map(|i| low + (high - low) * i as f64 / count as f64));
        }
        Curve::Spline(spline) => {
            let mut knots = vec![low];
            knots.extend(spline.knots.iter().copied().filter(|&knot| knot > low && knot < high));
            knots.push(high);
            knots.dedup();
            let each = 2 * spline.degree;
            let inside = |two: &[f64]| {
                let (from, way) = (two[0], two[1] - two[0]);
                (1..=each).map(move |i| from + way * i as f64 / each as f64)
            };
            stops.extend(knots.windows(2).flat_map(inside));
            stops.pop();
        }
    }
    stops.push(high);
    if piece.end < piece.start {
        stops.reverse();
    }
    (1..stops.len()).map(move |i| [stops[i - 1], stops[i]])
}

/// The angle by which a piece turns around a place.
fn turned(piece: &Segment, p: Vec3, from: f64, to: f64, depth: usize) -> f64 {
    let middle = (from + to) / 2.0;
    let [a, m, b] = [from, middle, to].map(|t| piece.curve.point(t) - p);
    let angle = |a: Vec3, b: Vec3| a.cross(b).z.atan2(a.dot(b));
    if let Curve::Line { .. } = piece.curve {
        return angle(a, b);
    }
    let (one, two) = (angle(a, m), angle(m, b));
    if depth >= DEEPEST || one.abs().max(two.abs()) < TURN {
        return one + two;
    }
    turned(piece, p, from, middle, depth + 1) + turned(piece, p, middle, to, depth + 1)
}
