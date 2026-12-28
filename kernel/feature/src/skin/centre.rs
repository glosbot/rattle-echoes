// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The centre line of a loft. The outline keeps its place as seen from the line: it is turned with the line, but never
//! around it.

use super::along::{Pose, between};
use super::course::{Course, cut};
use super::motion::{Ride, rides};
use super::rails::marks;
use super::ring::{Outline, Piece, Side};
use crate::checks::missing;
use crate::sweep::Sweep;
use geom::{Curve, Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use std::sync::Arc;

pub(crate) struct Centre {
    /// The places at which its length is known, the sections and its corners, and how it rises with v.
    marks: Vec<f64>,
    paces: Vec<Pose>,
    /// Where it has a corner inside of the loft.
    pub breaks: Vec<f64>,
    rides: Vec<Ride>,
    /// The way of the origin in each ride, with its length as parameter.
    ways: Vec<Piece>,
    /// The planes at the sections.
    planes: Vec<Matrix>,
}

impl Centre {
    /// None when the line is straight: then the loft does what it does without it.
    pub fn new(course: &Course, outlines: &[Outline], places: &[f64]) -> Result<Option<Centre>> {
        let path = course.segments();
        let first = &path[0];
        let start = first.start_point();
        let way = Piece::new(first.clone(), 0.0).at(0.0).1;
        let across = if way.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
        let place = Frame::new(start, way, across).ok_or_else(|| Error::refused("the centre line stands still"))?;
        let reach = outlines.iter().zip(course.points()).map(|(outline, point)| {
            outline.rings.iter().map(|ring| (ring.middle() - point).length() + ring.length / 2.0).fold(0.0, f64::max)
        });
        let reach = reach.fold(0.0, f64::max);
        if course.begins_in_corner() {
            return Err(missing("a centre line that has a corner in a section where a closed loft begins"));
        }
        let rides = if course.closed { around(&path, &place, reach)? } else { open(&path, &place, reach, 0.0)? };
        let still = |ride: &Ride| {
            let near = |v: Vec3, first: Vec3| (v - first).length() <= 1e-12;
            ride.curves[1].points.iter().all(|x| near(*x, place.x))
                && ride.curves[2].points.iter().all(|y| near(*y, place.y))
        };
        if rides.iter().all(still) {
            return Ok(None);
        }
        let mut from = 0.0;
        let mut ways = Vec::new();
        for ride in &rides {
            let curve = Curve::Spline(Arc::new(ride.curves[0].clone()));
            let piece = Piece::new(Segment { curve, start: 0.0, end: 1.0 }, from);
            from += piece.length;
            ways.push(piece);
        }
        let (marks, breaks) = marks(std::slice::from_ref(course), places)?;
        let marks = marks[0].clone();
        let mut centre = Centre { paces: course.paces(&marks), marks, breaks, rides, ways, planes: Vec::new() };
        let last = places.len() - 1;
        let plane = |i: usize| {
            let side = if i == last { Side::Behind } else { Side::Ahead };
            centre.plane(centre.pace(places[i]).0, side).0
        };
        let planes = (0..=last).map(plane).collect();
        centre.planes = planes;
        // Where the line bends in another way, the lines of the skin go on in the same direction but not as fast. So
        // the skin gets a smooth border there
        let jumps = course.jumps();
        let mut smooth: Vec<f64> = jumps.iter().filter_map(|&length| centre.place(length, places)).collect();
        if smooth.is_empty() && centre.breaks.is_empty() && course.closed && jumps.first() == Some(&0.0) {
            smooth.push(places[1]);
        }
        centre.breaks.extend(smooth);
        centre.breaks.sort_by(f64::total_cmp);
        centre.breaks.dedup();
        Ok(Some(centre))
    }

    /// The axes of the plane at each section, whatever the places of the sections along v are.
    pub fn axes(course: &Course, outlines: &[Outline]) -> Result<Vec<Matrix>> {
        let count = course.points().len() - usize::from(!course.closed);
        let places: Vec<f64> = (0..=count).map(|i| i as f64 / count as f64).collect();
        Ok(Centre::new(course, outlines, &places)?.map_or(Vec::new(), |centre| centre.planes))
    }

    /// The place v inside of the loft at which the line has a length: a section where it is one.
    fn place(&self, length: f64, places: &[f64]) -> Option<f64> {
        let (mut low, mut high) = (0.0, 1.0);
        let hair = 1e-9 * self.pace(1.0).0;
        if length <= self.pace(0.0).0 + hair || length >= self.pace(1.0).0 - hair {
            return None;
        }
        if let Some(&section) = places.iter().find(|&&v| (self.pace(v).0 - length).abs() <= hair) {
            return Some(section);
        }
        for _ in 0..60 {
            let half = (low + high) / 2.0;
            if self.pace(half).0 < length { low = half } else { high = half }
        }
        Some((low + high) / 2.0)
    }

    /// The length of the line at a place v, and how fast it grows there.
    pub fn pace(&self, v: f64) -> (f64, f64) {
        let (length, speed) = between(&self.paces, &self.marks, v);
        (length.x, speed.x)
    }

    /// The plane at a length of the line, and how it moves with the length.
    pub fn plane(&self, length: f64, side: Side) -> (Matrix, Matrix) {
        let whole = self.ways.last().map_or(0.0, |way| way.from + way.length);
        let hair = if side == Side::Ahead { 1e-9 * whole } else { -1e-9 * whole };
        let next = self.ways.partition_point(|way| way.from <= length + hair).max(1) - 1;
        let way = &self.ways[next];
        let t = way.place((length - way.from).clamp(0.0, way.length));
        let (plane, moving) = self.rides[next].moving(t);
        let speed = moving.origin.length();
        let (x, y, origin) = (moving.x / speed, moving.y / speed, moving.origin / speed);
        let turn = Matrix { x, y, z: x.cross(plane.y) + plane.x.cross(y), origin };
        (Matrix { z: plane.x.cross(plane.y), ..plane }, turn)
    }

    /// A point of a section as seen from the plane there.
    pub fn local(&self, section: usize, point: Vec3) -> Vec3 {
        seen(&self.planes[section], point - self.planes[section].origin)
    }

    /// The way of a line at the first or the last section as seen from the plane, which moves itself.
    pub fn local_way(&self, section: usize, point: Vec3, way: Vec3) -> Vec3 {
        let last = section + 1 == self.planes.len();
        let (length, speed) = self.pace(if last { 1.0 } else { 0.0 });
        let moving = self.plane(length, if last { Side::Behind } else { Side::Ahead }).1;
        seen(&self.planes[section], way - moving.point(point) * speed)
    }
}

/// A direction in the axes of a plane.
pub(super) fn seen(plane: &Matrix, way: Vec3) -> Vec3 {
    let Matrix { x, y, z, .. } = *plane;
    Vec3::new(way.dot(y.cross(z)), way.dot(z.cross(x)), way.dot(x.cross(y))) / x.dot(y.cross(z))
}

/// How a plane rides along a path that does not lead back, turned by `twist` on its way.
fn open(path: &[Segment], place: &Frame, reach: f64, twist: f64) -> Result<Vec<Ride>> {
    let step = Sweep { place: *place, borders: &[], path, keeps_direction: false, twist, scale: 1.0, solid: false };
    Ok(rides(&step, reach)?.0)
}

/// The same along a closed path. Bends out of one plane bring the outline back turned; that turn is taken back evenly
/// along the whole way.
fn around(path: &[Segment], place: &Frame, reach: f64) -> Result<Vec<Ride>> {
    // In two parts, because a path that leads back is asked to fit at once. They meet inside of a piece, not in a corner
    let middle = path.len() / 2;
    let (one, two) = cut(&Piece::new(path[middle].clone(), 0.0), 0.5);
    let before = path[..middle].iter().cloned().chain([one]).collect::<Vec<Segment>>();
    let behind = [two].into_iter().chain(path[middle + 1..].iter().cloned()).collect::<Vec<Segment>>();
    let halves = [before, behind];
    let ridden = |twist: f64| -> Result<(Vec<Ride>, Matrix)> {
        let mut rides = open(&halves[0], place, reach, twist / 2.0)?;
        let half = end(&rides, &halves[0])?;
        rides.extend(open(&halves[1], &half, reach, twist / 2.0)?);
        let back = end(&rides, &halves[1])?;
        Ok((rides, Matrix { x: back.x, y: back.y, z: back.z, origin: back.origin }))
    };
    let (rides, back) = ridden(0.0)?;
    let turn = back.x.dot(place.y).atan2(back.x.dot(place.x));
    if turn.abs() * reach <= 1e-6 {
        return Ok(rides);
    }
    Ok(ridden(-turn)?.0)
}

/// The plane across the end of a path, turned as the last ride leaves it.
fn end(rides: &[Ride], path: &[Segment]) -> Result<Frame> {
    let last = &path[path.len() - 1];
    let piece = Piece::new(last.clone(), 0.0);
    let (point, way) = piece.at(piece.length);
    let x = rides[rides.len() - 1].at(1.0).x;
    Frame::new(point, way, x).ok_or_else(|| Error::refused("the centre line stands still"))
}
