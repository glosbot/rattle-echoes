// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a dimension measures, and its picture: lines, arrows and words.

use super::document::{Across, Dimension, Entity, Measured, Shape, Text, Up};
use super::entities::line;
use crate::Error;
use geom::{Curve, Frame, Segment};
use num::{Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// The sizes of a picture as multiples of the height of its words, near those of ISO 129-1: arrows are as long as the
/// words are high and a third as wide, and the lines go on for a part of it behind the arrows.
const BEYOND: f64 = 0.5;
const GAP: f64 = 0.25;

impl Dimension {
    /// The size: millimetres, or radians for an angle, which lies between 0 and 2π. Refused: an angle between parallel
    /// lines, or one whose corner is a point on its side.
    pub fn size(&self) -> Result<f64, Error> {
        Ok(match self.kind {
            Measured::Linear { from, to, angle, .. } => (to - from).dot(self.along(angle)).abs(),
            Measured::Aligned { from, to, .. } | Measured::Diameter { ends: [from, to] } => (to - from).length(),
            Measured::Radius { centre, on } => (on - centre).length(),
            Measured::Ordinate { zero, point, along_x, .. } => {
                (point - zero).dot(if along_x { self.plane.x } else { self.plane.y }).abs()
            }
            Measured::Angle { .. } | Measured::Between { .. } => {
                let (_, from, to) = self.sector()?;
                to - from
            }
        })
    }

    /// The words that it shows: its own ones with the size in place of `<>`, or the size alone with ⌀, R or °. Sizes have
    /// up to `digits` places behind the point, without zeros at their end. `unit` is the number of millimetres in the
    /// unit in which lengths are written.
    pub fn shown(&self, digits: usize, unit: f64) -> Result<String, Error> {
        let size = self.size()?;
        let short = |x: f64| {
            let text = format!("{x:.digits$}");
            let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
            if text == "-0" { "0".into() } else { text.to_string() }
        };
        let size = match self.kind {
            Measured::Angle { .. } | Measured::Between { .. } => format!("{}°", short(size.to_degrees())),
            Measured::Diameter { .. } => format!("⌀{}", short(size / unit)),
            Measured::Radius { .. } => format!("R{}", short(size / unit)),
            _ => short(size / unit),
        };
        Ok(if self.words.is_empty() { size } else { self.words.replace("<>", &size) })
    }

    fn along(&self, angle: f64) -> Vec3 {
        self.plane.x * angle.cos() + self.plane.y * angle.sin()
    }

    /// A point in the plane of the dimension.
    fn local(&self, p: Vec3) -> Vec2 {
        Vec2::new(p.dot(self.plane.x), p.dot(self.plane.y))
    }

    /// The corner of an angle, and the angles of its sides from the x axis of the plane, counter-clockwise: the second
    /// one is larger, by less than a whole turn. The point on the arc lies between them.
    fn sector(&self) -> Result<(Vec2, f64, f64), Error> {
        let wrong = |what: &str| Error::new("an angular dimension", what);
        let (corner, one, other, arc) = match self.kind {
            Measured::Angle { corner, from, to, arc } => {
                let corner = self.local(corner);
                (corner, self.local(from) - corner, self.local(to) - corner, self.local(arc))
            }
            Measured::Between { first, second, arc } => {
                let ([a, b], [c, d]) = (first.map(|p| self.local(p)), second.map(|p| self.local(p)));
                let (u, v) = (b - a, d - c);
                let sine = u.cross(v);
                if sine.abs() <= 1e-12 * u.length() * v.length() {
                    return Err(wrong("its lines are parallel"));
                }
                let corner = a + u * ((c - a).cross(v) / sine);
                let arc = self.local(arc);
                // Each side goes to where the arc is: the way to it is a sum of both, forwards or backwards
                let way = arc - corner;
                let (x, y) = (way.cross(v) / sine, u.cross(way) / sine);
                (corner, if x < 0.0 { -u } else { u }, if y < 0.0 { -v } else { v }, arc)
            }
            _ => return Err(wrong("it measures no angle")),
        };
        if one.length() == 0.0 || other.length() == 0.0 {
            return Err(wrong("one of its points lies on its corner"));
        }
        let angle = |v: Vec2| v.y.atan2(v.x);
        let (a, b, middle) = (angle(one), angle(other), angle(arc - corner));
        let turn = |from: f64, to: f64| (to - from).rem_euclid(TAU);
        Ok(if turn(a, middle) <= turn(a, b) { (corner, a, a + turn(a, b)) } else { (corner, b, b + turn(b, a)) })
    }

    /// The picture: entities in the layer `0` and with the colour of the dimension. `height` is that of the words, in
    /// millimetres; `digits` and `unit` as for [`Dimension::shown`].
    pub fn picture(&self, height: f64, digits: usize, unit: f64) -> Result<Vec<Entity>, Error> {
        let words = self.shown(digits, unit)?;
        let mut picture = Picture { dimension: self, height, shapes: Vec::new() };
        let (at, angle) = match self.kind {
            Measured::Linear { from, to, line, angle } => {
                picture.straight(self.local(from), self.local(to), self.local(line), angle)
            }
            Measured::Aligned { from, to, line } => {
                let (from, to) = (self.local(from), self.local(to));
                let way = to - from;
                picture.straight(from, to, self.local(line), way.y.atan2(way.x))
            }
            Measured::Diameter { ends } => {
                let [from, to] = ends.map(|p| self.local(p));
                picture.line(from, to);
                picture.arrow(from, from - to);
                picture.arrow(to, to - from);
                picture.above(from, to)
            }
            Measured::Radius { centre, on } => {
                let (centre, on) = (self.local(centre), self.local(on));
                picture.line(centre, on);
                picture.arrow(on, on - centre);
                picture.above(centre, on)
            }
            Measured::Ordinate { point, end, .. } => {
                let (point, end) = (self.local(point), self.local(end));
                picture.line(point, end);
                let way = (end - point).unit().unwrap_or(Vec2::new(1.0, 0.0));
                let length = height * (0.5 * words.chars().count() as f64 + GAP);
                (end + way * length, readable(way.y.atan2(way.x)))
            }
            Measured::Angle { from, to, arc, .. } => {
                picture.arc(&[self.local(from), self.local(to)], self.local(arc))?
            }
            Measured::Between { first, second, arc } => {
                let ends = [first[0], first[1], second[0], second[1]].map(|p| self.local(p));
                picture.arc(&ends, self.local(arc))?
            }
        };
        let at = self.words_at.map_or(at, |p| self.local(p));
        // Words of a radius or diameter that were put elsewhere are led to by a line
        let ends = match self.kind {
            Measured::Radius { centre, on } => Some([centre, on].map(|p| self.local(p))),
            Measured::Diameter { ends } => Some(ends.map(|p| self.local(p))),
            _ => None,
        };
        if let Some([from, to]) = ends.filter(|_| self.words_at.is_some() && !words.trim().is_empty()) {
            let both = matches!(self.kind, Measured::Diameter { .. });
            let tip = if both && (at - from).length() < (at - to).length() { from } else { to };
            picture.leader([from, to], tip, at, angle, words.chars().count());
        }
        // One blank is the way to say that no words are wanted
        if !words.trim().is_empty() {
            let place = Frame {
                origin: picture.lifted(at),
                x: self.along(angle),
                y: self.along(angle + PI / 2.0),
                z: self.plane.z,
            };
            let text = Text { across: Across::Middle, up: Up::Middle, ..Text::new(place, words, height) };
            picture.shapes.push(Shape::Text(text));
        }
        let entity = |shape| Entity {
            colour: super::Colour::ByBlock,
            linetype: "ByBlock".into(),
            width: super::Width::ByBlock,
            ..Entity::new("0", shape)
        };
        Ok(picture.shapes.into_iter().map(entity).collect())
    }

    /// How far the plane of the dimension lies from the origin.
    fn level(&self) -> f64 {
        let on = match self.kind {
            Measured::Linear { line, .. } | Measured::Aligned { line, .. } => line,
            Measured::Angle { arc, .. } | Measured::Between { arc, .. } => arc,
            Measured::Radius { on, .. } => on,
            Measured::Diameter { ends } => ends[0],
            Measured::Ordinate { point, .. } => point,
        };
        on.dot(self.plane.z)
    }
}

/// An angle at which words are not upside down.
fn readable(angle: f64) -> f64 {
    let angle = angle.rem_euclid(TAU);
    if angle > PI / 2.0 + 1e-9 && angle <= 1.5 * PI + 1e-9 { angle - PI } else { angle }
}

struct Picture<'a> {
    dimension: &'a Dimension,
    height: f64,
    shapes: Vec<Shape>,
}

impl Picture<'_> {
    /// A point of the plane in space.
    fn lifted(&self, p: Vec2) -> Vec3 {
        let Frame { x, y, z, .. } = self.dimension.plane;
        x * p.x + y * p.y + z * self.dimension.level()
    }

    /// Nothing when both ends are one point.
    fn line(&mut self, from: Vec2, to: Vec2) {
        self.shapes.extend(line(self.lifted(from), self.lifted(to)).map(Shape::Curve));
    }

    /// A black arrow whose tip looks along `way`.
    fn arrow(&mut self, tip: Vec2, way: Vec2) {
        let Some(way) = way.unit() else { return };
        let (back, side) = (way * -self.height, Vec2::new(-way.y, way.x) * (self.height / 6.0));
        let points = [tip, tip + back + side, tip + back - side].map(|p| self.lifted(p)).to_vec();
        self.shapes.push(Shape::Facets { points, faces: vec![vec![0, 1, 2]] });
    }

    /// The place for words above the middle of a line, and their angle.
    fn above(&self, from: Vec2, to: Vec2) -> (Vec2, f64) {
        let way = to - from;
        let angle = readable(way.y.atan2(way.x));
        let up = Vec2::new(-angle.sin(), angle.cos());
        ((from + to) * 0.5 + up * (self.height * (0.5 + 2.0 * GAP)), angle)
    }

    /// A line from the tip of an arrow to words around a place, up to a gap before them. None when they stand beside the
    /// line between the two ends, or on the tip.
    fn leader(&mut self, [from, to]: [Vec2; 2], tip: Vec2, words: Vec2, angle: f64, letters: usize) {
        let (way, off) = (to - from, words - from);
        let share = (off.dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        if (off - way * share).length() <= 1.5 * self.height {
            return;
        }
        let to_words = words - tip;
        let along = Vec2::new(angle.cos(), angle.sin());
        // Half the box around the words, a little larger
        let half = Vec2::new(0.4 * letters as f64 + 2.0 * GAP, 0.5 + 2.0 * GAP) * self.height;
        let reach = (half.x / to_words.dot(along).abs()).min(half.y / to_words.cross(along).abs());
        if reach < 1.0 {
            self.line(tip, tip + to_words * (1.0 - reach));
        }
    }

    /// A line from a point to the line with the arrows, with a gap before and a piece behind.
    fn leg(&mut self, from: Vec2, to: Vec2) {
        let Some(way) = (to - from).unit() else { return };
        let gap = (self.height * GAP).min((to - from).length());
        self.line(from + way * gap, to + way * (self.height * BEYOND));
    }

    fn straight(&mut self, from: Vec2, to: Vec2, on: Vec2, angle: f64) -> (Vec2, f64) {
        let way = Vec2::new(angle.cos(), angle.sin());
        let foot = |p: Vec2| on + way * (p - on).dot(way);
        let (a, b) = (foot(from), foot(to));
        self.leg(from, a);
        self.leg(to, b);
        self.line(a, b);
        self.arrow(a, a - b);
        self.arrow(b, b - a);
        let way = if (b - a).dot(way) < 0.0 { -way } else { way };
        self.above(a, a + way * (b - a).length())
    }

    fn arc(&mut self, ends: &[Vec2], on: Vec2) -> Result<(Vec2, f64), Error> {
        let (corner, from, to) = self.dimension.sector()?;
        let radius = (on - corner).length();
        let at = |angle: f64, radius: f64| corner + Vec2::new(angle.cos(), angle.sin()) * radius;
        for angle in [from, to] {
            // From the end of the drawn side that is nearest to the arc
            let side = at(angle, 1.0) - corner;
            let reach = ends
                .iter()
                .map(|&end| end - corner)
                .filter(|way| way.dot(side) > 0.0 && way.cross(side).abs() <= 1e-9 * way.length())
                .map(Vec2::length)
                .fold(0.0, f64::max);
            if reach < radius {
                self.leg(at(angle, reach), at(angle, radius));
            }
        }
        let frame = Frame { origin: self.lifted(corner), ..self.dimension.plane };
        self.shapes.push(Shape::Curve(Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }));
        // The arrows lie along the chords of their length
        let bent = (self.height / 2.0 / radius).min(0.5);
        let way = |angle: f64| Vec2::new(-angle.sin(), angle.cos());
        self.arrow(at(from, radius), -way(from + bent));
        self.arrow(at(to, radius), way(to - bent));
        let middle = (from + to) / 2.0;
        Ok((at(middle, radius + self.height * (0.5 + 2.0 * GAP)), readable(middle - PI / 2.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(x: f64, y: f64) -> Vec3 {
        Vec3::new(x, y, 0.0)
    }

    fn of(kind: Measured) -> Dimension {
        let plane = Frame::WORLD;
        Dimension { plane, kind, words: String::new(), words_at: None, style: "Standard".into(), picture: None }
    }

    /// Worked out by hand.
    #[test]
    fn sizes_and_words() {
        let (from, to) = (flat(0.0, 0.0), flat(30.0, 40.0));
        let line = flat(0.0, 50.0);
        let all = [
            (Measured::Linear { from, to, line, angle: 0.0 }, 30.0, "30"),
            (Measured::Linear { from: to, to: from, line, angle: PI / 2.0 }, 40.0, "40"),
            (Measured::Linear { from, to, line, angle: PI / 4.0 }, 70.0 / 2f64.sqrt(), "49.497"),
            (Measured::Aligned { from, to, line }, 50.0, "50"),
            (Measured::Radius { centre: from, on: to }, 50.0, "R50"),
            (Measured::Diameter { ends: [from, to] }, 50.0, "⌀50"),
            (Measured::Ordinate { zero: from, point: to, end: line, along_x: true }, 30.0, "30"),
            (Measured::Ordinate { zero: from, point: to, end: line, along_x: false }, 40.0, "40"),
        ];
        for (kind, size, words) in all {
            let dimension = of(kind);
            assert!((dimension.size().unwrap() - size).abs() < 1e-12, "{:?}", dimension.kind);
            assert_eq!(dimension.shown(3, 1.0).unwrap(), words);
        }
        let inch = Dimension { words: "2x <> in".into(), ..of(Measured::Aligned { from, to: flat(12.7, 0.0), line }) };
        assert_eq!(inch.shown(3, 25.4).unwrap(), "2x 0.5 in");
    }

    /// How many lines the picture of a radius of 17 has, with its words in a place, and where the last one ends.
    #[test]
    fn a_line_leads_to_words_that_stand_elsewhere() {
        let radius = |words_at| {
            let kind = Measured::Radius { centre: flat(0.0, 0.0), on: flat(17.0, 0.0) };
            let picture = Dimension { words_at, ..of(kind) }.picture(2.5, 0, 1.0).unwrap();
            let curves = picture.iter().filter_map(|entity| match &entity.shape {
                Shape::Curve(piece) => Some((piece.start_point(), piece.end_point())),
                _ => None,
            });
            curves.collect::<Vec<_>>()
        };
        assert_eq!(radius(None).len(), 1);
        assert_eq!(radius(Some(flat(8.0, 3.0))).len(), 1);
        let lines = radius(Some(flat(40.0, 20.0)));
        assert_eq!(lines.len(), 2);
        let (from, to) = lines[1];
        assert!((from - flat(17.0, 0.0)).length() < 1e-12);
        // It looks at the middle of the words and stops below them
        assert!((to - from).cross(flat(23.0, 20.0)).length() < 1e-9 && to.y > 15.0 && to.y < 18.75, "{to:?}");
    }

    #[test]
    fn angles_are_measured_where_the_arc_is() {
        let corner = flat(5.0, 5.0);
        let (from, to) = (flat(15.0, 5.0), flat(5.0, 25.0));
        let angle = |arc| of(Measured::Angle { corner, from, to, arc }).size().unwrap().to_degrees();
        assert!((angle(flat(6.0, 6.0)) - 90.0).abs() < 1e-12);
        assert!((angle(flat(4.0, 4.0)) - 270.0).abs() < 1e-12);
        // Two lines that cross in (0, 0): x, and one at 60 degrees
        let slope = flat(1.0, 3f64.sqrt());
        let between = |arc| {
            let (first, second) = ([flat(3.0, 0.0), flat(9.0, 0.0)], [slope * 2.0, slope * 5.0]);
            of(Measured::Between { first, second, arc }).size().unwrap().to_degrees()
        };
        assert!((between(flat(4.0, 1.0)) - 60.0).abs() < 1e-12);
        assert!((between(flat(-4.0, 1.0)) - 120.0).abs() < 1e-12);
        assert!((between(flat(-4.0, -1.0)) - 60.0).abs() < 1e-12);
        let level = [flat(0.0, 0.0), flat(1.0, 0.0)];
        let parallel = of(Measured::Between { first: level, second: level.map(|p| p + Vec3::Y), arc: corner });
        assert!(parallel.size().unwrap_err().to_string().contains("parallel"));
        let none = of(Measured::Angle { corner, from: corner, to, arc: from });
        assert!(none.size().is_err());
    }
}
