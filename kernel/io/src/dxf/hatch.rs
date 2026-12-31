// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Filled areas, read: their borders as lists of edges or as polylines, and the lines that fill them.

use super::document::{Fill, Hatch, HatchLine, Shape};
use super::entities::{corners, ellipse, level, line, nurbs};
use super::read::{Reader, Record};
use super::tags::Tag;
use super::{Corner, pieces};
use crate::Error;
use geom::{Curve, Frame, Segment};
use num::{Vec2, Vec3};
use std::collections::VecDeque;
use std::f64::consts::TAU;

/// The pairs of a hatch have to be read in their order: the same codes mean different things in its parts.
struct Walk<'a> {
    tags: &'a [Tag],
    at: usize,
    unit: f64,
    /// Where the hatch begins, for messages behind its end.
    head: &'a Tag,
}

impl<'a> Walk<'a> {
    fn peek(&self) -> Option<i32> {
        self.tags.get(self.at).map(|tag| tag.code)
    }

    /// The next pair, which has to have this code.
    fn next(&mut self, code: i32) -> Result<&'a Tag, Error> {
        let tag = self.tags.get(self.at).ok_or_else(|| {
            Error::new(self.head.place(), format!("this hatch ends where its group {code} is needed"))
        })?;
        if tag.code != code {
            return Err(Error::new(tag.place(), format!("group {} stands where a hatch needs group {code}", tag.code)));
        }
        self.at += 1;
        Ok(tag)
    }

    fn real(&mut self, code: i32) -> Result<f64, Error> {
        self.next(code)?.real()
    }

    fn whole(&mut self, code: i32) -> Result<i64, Error> {
        self.next(code)?.whole()
    }

    /// A pair that may be missing.
    fn maybe(&mut self, code: i32) -> Result<Option<f64>, Error> {
        if self.peek() == Some(code) { self.real(code).map(Some) } else { Ok(None) }
    }

    fn point(&mut self, code: i32) -> Result<Vec3, Error> {
        Ok(Vec3::new(self.real(code)?, self.real(code + 10)?, 0.0) * self.unit)
    }

    /// Goes to the next pair with this code, over what does not matter here.
    fn seek(&mut self, code: i32) -> bool {
        let found = self.tags[self.at..].iter().position(|tag| tag.code == code);
        self.at = found.map_or(self.tags.len(), |further| self.at + further);
        found.is_some()
    }
}

/// A hatch, or `None` after `Reader::leave`.
pub fn read(reader: &mut Reader, record: &Record) -> Result<Option<Shape>, Error> {
    let plane = reader.plane(record)?;
    let height = record.real(30, 0.0)? * reader.unit;
    let place = Frame { origin: plane.z * height, ..plane };
    let mut walk = Walk { tags: record.tags, at: 0, unit: reader.unit, head: record.at };
    let mut borders = Vec::new();
    if walk.seek(91) {
        for _ in 0..walk.whole(91)? {
            let found = if walk.whole(92)? & 2 != 0 { polyline(&mut walk)? } else { edges(&mut walk)? };
            // The objects from which the border was taken
            if walk.peek() == Some(97) {
                walk.whole(97)?;
                while walk.peek() == Some(330) {
                    walk.next(330)?;
                }
            }
            if found.is_empty() {
                reader.leave(record.kind, "one of its borders has no size", record.at);
            } else if let Some(closed) = chained(found) {
                borders.extend(closed);
            } else {
                reader.leave(record.kind, "the edges of one of its borders do not meet", record.at);
                return Ok(None);
            }
        }
    }
    if borders.is_empty() {
        reader.leave(record.kind, "it has no border", record.at);
        return Ok(None);
    }
    if record.whole(450, 0)? != 0 {
        reader.leave(record.kind, "its colours pass into each other; one colour is kept", record.at);
    }
    let fill = if record.whole(70, 0)? != 0 {
        Fill::Solid
    } else {
        let mut lines = Vec::new();
        if walk.seek(78) {
            for _ in 0..walk.whole(78)? {
                lines.push(hatch_line(&mut walk)?);
            }
        }
        Fill::Lines { name: super::text::unescape(record.text(2).trim()), lines }
    };
    Ok(Some(Shape::Hatch(Hatch { place, borders, fill })))
}

fn hatch_line(walk: &mut Walk) -> Result<HatchLine, Error> {
    let unit = walk.unit;
    let mut line = HatchLine {
        angle: walk.real(53)?.to_radians(),
        origin: Vec2::new(walk.real(43)?, walk.real(44)?) * unit,
        step: Vec2::new(walk.real(45)?, walk.real(46)?) * unit,
        dashes: Vec::new(),
    };
    for _ in 0..walk.whole(79)? {
        line.dashes.push(walk.real(49)? * unit);
    }
    Ok(line)
}

fn polyline(walk: &mut Walk) -> Result<Vec<Segment>, Error> {
    let bulged = walk.whole(72)? != 0;
    // A border is closed whatever this says
    walk.maybe(73)?;
    let mut found = Vec::new();
    for _ in 0..walk.whole(93)? {
        let p = walk.point(10)?;
        let bulge = if bulged { walk.maybe(42)?.unwrap_or(0.0) } else { 0.0 };
        found.push(Corner { point: Vec2::new(p.x, p.y), bulge });
    }
    let found = corners(found, true);
    Ok(if found.len() < 2 { Vec::new() } else { pieces(&found, true) })
}

/// The edges of one border as the file has them.
fn edges(walk: &mut Walk) -> Result<Vec<Segment>, Error> {
    let mut border: Vec<Segment> = Vec::new();
    for _ in 0..walk.whole(93)? {
        let head = walk.next(72)?;
        let edge = match head.whole()? {
            1 => line(walk.point(10)?, walk.point(11)?),
            2 => {
                let (centre, radius) = (walk.point(10)?, walk.real(40)? * walk.unit);
                let (start, turn) = turn(walk.real(50)?, walk.real(51)?);
                let way = if walk.whole(73)? != 0 { 1.0 } else { -1.0 };
                let curve = Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius };
                (radius > 0.0).then_some(Segment { curve, start: way * start, end: way * (start + turn) })
            }
            3 => {
                let (centre, long, ratio) = (walk.point(10)?, walk.point(11)?, walk.real(40)?);
                let (start, turn) = turn(walk.real(50)?, walk.real(51)?);
                // Clockwise is counter-clockwise when one looks from below
                let normal = if walk.whole(73)? != 0 { Vec3::Z } else { -Vec3::Z };
                ellipse(centre, long, normal, ratio, start, start + turn).map(level)
            }
            4 => spline(walk)?,
            other => return Err(Error::new(head.place(), format!("a border has no edge of the kind {other}"))),
        };
        border.extend(edge);
    }
    Ok(border)
}

/// The first angle in radians and the turn from there, from two angles in degrees that are counted in the direction of
/// the edge.
fn turn(from: f64, to: f64) -> (f64, f64) {
    let turn = (to - from).rem_euclid(360.0);
    let whole = turn < 1e-9 || 360.0 - turn < 1e-9;
    (from.to_radians(), if whole { TAU } else { turn.to_radians() })
}

fn spline(walk: &mut Walk) -> Result<Option<Segment>, Error> {
    let degree = walk.next(94)?;
    let weighted = walk.whole(73)? != 0;
    walk.whole(74)?;
    let (knots, count) = (walk.whole(95)?, walk.whole(96)?);
    let (mut all, mut points, mut weights) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..knots {
        all.push(walk.real(40)?);
    }
    for _ in 0..count {
        points.push(walk.point(10)?);
        if let Some(weight) = walk.maybe(42)?.filter(|_| weighted) {
            weights.push(weight);
        }
    }
    // From release 2010 on: points on the curve and the directions at its ends. With 97 also begins the list of the
    // objects behind the border, whose handles have the code 330
    if walk.peek() == Some(97) && walk.tags.get(walk.at + 1).is_some_and(|tag| [11, 12, 72].contains(&tag.code)) {
        for _ in 0..walk.whole(97)? {
            walk.point(11)?;
        }
        while matches!(walk.peek(), Some(12 | 22 | 13 | 23)) {
            walk.at += 1;
        }
    }
    let wrong = || Error::new(degree.place(), "the knots, points and weights of this spline do not fit");
    let edge = nurbs(usize::try_from(degree.whole()?).unwrap_or(0), all, points, weights).ok_or_else(wrong)?;
    Ok(Some(edge))
}

/// The edges in walking order as closed borders, each edge beginning where the one before ended. Files hold them in any
/// direction, and some put several borders into one list. `None` when one is not closed within what programs round to.
fn chained(edges: Vec<Segment>) -> Option<Vec<Vec<Segment>>> {
    let size = edges.iter().map(|edge| (edge.end_point() - edge.start_point()).length()).fold(0.0, f64::max);
    let gap = 1e-3 + 1e-5 * size;
    let near = |a: Vec3, b: Vec3| (a - b).length() <= gap;
    let mut edges = VecDeque::from(edges);
    let mut borders = Vec::new();
    while let Some(first) = edges.pop_front() {
        let start = first.start_point();
        // A border may begin with an edge so short that its end is near its start: it is closed when it has been away
        let far = |edge: &Segment| {
            let middle = edge.curve.point((edge.start + edge.end) / 2.0);
            !near(middle, start) || !near(edge.end_point(), start)
        };
        let (mut end, mut away) = (first.end_point(), far(&first));
        let mut run = vec![first];
        while !(away && near(end, start)) {
            // The next one in the list, as long as it fits
            let fits = |&(i, back): &(usize, bool)| {
                let edge: &Segment = &edges[i];
                near(end, if back { edge.end_point() } else { edge.start_point() })
            };
            let next = (0..edges.len()).flat_map(|i| [(i, false), (i, true)]).find(fits);
            let (i, back) = next?;
            let edge = edges.remove(i)?;
            let edge = if back { edge.reversed() } else { edge };
            (end, away) = (edge.end_point(), away || far(&edge));
            run.push(edge);
        }
        borders.push(run);
    }
    Some(borders)
}
