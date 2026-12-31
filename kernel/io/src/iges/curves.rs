// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves and points.

use super::Reader;
use super::file::Record;
use crate::Error;
use crate::brep::shared::fit;
use crate::brep::shared::wave::Wave;
use crate::step::spline;
use geom::{Curve, Frame, Hyperbola, Parabola, Segment, Spline};
use num::{Matrix, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// A curve can be made of others, but not deeper than this.
pub const DEEP: usize = 20;

/// A piece of a curve with the parameter of the file, which runs from the first number to the second.
#[derive(Clone, Debug)]
pub struct Piece {
    pub wave: Wave,
    pub from: f64,
    pub to: f64,
}

impl Piece {
    pub fn ends(&self) -> [Vec3; 2] {
        [self.from, self.to].map(|t| self.wave.at(t).0)
    }

    pub fn segment(&self) -> Result<Segment, String> {
        self.wave.piece(self.from, self.to)
    }

    /// Only a point.
    fn is_point(&self) -> bool {
        self.from == self.to
    }

    /// The curve that is a surface's own: it ends where the piece does.
    pub fn part(self) -> Wave {
        Wave::Part(Box::new(self.wave), self.from, self.to)
    }
}

fn line(a: Vec3, b: Vec3) -> Piece {
    match (b - a).unit() {
        Some(direction) => {
            let own = Wave::Own(Curve::Line { origin: a, direction });
            Piece { wave: Wave::Scaled(Box::new(own), (b - a).length(), 0.0), from: 0.0, to: 1.0 }
        }
        None => Piece { wave: Wave::Own(Curve::Line { origin: a, direction: Vec3::X }), from: 0.0, to: 0.0 },
    }
}

/// The angles of an arc that runs counter-clockwise from one point to another, all around where they are the same. `far` is
/// how many radii its numbers lie beside 0: so much coarser are their last digits.
fn angles(start: [f64; 2], end: [f64; 2], far: f64) -> (f64, f64) {
    let from = start[1].atan2(start[0]).rem_euclid(TAU);
    let turn = (end[1].atan2(end[0]) - from).rem_euclid(TAU);
    // Rounded numbers of a whole turn can end just before or just behind its beginning
    let least = 1e-10 + 1e-14 * far;
    (from, from + if turn > least && turn < TAU - least { turn } else { TAU })
}

impl Reader<'_> {
    /// The pieces of a curve, one behind the other, without those that are only a point. `outer` moves them after
    /// everything that the file says.
    pub fn curve(&mut self, number: i64, outer: &Matrix) -> Result<Vec<Piece>, Error> {
        let mut pieces = Vec::new();
        self.add_curve(number, outer, 0, &mut pieces)?;
        if pieces.iter().any(|piece: &Piece| !piece.is_point()) {
            pieces.retain(|piece| !piece.is_point());
        }
        Ok(pieces)
    }

    /// A curve that has to be a single piece, such as the one that a surface is made from, and whether its parameter is
    /// that of the file.
    pub fn single(&mut self, number: i64, outer: &Matrix) -> Result<(Piece, bool), Error> {
        let mut pieces = self.curve(number, outer)?;
        if pieces.len() == 1 {
            return Ok((pieces.remove(0), true));
        }
        let wrong = |what: String| self.file.error(number, what);
        let all = pieces.iter().map(Piece::segment).collect::<Result<Vec<_>, _>>().map_err(wrong)?;
        let one = Spline::joined(&all, self.accuracy.max(1e-3)).map_err(|error| wrong(error.to_string()))?;
        let (from, to) = one.domain();
        Ok((Piece { wave: Wave::Own(Curve::Spline(Arc::new(one))), from, to }, false))
    }

    fn add_curve(&mut self, number: i64, outer: &Matrix, depth: usize, out: &mut Vec<Piece>) -> Result<(), Error> {
        if depth > DEEP {
            return Err(self.file.error(number, "a curve that is made of too many others"));
        }
        let record = self.record(number)?;
        let place = self.place(number)?.then(outer);
        let wrong = |what: String| self.file.error(number, what);
        let pieces = match record.kind {
            102 => {
                let count = record.count(0).map_err(wrong)?;
                for i in 1..=count {
                    let part = record.whole(i).map_err(|what| self.file.error(number, what))?;
                    self.add_curve(part, &place, depth + 1, out)?;
                }
                return Ok(());
            }
            130 => vec![self.beside(&record, depth)?],
            _ => plain(&record).map_err(wrong)?,
        };
        for piece in pieces {
            let wave = match place == Matrix::IDENTITY {
                true => piece.wave,
                false => {
                    piece.wave.moved(&place).ok_or_else(|| self.file.error(number, "it is stretched by its place"))?
                }
            };
            out.push(Piece { wave, ..piece });
        }
        Ok(())
    }

    /// A curve beside another one.
    fn beside(&mut self, record: &Record, depth: usize) -> Result<Piece, Error> {
        let wrong = |what: String| self.file.error(record.number, what);
        let base = record.whole(0).map_err(wrong)?;
        if record.whole(1).map_err(wrong)? != 1 {
            return Err(wrong("a curve whose distance to another one changes cannot be read".into()));
        }
        let by = record.number(5).map_err(wrong)?;
        let normal = record.point(9).map_err(wrong)?.unit().ok_or_else(|| wrong("a normal without a length".into()))?;
        let (from, to) = (record.number(12).map_err(wrong)?, record.number(13).map_err(wrong)?);
        let mut pieces = Vec::new();
        self.add_curve(base, &Matrix::IDENTITY, depth + 1, &mut pieces)?;
        let [Piece { wave, .. }] = &pieces[..] else {
            return Err(self.file.error(record.number, "a curve beside one of several pieces cannot be read"));
        };
        // To the side of normal × direction
        Ok(Piece { wave: Wave::Beside(Box::new(wave.clone()), normal, -by), from, to })
    }

    /// Points, or `None` for an entry that is none.
    pub fn points(&mut self, number: i64, outer: &Matrix) -> Result<Option<Vec<Vec3>>, Error> {
        let record = self.record(number)?;
        let points = match (record.kind, record.form) {
            (116, _) => record.point(0).map(|p| vec![p]),
            (106, 1..=3) => copious(&record),
            _ => return Ok(None),
        };
        let place = self.place(number)?.then(outer);
        let points = points.map_err(|what| self.file.error(number, what))?;
        Ok(Some(points.into_iter().map(|p| place.point(p)).collect()))
    }

    /// Whether an entry is a curve that `curve` reads.
    pub fn is_curve(&self, number: i64) -> bool {
        self.file.entries.get(&number).is_some_and(|entry| match entry.kind {
            100 | 102 | 104 | 112 | 126 | 130 => true,
            110 => entry.form == 0,
            106 => matches!(entry.form, 11 | 12 | 13 | 63),
            _ => false,
        })
    }
}

/// The points of a list: flat ones, those in space, and those with a direction each, which is left out.
fn copious(record: &Record) -> Result<Vec<Vec3>, String> {
    let count = record.count(1)?;
    match record.whole(0)? {
        1 => {
            let z = record.number(2)?;
            (0..count).map(|i| Ok(Vec3::new(record.number(3 + 2 * i)?, record.number(4 + 2 * i)?, z))).collect()
        }
        2 => (0..count).map(|i| record.point(2 + 3 * i)).collect(),
        3 => (0..count).map(|i| record.point(2 + 6 * i)).collect(),
        _ => Err("a list of points of a kind that is not known".into()),
    }
}

/// A curve that stands for itself.
fn plain(record: &Record) -> Result<Vec<Piece>, String> {
    Ok(match (record.kind, record.form) {
        (100, _) => {
            let numbers = (0..7).map(|i| record.number(i)).collect::<Result<Vec<_>, _>>()?;
            let origin = Vec3::new(numbers[1], numbers[2], numbers[0]);
            let [start, end] = [3, 5].map(|i| [numbers[i] - origin.x, numbers[i + 1] - origin.y]);
            let radius = start[0].hypot(start[1]);
            if radius <= 0.0 {
                return Err("an arc without a radius".into());
            }
            let (from, to) = angles(start, end, origin.length() / radius);
            let frame = Frame { origin, ..Frame::WORLD };
            vec![Piece { wave: Wave::Own(Curve::Circle { frame, radius }), from, to }]
        }
        (104, _) => vec![conic(record)?],
        (106, 11..=13 | 63) => {
            let points = copious(record)?;
            points.windows(2).map(|two| line(two[0], two[1])).collect()
        }
        (110, 0) => vec![line(record.point(0)?, record.point(3)?)],
        (110, _) => return Err("a line without an end".into()),
        (112, _) => vec![cubic(record)?],
        (126, _) => vec![rational(record)?],
        _ => return Err("this should be a curve".into()),
    })
}

/// A x² + B x y + C y² + D x + E y + F = 0, from one point of it to another.
fn conic(record: &Record) -> Result<Piece, String> {
    let n = (0..11).map(|i| record.number(i)).collect::<Result<Vec<_>, _>>()?;
    let [a, b, c, d, e, f] = [n[0], n[1], n[2], n[3], n[4], n[5]];
    let size = a.abs().max(b.abs()).max(c.abs());
    if size <= 0.0 {
        return Err("a conic without its squares".into());
    }
    let at = |x: f64, y: f64| Vec3::new(x, y, n[6]);
    let (start, end) = (at(n[7], n[8]), at(n[9], n[10]));
    // Turned so that no product of x and y is left
    let turn = 0.5 * b.atan2(a - c);
    let (sin, cos) = turn.sin_cos();
    let (x, y) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
    let along = a * cos * cos + b * cos * sin + c * sin * sin;
    let across = a * sin * sin - b * cos * sin + c * cos * cos;
    let (dx, dy) = (d * cos + e * sin, e * cos - d * sin);
    let flat = |v: Vec3, frame: &Frame| {
        let local = frame.local(v);
        [local.x, local.y]
    };
    if along.abs() <= 1e-9 * size || across.abs() <= 1e-9 * size {
        // One square: k y² + p x + q y + f = 0
        let (k, x, y, p, q) = if along.abs() < across.abs() { (across, x, y, dx, dy) } else { (along, y, -x, dy, -dx) };
        if p == 0.0 {
            return Err("a conic that is only straight lines".into());
        }
        let v = -q / (2.0 * k);
        let u = (k * v * v - f) / p;
        let focal = -p / (4.0 * k);
        let origin = x * u + y * v + Vec3::new(0.0, 0.0, n[6]);
        let x = if focal < 0.0 { -x } else { x };
        let frame = Frame { origin, x, y, z: x.cross(y) };
        let curve = Parabola::new(frame, focal.abs()).map_err(|error| error.to_string())?;
        let [from, to] = [start, end].map(|p| flat(p, &frame)[1]);
        return Ok(Piece { wave: Wave::Parabola(curve), from, to });
    }
    let (u, v) = (-dx / (2.0 * along), -dy / (2.0 * across));
    let rest = along * u * u + across * v * v - f;
    let (first, second) = (rest / along, rest / across);
    let origin = x * u + y * v + Vec3::new(0.0, 0.0, n[6]);
    if first > 0.0 && second > 0.0 {
        let (major, minor) = (first.sqrt(), second.sqrt());
        let frame = Frame { origin, x, y, z: Vec3::Z };
        let [p, q] = [start, end].map(|p| {
            let [x, y] = flat(p, &frame);
            [x / major, y / minor]
        });
        let (from, to) = angles(p, q, origin.length() / major.min(minor));
        return Ok(Piece { wave: Wave::Own(Curve::Ellipse { frame, major, minor }), from, to });
    }
    if first <= 0.0 && second <= 0.0 {
        return Err("a conic without any point".into());
    }
    let (x, y, major, minor) = if first > 0.0 { (x, y, first, -second) } else { (y, -x, second, -first) };
    let side = if (start - origin).dot(x) < 0.0 { -1.0 } else { 1.0 };
    let frame = Frame { origin, x: x * side, y, z: (x * side).cross(y) };
    let curve = Hyperbola::new(frame, major.sqrt(), minor.sqrt()).map_err(|error| error.to_string())?;
    let [from, to] = [start, end].map(|p| (flat(p, &frame)[1] / minor.sqrt()).asinh());
    Ok(Piece { wave: Wave::Hyperbola(curve), from, to })
}

/// The points that pull a piece of degree 3, from its powers.
pub fn pulled(powers: [f64; 4], long: f64) -> [f64; 4] {
    let [a, b, c, d] = [powers[0], powers[1] * long, powers[2] * long * long, powers[3] * long * long * long];
    [a, a + b / 3.0, a + 2.0 * b / 3.0 + c / 3.0, a + b + c + d]
}

/// Knots for pieces of degree 3 that need not pass smoothly into each other.
pub fn thirds(breaks: &[f64]) -> Vec<f64> {
    let last = breaks.len() - 1;
    let times = |i: usize| if i == 0 || i == last { 4 } else { 3 };
    breaks.iter().enumerate().flat_map(|(i, &t)| std::iter::repeat_n(t, times(i))).collect()
}

/// Pieces of degree 3, each with its powers for x, y and z.
fn cubic(record: &Record) -> Result<Piece, String> {
    let count = record.count(3)?;
    if count == 0 {
        return Err("a spline without a piece".into());
    }
    let breaks = (0..=count).map(|i| record.number(4 + i)).collect::<Result<Vec<_>, _>>()?;
    let mut points = Vec::with_capacity(3 * count + 1);
    for piece in 0..count {
        let mut axes = [[0.0; 4]; 3];
        for (axis, pulls) in axes.iter_mut().enumerate() {
            let first = 5 + count + 12 * piece + 4 * axis;
            let powers = [
                record.number(first)?,
                record.number(first + 1)?,
                record.number(first + 2)?,
                record.number(first + 3)?,
            ];
            *pulls = pulled(powers, breaks[piece + 1] - breaks[piece]);
        }
        let own = (0..4).map(|i| Vec3::new(axes[0][i], axes[1][i], axes[2][i]));
        points.extend(own.skip(usize::from(piece > 0)));
    }
    let spline = Spline { degree: 3, knots: thirds(&breaks), points, weights: Vec::new() };
    spline.check()?;
    Ok(Piece { wave: Wave::Own(Curve::Spline(Arc::new(spline))), from: breaks[0], to: breaks[count] })
}

fn rational(record: &Record) -> Result<Piece, String> {
    let (count, degree) = (record.count(0)? + 1, record.count(1)?);
    let list =
        |first: usize, count: usize| (first..first + count).map(|i| record.number(i)).collect::<Result<Vec<_>, _>>();
    let knots = list(6, count + degree + 1)?;
    let at = 6 + knots.len();
    let weights = spline::weights(list(at, count)?, count)?;
    let points = (0..count).map(|i| record.point(at + count + 3 * i)).collect::<Result<Vec<_>, _>>()?;
    let spline = Spline { degree, knots, points, weights };
    spline.check()?;
    let end = at + 4 * count;
    let (from, to) = (record.number(end)?, record.number(end + 1)?);
    let (first, last) = spline.domain();
    // Without a range it is the whole curve
    let (from, to) = if from == to { (first, last) } else { (from.clamp(first, last), to.clamp(first, last)) };
    Ok(Piece { wave: Wave::Own(Curve::Spline(Arc::new(spline))), from, to })
}

/// A piece whose parameter is its length: a line and an arc have that already but for a factor.
pub fn by_length(piece: Piece) -> Result<Piece, String> {
    if let Wave::Own(Curve::Line { .. } | Curve::Circle { .. }) = piece.wave.shape() {
        return Ok(piece);
    }
    let segment = piece.segment()?;
    let whole = segment.length();
    let at = |length: f64| {
        let t = if length >= whole { segment.end } else { segment.at_length(length).ok()? };
        let [p, way, _] = segment.curve.derivatives(t);
        let way = way.unit()?;
        Some((p, if segment.end < segment.start { -way } else { way }))
    };
    let stops: Vec<f64> = (0..=16).map(|i| whole * f64::from(i) / 16.0).collect();
    let spline = fit::through(&at, &stops, &|a, b| (a - b).length() <= 1e-7)
        .ok_or("a curve that cannot be followed by its length")?;
    Ok(Piece { wave: Wave::Own(Curve::Spline(Arc::new(spline))), from: 0.0, to: whole })
}
