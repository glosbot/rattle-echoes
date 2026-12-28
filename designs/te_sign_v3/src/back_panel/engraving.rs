// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Thin lines in the front face that help to lay the lights: the border of each panel, and the way of its string of lights
//! with a ring around the first light, a square around the last and an arrow in between.
//!
//! A line that crosses the seam is engraved in both halves, so that it can be read on each board alone.

use super::pieces::Piece;
use crate::layer::{circle, draw, polygon, sketch_at, small_profiles};
use crate::plan::Strand;
use crate::plane::{Line, Point, along, contains, distance};
use crate::stack::BACK_PANEL;
use crate::strokes::strip;
use cad::python::{hypot, sum};
use cad::shared::Extrude;
use cad::*;

/// From the first and the last light to the ring and the square around them.
const MARK: f64 = 5.0;
/// The arrow: its length and its width.
const ARROW: (f64, f64) = (10.0, 6.0);
/// The largest area in square millimetres that is cut. The lines around a panel also enclose the panel itself, at least
/// 116,000 mm², and that must not be cut. The largest line has less than 2,000 mm².
const LARGEST: f64 = 5000.0;

/// The size of the lines in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct Engraving {
    /// How wide a line is.
    pub width: f64,
    /// Less than the pockets for the lights are deep.
    pub depth: f64,
}

impl Engraving {
    /// Engraves the lines, all of a piece in one step. Gives the number of shapes on each piece.
    pub fn cut(
        &self,
        component: &Component,
        pieces: &[Piece],
        panels: &[Vec<Point>],
        strands: &[Strand],
    ) -> Result<Vec<usize>> {
        let mut plan = Lines::new(self.width, pieces.iter().map(|piece| piece.outline.as_slice()).collect());
        panels.iter().for_each(|panel| plan.border(panel));
        strands.iter().for_each(|strand| plan.strand(&in_order(strand)));
        for (piece, shapes) in pieces.iter().zip(&plan.shapes) {
            if shapes.count() > 0 {
                self.cut_piece(component, piece, shapes)?;
            }
        }
        Ok(plan.shapes.iter().map(Shapes::count).collect())
    }

    fn cut_piece(&self, component: &Component, piece: &Piece, shapes: &Shapes) -> Result<()> {
        let name = piece.name;
        let sketch = sketch_at(component, &format!("00_{name}_led_engrave"), BACK_PANEL.front)?;
        draw(&sketch, || {
            for corners in &shapes.polygons {
                polygon(&sketch, corners, BACK_PANEL.front)?;
            }
            for round in &shapes.circles {
                circle(&sketch, round.middle, BACK_PANEL.front, round.radius)?;
                if let Some(hole) = round.hole {
                    circle(&sketch, round.middle, BACK_PANEL.front, hole)?;
                }
            }
            Ok(())
        })?;
        let areas = small_profiles(&sketch, LARGEST, &format!("{name} LED engrave"))?;
        let feature = format!("00_{name}_led_engrave_cut");
        let bodies = std::slice::from_ref(&piece.body);
        component.extrude_mm(&areas, -self.depth, Extrude::cut(&feature).within(bodies))?;
        Ok(())
    }
}

/// The lights of a string from the first to the last. One light alone has no way.
fn in_order(strand: &Strand) -> Vec<Point> {
    let mut lights = strand.lights.clone();
    lights.sort_by(|a, b| a.number.total_cmp(&b.number));
    if lights.len() < 2 { Vec::new() } else { lights.iter().map(|light| light.at).collect() }
}

/// What is drawn on one piece.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shapes {
    polygons: Vec<Vec<Point>>,
    circles: Vec<Round>,
}

/// A disc, or a ring when it has a hole.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Round {
    middle: Point,
    radius: f64,
    hole: Option<f64>,
}

impl Shapes {
    fn count(&self) -> usize {
        self.polygons.len() + self.circles.len()
    }
}

/// The lines, sorted by the piece on which they lie.
struct Lines<'a> {
    /// Half of the width of a line.
    half: f64,
    /// So far a line goes on behind a corner. It is much less than in the other layers: with their millimetre these thin
    /// lines would overlap in long slivers, and Fusion could not cut them.
    beyond: f64,
    borders: Vec<&'a [Point]>,
    /// One for each of the borders.
    shapes: Vec<Shapes>,
}

impl Lines<'_> {
    fn new(width: f64, borders: Vec<&[Point]>) -> Lines<'_> {
        let half = width / 2.0;
        let shapes = vec![Shapes::default(); borders.len()];
        Lines { half, beyond: (half * 0.25).max(0.05), borders, shapes }
    }

    /// The border of a panel.
    fn border(&mut self, corners: &[Point]) {
        self.path(corners, true);
    }

    /// The way of a string of lights with its marks.
    fn strand(&mut self, lights: &[Point]) {
        let (Some(first), Some(last)) = (lights.first(), lights.last()) else { return };
        self.path(lights, false);
        for piece in self.on((*first, *first)) {
            let ring = Round { middle: *first, radius: MARK, hole: Some(MARK - self.half) };
            self.shapes[piece].circles.push(ring);
        }
        for piece in self.on((*last, *last)) {
            self.shapes[piece].polygons.extend([square(*last, MARK), square(*last, MARK - self.half)]);
        }
        if let Some((line, arrow)) = arrow(lights) {
            for piece in self.on(line) {
                self.shapes[piece].polygons.push(arrow.to_vec());
            }
        }
    }

    /// A strip along each line from point to point, and a disc at each corner that fills the notch between two strips.
    /// A closed path has a corner at every point, an open one none at its ends: marks stand there.
    fn path(&mut self, points: &[Point], closed: bool) {
        let count = points.len();
        let lines = if closed { count } else { count - 1 };
        let corners = if closed { 0..count } else { 1..count - 1 };
        let beyond = |point: usize| if corners.contains(&point) { self.beyond } else { 0.0 };

        let mut on = Vec::new();
        for from in 0..lines {
            let to = (from + 1) % count;
            let line = (points[from], points[to]);
            let pieces = self.on(line);
            if let Some(strip) = strip(line, self.half, (beyond(from), beyond(to))) {
                for piece in &pieces {
                    self.shapes[*piece].polygons.push(strip.to_vec());
                }
            }
            on.push(pieces);
        }
        let radius = hypot(self.half, self.beyond);
        for corner in corners {
            let (before, after) = (&on[(corner + count - 1) % count], &on[corner % lines]);
            for (piece, shapes) in self.shapes.iter_mut().enumerate() {
                if before.contains(&piece) || after.contains(&piece) {
                    shapes.circles.push(Round { middle: points[corner], radius, hole: None });
                }
            }
        }
    }

    /// The pieces on which a line lies. Three places within it are looked at, since its ends may lie on a border and then
    /// belong to either side. A line beside all pieces is left out: it is only a help.
    fn on(&self, line: Line) -> Vec<usize> {
        let places = [0.25, 0.5, 0.75].map(|part| {
            let ((ax, ay), (bx, by)) = line;
            (ax + (bx - ax) * part, ay + (by - ay) * part)
        });
        let touched = |border: &[Point]| places.iter().any(|place| contains(border, *place));
        (0..self.borders.len()).filter(|piece| touched(self.borders[*piece])).collect()
    }
}

fn square((x, y): Point, half: f64) -> Vec<Point> {
    vec![(x - half, y - half), (x + half, y - half), (x + half, y + half), (x - half, y + half)]
}

/// The arrow of a way, and the line on which it lies. None when the way has no length.
///
/// It is meant to stand halfway. A fault of the original: it does not count the lines that it has passed. So the arrow
/// stands on the first line that alone is as long as half of the way, that far behind its start. Where no line is so long,
/// it stands on the extension of the last one, often far away from the lights.
fn arrow(points: &[Point]) -> Option<(Line, [Point; 3])> {
    let lines: Vec<Line> = points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    let length = |line: &Line| distance(line.0, line.1);
    let half = sum(lines.iter().map(length)) / 2.0;
    if half <= 5e-7 {
        return None;
    }
    let line = *lines.iter().find(|line| length(line) >= half).or(lines.last())?;
    Some((line, arrowhead(line, length(&line), half)))
}

/// An arrow along a line, with its middle `at` so far from the start of the line.
fn arrowhead(line: Line, length: f64, at: f64) -> [Point; 3] {
    let (from, to) = line;
    let middle = along(line, at / length);
    let (dx, dy) = ((to.0 - from.0) / length, (to.1 - from.1) / length);
    let tip = (middle.0 + dx * ARROW.0 / 2.0, middle.1 + dy * ARROW.0 / 2.0);
    let foot = (tip.0 - dx * ARROW.0, tip.1 - dy * ARROW.0);
    let side = (-dy * (ARROW.1 / 2.0), dx * (ARROW.1 / 2.0));
    [tip, (foot.0 + side.0, foot.1 + side.1), (foot.0 - side.0, foot.1 - side.1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: [Point; 4] = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
    const RIGHT: [Point; 4] = [(100.0, 0.0), (200.0, 0.0), (200.0, 100.0), (100.0, 100.0)];

    fn lines() -> Lines<'static> {
        Lines::new(0.6, vec![&LEFT, &RIGHT])
    }

    #[test]
    fn a_border_has_a_strip_and_a_disc_for_each_corner() {
        let mut lines = lines();
        lines.border(&[(10.0, 10.0), (90.0, 10.0), (50.0, 90.0)]);
        let [left, right] = &lines.shapes[..] else { panic!("two pieces") };
        assert_eq!((left.polygons.len(), left.circles.len(), right.count()), (3, 3, 0));
        // Half of 0.6, and a quarter of that on at each corner.
        assert_eq!(left.polygons[0], [(9.925, 10.3), (90.075, 10.3), (90.075, 9.7), (9.925, 9.7)]);
        assert_eq!(left.circles[0].radius, hypot(0.3, 0.075));
    }

    #[test]
    fn a_line_across_the_seam_lies_on_both_pieces() {
        assert_eq!(lines().on((10.0, 50.0).to((190.0, 50.0))), [0, 1]);
        assert_eq!(lines().on((110.0, 50.0).to((190.0, 50.0))), [1]);
        assert_eq!(lines().on((110.0, 150.0).to((190.0, 150.0))), []);
    }

    trait To {
        fn to(self, end: Point) -> Line;
    }
    impl To for Point {
        fn to(self, end: Point) -> Line {
            (self, end)
        }
    }

    #[test]
    fn a_way_has_a_ring_a_square_and_an_arrow() {
        let mut lines = lines();
        lines.strand(&[(10.0, 20.0), (50.0, 20.0), (50.0, 80.0)]);
        let left = &lines.shapes[0];
        // Two strips, the square and its hole, the arrow; one corner and the ring.
        assert_eq!((left.polygons.len(), left.circles.len()), (5, 2));
        assert_eq!(left.circles[1], Round { middle: (10.0, 20.0), radius: 5.0, hole: Some(4.7) });
        // The way is 100 long, and its second line alone is longer than half of that.
        assert_eq!(left.polygons[4], [(50.0, 75.0), (47.0, 65.0), (53.0, 65.0)]);
    }

    #[test]
    fn the_arrow_of_a_way_of_short_lines_stands_behind_its_end() {
        let (line, arrow) = arrow(&[(0.0, 0.0), (40.0, 0.0), (80.0, 0.0), (120.0, 0.0)]).expect("the way has a length");
        assert_eq!(line, ((80.0, 0.0), (120.0, 0.0)));
        assert_eq!(arrow[0], (145.0, 0.0));
    }
}
