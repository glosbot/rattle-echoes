// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Path data, and the simple shapes as paths.

use super::Path;
use geom::{Curve, Frame, Segment, Spline};
use num::{Vec2, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Ends that are nearer than this are one place, as in a sketch.
pub(super) const TOUCH: f64 = 1e-5;

/// So far away from the origin nothing may lie, in millimetres: ten kilometres. Farther out the places of a
/// curve lose the digits that a sketch needs to see where curves meet, and a round one would have millions of facets.
const FAR: f64 = 1e7;

/// Whether a curve ends nowhere or goes farther out than that.
pub(super) fn is_far(piece: &Segment) -> bool {
    let far = |p: Vec3| !(p.length() < FAR);
    let along = |i: i32| piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / 16.0);
    match &piece.curve {
        Curve::Spline(spline) => spline.points.iter().any(|p| far(*p)),
        Curve::Line { .. } => far(along(0)) || far(along(16)),
        Curve::Circle { .. } | Curve::Ellipse { .. } => (0..=16).any(|i| far(along(i))),
    }
}

/// Where x, y and the origin go. Lengths, angles and mirrors are all allowed to change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub x: Vec2,
    pub y: Vec2,
    pub o: Vec2,
}

impl Place {
    pub const SAME: Place = Place { x: Vec2::new(1.0, 0.0), y: Vec2::new(0.0, 1.0), o: Vec2::ZERO };

    pub fn new(x: [f64; 2], y: [f64; 2], o: [f64; 2]) -> Place {
        let [x, y, o] = [x, y, o].map(|[a, b]| Vec2::new(a, b));
        Place { x, y, o }
    }

    pub fn way(&self, p: Vec2) -> Vec2 {
        self.x * p.x + self.y * p.y
    }

    pub fn point(&self, p: Vec2) -> Vec2 {
        self.way(p) + self.o
    }

    /// First this one, then the next.
    pub fn then(&self, next: &Place) -> Place {
        Place { x: next.way(self.x), y: next.way(self.y), o: next.point(self.o) }
    }

    pub fn is_finite(&self) -> bool {
        [self.x, self.y, self.o].iter().all(|v| v.x.is_finite() && v.y.is_finite())
    }
}

/// A piece of an outline, from where the last one ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Piece {
    Line(Vec2),
    Bent(Vec2, Vec2),
    Free(Vec2, Vec2, Vec2),
    /// centre + a cos t + b sin t, between two angles; and the exact end.
    Round {
        centre: Vec2,
        a: Vec2,
        b: Vec2,
        from: f64,
        to: f64,
        end: Vec2,
    },
}

/// An outline as the file has it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Outline {
    pub start: Vec2,
    pub pieces: Vec<Piece>,
    /// Ends with a "Z".
    pub closed: bool,
}

fn flat(p: Vec2) -> Vec3 {
    Vec3::new(p.x, p.y, 0.0)
}

/// A line between two points, `None` when they are one.
pub(super) fn line(from: Vec2, to: Vec2) -> Option<Segment> {
    let way = to - from;
    let length = way.length();
    let straight = || Curve::Line { origin: flat(from), direction: flat(way / length) };
    (length > 1e-9).then(|| Segment { curve: straight(), start: 0.0, end: length })
}

/// A Bézier curve; a line when it is straight, and `None` when it is a point.
fn bezier(points: &[Vec2]) -> Option<Segment> {
    let (from, to) = (points[0], points[points.len() - 1]);
    let way = to - from;
    let length = way.length();
    if points.iter().all(|p| (*p - from).length() <= 1e-9) {
        return None;
    }
    let is_between = |p: &Vec2| {
        let along = (*p - from).dot(way) / length;
        (-1e-9..=length + 1e-9).contains(&along) && ((*p - from).cross(way) / length).abs() <= 1e-9
    };
    if length > 1e-9 && points.iter().all(is_between) {
        return line(from, to);
    }
    let degree = points.len() - 1;
    let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    let points = points.iter().map(|p| flat(*p)).collect();
    let spline = Spline { degree, knots, points, weights: Vec::new() };
    Some(Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 })
}

/// A piece of the ellipse centre + a cos t + b sin t. A flat one is a line there and back, which has no inside.
fn round(centre: Vec2, a: Vec2, b: Vec2, from: f64, to: f64) -> Vec<Segment> {
    // The angle at which the curve is farthest from its centre, where a cos t + b sin t is at right angles to its way
    let turn = (2.0 * a.dot(b)).atan2(a.dot(a) - b.dot(b)) / 2.0;
    let (sin, cos) = turn.sin_cos();
    let (long, short) = (a * cos + b * sin, b * cos - a * sin);
    let (major, minor) = (long.length(), short.length());
    let place = |t: f64| centre + a * t.cos() + b * t.sin();
    if minor <= 1e-9 {
        // Turns back wherever it reaches an end of the long axis
        let mut stops = vec![from];
        let step = std::f64::consts::PI;
        let (low, high) = (from.min(to), from.max(to));
        let first = ((low - turn) / step).ceil() as i64;
        let ends = (first..first + 4).map(|i| turn + step * i as f64).filter(|t| *t > low && *t < high);
        stops.extend(ends);
        if to < from {
            stops[1..].reverse();
        }
        stops.push(to);
        return stops.windows(2).filter_map(|pair| line(place(pair[0]), place(pair[1]))).collect();
    }
    // Seen from above the curve can go around either way
    let up = if long.cross(short) > 0.0 { Vec3::Z } else { -Vec3::Z };
    let is_circle = major - minor <= 1e-9 * major;
    // A circle keeps the x of its first radius, so a whole one begins where the file says
    let (x, turn) = if is_circle { (a, 0.0) } else { (long, turn) };
    let Some(frame) = Frame::new(flat(centre), up, flat(x)) else { return Vec::new() };
    let curve = if is_circle { Curve::Circle { frame, radius: major } } else { Curve::Ellipse { frame, major, minor } };
    vec![Segment { curve, start: from - turn, end: to - turn }]
}

impl Outline {
    /// Its curves after everything has gone to its place. `None` when nothing is left of it.
    pub fn at(&self, place: &Place) -> Option<Path> {
        let mut here = place.point(self.start);
        let first = here;
        let mut pieces = Vec::new();
        for piece in &self.pieces {
            let p = |v: Vec2| place.point(v);
            here = match *piece {
                Piece::Line(to) => {
                    pieces.extend(line(here, p(to)));
                    p(to)
                }
                Piece::Bent(by, to) => {
                    pieces.extend(bezier(&[here, p(by), p(to)]));
                    p(to)
                }
                Piece::Free(one, two, to) => {
                    pieces.extend(bezier(&[here, p(one), p(two), p(to)]));
                    p(to)
                }
                Piece::Round { centre, a, b, from, to, end } => {
                    pieces.extend(round(p(centre), place.way(a), place.way(b), from, to));
                    p(end)
                }
            };
        }
        // A step below 0.00001 mm that closes it is no line but lost digits
        let gap = (first - here).length();
        if self.closed && gap > TOUCH {
            pieces.extend(line(here, first));
        }
        let closed = !pieces.is_empty() && (self.closed || gap <= TOUCH);
        (!pieces.is_empty()).then_some(Path { pieces, closed })
    }
}

/// The arc of an ellipse between two points after the standard's notes (SVG 1.1, F.6.5): radii that are too small grow
/// until they fit.
fn arc(from: Vec2, [rx, ry]: [f64; 2], angle: f64, large: bool, positive: bool, to: Vec2) -> Option<Piece> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if from == to {
        return None;
    }
    if rx == 0.0 || ry == 0.0 {
        return Some(Piece::Line(to));
    }
    let (sin, cos) = angle.to_radians().sin_cos();
    let half = (from - to) / 2.0;
    let own = Vec2::new(cos * half.x + sin * half.y, cos * half.y - sin * half.x);
    let far = (own.x / rx).powi(2) + (own.y / ry).powi(2);
    if far > 1.0 {
        (rx, ry) = (rx * far.sqrt(), ry * far.sqrt());
    }
    let share = (1.0 / far.min(1.0) - 1.0).max(0.0).sqrt() * if large == positive { -1.0 } else { 1.0 };
    let centre = Vec2::new(share * rx * own.y / ry, -share * ry * own.x / rx);
    let out = |v: Vec2| Vec2::new(cos * v.x - sin * v.y, sin * v.x + cos * v.y);
    let angle_of = |v: Vec2| ((v.y - centre.y) / ry).atan2((v.x - centre.x) / rx);
    let (start, mut end) = (angle_of(own), angle_of(-own));
    if positive && end <= start {
        end += TAU;
    } else if !positive && end >= start {
        end -= TAU;
    }
    let middle = (from + to) / 2.0;
    let (a, b) = (out(Vec2::new(rx, 0.0)), out(Vec2::new(0.0, ry)));
    Some(Piece::Round { centre: out(centre) + middle, a, b, from: start, to: end, end: to })
}

/// Reads numbers and letters one after the other.
struct Letters<'a> {
    data: &'a [u8],
    at: usize,
}

impl Letters<'_> {
    fn space(&mut self, comma: bool) {
        let mut comma = comma;
        while let Some(byte) = self.data.get(self.at) {
            if *byte == b',' && comma {
                comma = false;
            } else if !byte.is_ascii_whitespace() {
                break;
            }
            self.at += 1;
        }
    }

    /// Whether a number begins here.
    fn has_number(&mut self) -> bool {
        self.space(true);
        self.data.get(self.at).is_some_and(|byte| byte.is_ascii_digit() || b"+-.".contains(byte))
    }

    fn number(&mut self) -> Option<f64> {
        self.space(true);
        let start = self.at;
        let byte = |at: usize| self.data.get(at).copied().unwrap_or(0);
        let digits = |mut at: usize| {
            while byte(at).is_ascii_digit() {
                at += 1;
            }
            at
        };
        let mut at = start + usize::from(b"+-".contains(&byte(start)));
        at = digits(at);
        if byte(at) == b'.' {
            at = digits(at + 1);
        }
        if b"eE".contains(&byte(at)) {
            let sign = at + 1 + usize::from(b"+-".contains(&byte(at + 1)));
            if byte(sign).is_ascii_digit() {
                at = digits(sign);
            }
        }
        self.at = at;
        crate::text::number(&self.data[start..at])
    }

    fn point(&mut self) -> Option<Vec2> {
        Some(Vec2::new(self.number()?, self.number()?))
    }

    /// 0 or 1, which can stand before the next number without a space.
    fn flag(&mut self) -> Option<bool> {
        self.space(true);
        let flag = *self.data.get(self.at)?;
        self.at += 1;
        matches!(flag, b'0' | b'1').then_some(flag == b'1')
    }
}

/// The outlines in the text of a path. What is wrong with it is said with the number of the letter, from 1 on.
pub(super) fn outlines(data: &str) -> Result<Vec<Outline>, String> {
    let mut text = Letters { data: data.as_bytes(), at: 0 };
    let mut found: Vec<Outline> = Vec::new();
    let mut here = Vec2::ZERO;
    // The last point that pulled a curve, for the smooth commands behind it
    let mut pull: Option<(bool, Vec2)> = None;
    let mut needs_start = true;
    loop {
        text.space(false);
        let Some(&letter) = text.data.get(text.at) else { break };
        let wrong = |what: &str, at: usize| format!("letter {} of a path: {what}", at + 1);
        let at = text.at;
        if !letter.is_ascii_alphabetic() {
            return Err(wrong("a command should stand here", at));
        }
        text.at += 1;
        if found.is_empty() && !letter.eq_ignore_ascii_case(&b'm') {
            return Err(wrong("it does not begin with \"M\"", at));
        }
        if letter.eq_ignore_ascii_case(&b'z') {
            if let Some(last) = found.last_mut() {
                last.closed = true;
                here = last.start;
            }
            (needs_start, pull) = (true, None);
            continue;
        }
        let mut command = letter;
        let mut first = true;
        while first || text.has_number() {
            first = false;
            let base = if command.is_ascii_lowercase() { here } else { Vec2::ZERO };
            let start = here;
            let piece = (|| {
                Some(match command.to_ascii_lowercase() {
                    b'm' => {
                        here = text.point()? + base;
                        found.push(Outline { start: here, pieces: Vec::new(), closed: false });
                        (needs_start, pull) = (false, None);
                        // Further points of the same command are lines
                        command = if command == b'm' { b'l' } else { b'L' };
                        return Some(None);
                    }
                    b'l' => Some(Piece::Line(text.point()? + base)),
                    b'h' => Some(Piece::Line(Vec2::new(text.number()? + base.x, here.y))),
                    b'v' => Some(Piece::Line(Vec2::new(here.x, text.number()? + base.y))),
                    b'c' => Some(Piece::Free(text.point()? + base, text.point()? + base, text.point()? + base)),
                    b's' => {
                        let one = pull.filter(|pull| pull.0).map_or(here, |pull| here * 2.0 - pull.1);
                        Some(Piece::Free(one, text.point()? + base, text.point()? + base))
                    }
                    b'q' => Some(Piece::Bent(text.point()? + base, text.point()? + base)),
                    b't' => {
                        let by = pull.filter(|pull| !pull.0).map_or(here, |pull| here * 2.0 - pull.1);
                        Some(Piece::Bent(by, text.point()? + base))
                    }
                    b'a' => {
                        let (radii, angle) = ([text.number()?, text.number()?], text.number()?);
                        let (large, positive) = (text.flag()?, text.flag()?);
                        arc(here, radii, angle, large, positive, text.point()? + base)
                    }
                    _ => return None,
                })
            })();
            let is_known = b"mlhvcsqta".contains(&letter.to_ascii_lowercase());
            let (what, place) =
                if is_known { ("a number is missing or wrong", text.at) } else { ("there is no such command", at) };
            let Some(piece) = piece.ok_or_else(|| wrong(what, place))? else { continue };
            // Behind a "Z" without an "M" the next outline begins where the last one did
            if std::mem::take(&mut needs_start) {
                found.push(Outline { start, pieces: Vec::new(), closed: false });
            }
            (here, pull) = match piece {
                Piece::Line(to) => (to, None),
                Piece::Bent(by, to) => (to, Some((false, by))),
                Piece::Free(_, two, to) => (to, Some((true, two))),
                Piece::Round { end, .. } => (end, None),
            };
            if let Some(last) = found.last_mut() {
                last.pieces.push(piece);
            }
        }
    }
    Ok(found)
}

/// Lines through points: "0,0 10,0 10,5".
pub(super) fn points(data: &str, closed: bool) -> Result<Outline, String> {
    let mut text = Letters { data: data.as_bytes(), at: 0 };
    let mut found = Vec::new();
    while text.has_number() {
        let wrong = |at: usize| format!("letter {} of a list of points: a number is missing or wrong", at + 1);
        found.push(text.point().ok_or_else(|| wrong(text.at))?);
    }
    if text.at < data.len() {
        return Err(format!("letter {} of a list of points: a number should stand here", text.at + 1));
    }
    let mut points = found.into_iter();
    Ok(Outline { start: points.next().unwrap_or(Vec2::ZERO), pieces: points.map(Piece::Line).collect(), closed })
}

/// All numbers in a list with spaces or commas; `None` when there is something else in it.
pub(super) fn numbers(data: &str) -> Option<Vec<f64>> {
    let mut text = Letters { data: data.as_bytes(), at: 0 };
    let mut found = Vec::new();
    while text.has_number() {
        found.push(text.number()?);
    }
    (text.at == data.len()).then_some(found)
}

/// A whole ellipse, from its end on x on towards y, which is clockwise in a drawing with y down.
pub(super) fn ellipse(centre: Vec2, rx: f64, ry: f64) -> Outline {
    let (a, b) = (Vec2::new(rx, 0.0), Vec2::new(0.0, ry));
    let start = centre + a;
    Outline { start, pieces: vec![Piece::Round { centre, a, b, from: 0.0, to: TAU, end: start }], closed: true }
}

/// A rectangle whose corners are quarters of an ellipse.
pub(super) fn rectangle(at: Vec2, size: Vec2, radii: [f64; 2]) -> Outline {
    let (rx, ry) = (radii[0].min(size.x / 2.0), radii[1].min(size.y / 2.0));
    let end = at + size;
    if rx <= 0.0 || ry <= 0.0 {
        let corners = [Vec2::new(end.x, at.y), end, Vec2::new(at.x, end.y)];
        return Outline { start: at, pieces: corners.map(Piece::Line).to_vec(), closed: true };
    }
    let start = Vec2::new(at.x + rx, at.y);
    let corner = |centre: Vec2, quarter: f64, end: Vec2| {
        let from = quarter * TAU / 4.0;
        let (a, b) = (Vec2::new(rx, 0.0), Vec2::new(0.0, ry));
        Piece::Round { centre, a, b, from, to: from + TAU / 4.0, end }
    };
    let pieces = vec![
        Piece::Line(Vec2::new(end.x - rx, at.y)),
        corner(Vec2::new(end.x - rx, at.y + ry), -1.0, Vec2::new(end.x, at.y + ry)),
        Piece::Line(Vec2::new(end.x, end.y - ry)),
        corner(Vec2::new(end.x - rx, end.y - ry), 0.0, Vec2::new(end.x - rx, end.y)),
        Piece::Line(Vec2::new(at.x + rx, end.y)),
        corner(Vec2::new(at.x + rx, end.y - ry), 1.0, Vec2::new(at.x, end.y - ry)),
        Piece::Line(Vec2::new(at.x, at.y + ry)),
        corner(Vec2::new(at.x + rx, at.y + ry), 2.0, start),
    ];
    Outline { start, pieces, closed: true }
}
