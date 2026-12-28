// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The splices: plates behind the base that hold its halves together over the seam.
//!
//! A plate lies along the strip that crosses the seam and is no wider than it. So it is all in the shadow of the strip and
//! takes no light from the panels.

use super::frame::Frame;
use crate::board::{Board, is_sound};
use crate::plane::{Line, Point, along, distance, meeting};
use crate::seam::Seam;
use crate::stack::WALL_WIDTH;
use crate::strokes::strip;
use cad::python::round;
use cad::*;
use std::f64::consts::PI;

/// The most splices on a straight seam.
const MOST: usize = 4;

/// The splices of a base. Lengths in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct Splices {
    /// Along the strip, half of it on each side of the seam.
    pub length: f64,
    /// How far they stand out behind the base.
    pub thickness: f64,
}

impl Splices {
    /// Builds a splice at each place where the seam goes over a strip.
    #[track_caller]
    pub fn build(&self, base: &Frame, seam: &Seam) -> Result<Vec<BRepBody>> {
        let board = Board::new(base.component, "03_pb_splice", base.section.back - self.thickness, self.thickness)?;
        let mut splices = Vec::new();
        for at in places(&seam.nodes, &seam.line, &base.strips.lines) {
            if let Some(along) = strip_over(at, &base.strips.lines, base.section.strip / 2.0) {
                let number = splices.len() + 1;
                splices.push(Splice { base, board: &board, half_length: self.length / 2.0, number, at }.build(along)?);
            }
        }
        Ok(splices)
    }
}

/// Where the seam goes over strips. A seam that was laid over nodes has its splices there. A straight one has at most four,
/// spread evenly along the seam.
fn places(nodes: &[Point], seam: &[Point], strips: &[Line]) -> Vec<Point> {
    if !nodes.is_empty() {
        return nodes.to_vec();
    }
    let mut crossings = Vec::new();
    for part in seam.windows(2) {
        for strip in strips {
            if let Some(meeting) = meeting((part[0], part[1]), *strip, 1e-15) {
                add_if_new(&mut crossings, meeting.at);
            }
        }
    }
    if crossings.len() <= MOST {
        return crossings;
    }
    crossings.sort_by(|a, b| distance(*a, seam[0]).total_cmp(&distance(*b, seam[0])));
    let mut spread = Vec::new();
    for i in 0..MOST {
        let place = round((i * (crossings.len() - 1)) as f64 / (MOST - 1) as f64, 0);
        add_if_new(&mut spread, crossings[place as usize]);
    }
    spread
}

/// Places closer than 1 mm are one.
fn add_if_new(places: &mut Vec<Point>, place: Point) {
    if !places.iter().any(|known| distance(place, *known) < 1.0) {
        places.push(place);
    }
}

/// How far a strip is from a place, worked out as the original does it. At a node several strips are equally near, and
/// the last digit decides which of them is the nearest.
fn away(at: Point, strip: Line) -> f64 {
    let (from, to) = strip;
    let length = distance(from, to);
    if length <= 1e-9 {
        return f64::INFINITY;
    }
    let part = ((at.0 - from.0) * (to.0 - from.0) + (at.1 - from.1) * (to.1 - from.1)) / (length * length);
    distance(at, along(strip, part.clamp(0.0, 1.0)))
}

/// The direction of the strip that runs over a place, as a step of length 1. None where the lattice is open.
fn strip_over(at: Point, strips: &[Line], half_width: f64) -> Option<Point> {
    let nearest = strips.iter().map(|strip| (away(at, *strip), strip));
    let (away, (from, to)) = nearest.reduce(|best, next| if next.0 < best.0 { next } else { best })?;
    let length = distance(*from, *to);
    (away <= half_width + 1e-6).then(|| ((to.0 - from.0) / length, (to.1 - from.1) / length))
}

/// One splice while it is built.
struct Splice<'a> {
    base: &'a Frame<'a>,
    board: &'a Board,
    half_length: f64,
    number: usize,
    /// Its middle, on the seam.
    at: Point,
}

impl Splice<'_> {
    #[track_caller]
    fn build(&self, along: Point) -> Result<BRepBody> {
        let (board, number) = (self.board, self.number);
        let corners = plate(self.at, along, self.half_length, self.base.section.strip / 2.0);
        let plate = self.piece(&corners, &format!("03_pb_splice_{number:02}"))?;
        plate.set_name(&format!("pb_splice_{number:02}"))?;

        // Where the strip bends at a node, the plate would look out from behind it.
        board.trim(&plate, self.shadow(self.half_length + self.base.section.strip)?)?;
        let (clip, body) = (format!("03_pb_splice_clip_{number:02}"), format!("pb_splice_clip_{number:02}"));
        let fault = format!("pb splice {number}: expected 1 cavity profile");
        board.trim(&plate, board.within(&clip, self.base.silhouette, WALL_WIDTH, &body, &fault)?)?;
        match is_sound(&plate)? {
            true => Ok(plate),
            false => Err(Stop::runtime(format!("pb splice {number} invalid/non-solid after clips"))),
        }
    }

    /// The strips and nodes that come within `reach` of the middle, in one body.
    #[track_caller]
    fn shadow(&self, reach: f64) -> Result<BRepBody> {
        let (at, number, strips) = (self.at, self.number, &self.base.strips);
        let half_width = self.base.section.strip / 2.0;
        let mut parts = Vec::new();
        for (index, line) in strips.lines.iter().enumerate() {
            if away(at, *line) <= reach
                && let Some(corners) = strip(*line, half_width, (half_width, half_width))
            {
                parts.push(self.piece(&corners, &format!("03_pb_splice_shadow_{number:02}_{index:02}"))?);
            }
        }
        for node in &strips.nodes {
            if distance(at, *node) <= reach {
                let index = parts.len();
                parts.push(
                    self.piece(&octagon(*node, half_width), &format!("03_pb_splice_disc_{number:02}_{index:02}"))?,
                );
            }
        }
        let Some((shadow, others)) = parts.split_first() else {
            return Err(Stop::runtime(format!(
                "pb splice {number}: no shadow footprint found at cut point ({:.1}, {:.1}) — cannot hide the splice under \
                 a strip",
                at.0, at.1
            )));
        };
        if !others.is_empty() {
            self.board.join(shadow, others)?;
        }
        Ok(shadow.clone())
    }

    #[track_caller]
    fn piece(&self, corners: &[Point], name: &str) -> Result<BRepBody> {
        self.board.piece(name, corners, &format!("{name}_body"), name)
    }
}

/// The corners of a plate around a point.
fn plate(at: Point, along: Point, half_length: f64, half_width: f64) -> [Point; 4] {
    let across = (-along.1, along.0);
    let end = |sign: f64| (at.0 + sign * along.0 * half_length, at.1 + sign * along.1 * half_length);
    let corner = |end: Point, sign: f64| (end.0 + sign * across.0 * half_width, end.1 + sign * across.1 * half_width);
    [corner(end(1.0), 1.0), corner(end(-1.0), 1.0), corner(end(-1.0), -1.0), corner(end(1.0), -1.0)]
}

/// Nearly a disc: eight corners on a circle.
fn octagon(middle: Point, radius: f64) -> [Point; 8] {
    std::array::from_fn(|k| {
        let angle = PI / 8.0 + k as f64 * (PI / 4.0);
        (middle.0 + radius * angle.cos(), middle.1 + radius * angle.sin())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEAM: [Point; 2] = [(-10.0, 50.0), (1000.0, 50.0)];

    #[test]
    fn a_straight_seam_has_at_most_four_splices() {
        let upright = |x: f64| ((x, 0.0), (x, 100.0));
        let strips: Vec<Line> = [500.0, 100.0, 100.4, 200.0, 300.0, 400.0].map(upright).to_vec();
        // The strips at 100 and 100.4 are one crossing. Of five, Python rounds 4/3 to 1 and 8/3 to 3.
        let xs: Vec<f64> = places(&[], &SEAM, &strips).iter().map(|at| at.0).collect();
        assert_eq!(xs.iter().map(|x| x.round()).collect::<Vec<_>>(), [100.0, 200.0, 400.0, 500.0]);
        assert_eq!(places(&[(3.0, 4.0)], &SEAM, &strips), [(3.0, 4.0)]);
        assert_eq!(places(&[], &SEAM, &strips[..2]).len(), 2);
    }

    #[test]
    fn a_plate_lies_along_the_strip_over_it() {
        let strips = [((0.0, 0.0), (0.0, 100.0)), ((0.0, 0.0), (100.0, 0.0))];
        assert_eq!(strip_over((5.0, 60.0), &strips, 19.05), Some((0.0, 1.0)));
        assert_eq!(strip_over((60.0, 60.0), &strips, 19.05), None);
        assert_eq!(plate((0.0, 0.0), (1.0, 0.0), 5.0, 2.0), [(5.0, 2.0), (-5.0, 2.0), (-5.0, -2.0), (5.0, -2.0)]);
    }
}
