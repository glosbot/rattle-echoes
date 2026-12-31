// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A curve of a page as the writers need it: flat, checked, and walked from its start to its end.

use crate::ink::{Ink, Page, Pen, Words};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// The largest coordinate on a page, in millimetres: beyond it six places behind the point mean nothing.
const FARTHEST: f64 = 1e9;
/// How far from the plane z = 0 a curve may lie, in millimetres.
const FLAT: f64 = 1e-6;
/// How far a Bézier curve may be from what it stands for, in millimetres, at the places that are measured. Half of the
/// 0.001 mm that the writers promise, so that it also holds between these places.
const NEAR: f64 = 0.0005;
/// At so many places of a piece the distance is measured.
const PLACES: u32 = 32;
/// So many Bézier curves stand for one spline at most.
const MOST: usize = 20_000;

/// An arc of an ellipse: the point at t is `centre + u cos t + v sin t` for t from `from` to `from + sweep`. u and v
/// stand at right angles; they turn clockwise when the arc's frame is mirrored.
#[derive(Clone, Copy, Debug)]
pub struct Arc {
    pub centre: Vec2,
    pub u: Vec2,
    pub v: Vec2,
    pub from: f64,
    /// Below 0 when the arc runs against t. Never more than a whole turn.
    pub sweep: f64,
}

impl Arc {
    pub fn point(&self, t: f64) -> Vec2 {
        let (sin, cos) = t.sin_cos();
        self.centre + self.u * cos + self.v * sin
    }

    pub fn velocity(&self, t: f64) -> Vec2 {
        let (sin, cos) = t.sin_cos();
        self.v * cos - self.u * sin
    }

    /// Whether the arc runs counter-clockwise on the page.
    pub fn counter_clockwise(&self) -> bool {
        (self.u.x * self.v.y - self.u.y * self.v.x) * self.sweep > 0.0
    }

    /// Whether it is a whole turn.
    pub fn whole(&self) -> bool {
        self.sweep.abs() >= TAU - 1e-12
    }

    /// The larger and the smaller radius.
    pub fn radii(&self) -> (f64, f64) {
        (self.u.length(), self.v.length())
    }

    /// Equal radii.
    pub fn round(&self) -> bool {
        let (a, b) = self.radii();
        (a - b).abs() <= 1e-9 * a.max(b)
    }
}

/// A curve of a page.
#[derive(Clone, Debug)]
pub enum Shape {
    Line(Vec2, Vec2),
    Arc(Arc),
    /// Only the piece that is drawn, from its first to its last parameter.
    Spline(Spline),
}

/// The four points of a cubic Bézier curve.
pub type Cubic = [Vec2; 4];

fn flat(p: Vec3) -> Result<Vec2> {
    if !(p.x.abs() <= FARTHEST && p.y.abs() <= FARTHEST && p.z.abs() <= FARTHEST) {
        return Err(Error::argument("a drawing has a number that is not finite or beyond 1e9 mm"));
    }
    if p.z.abs() > FLAT {
        return Err(Error::argument("a curve of a drawing does not lie in the plane z = 0"));
    }
    Ok(Vec2::new(p.x, p.y))
}

fn round_arc(frame: &Frame, major: f64, minor: f64, segment: &Segment) -> Result<Arc> {
    if !(major > 0.0 && minor > 0.0) {
        return Err(Error::argument("a circle or an ellipse of a drawing needs radii above 0"));
    }
    let centre = flat(frame.origin)?;
    let along = |direction: Vec3, radius: f64| Ok::<_, Error>(flat(frame.origin + direction * radius)? - centre);
    let sweep = segment.end - segment.start;
    Ok(Arc {
        centre,
        u: along(frame.x, major)?,
        v: along(frame.y, minor)?,
        from: segment.start % TAU,
        sweep: sweep.clamp(-TAU, TAU),
    })
}

/// An arc that has no length to speak of is the point where it stands: some formats would read it as a whole circle.
fn arc_shape(arc: Arc) -> Shape {
    let (major, minor) = arc.radii();
    if arc.sweep.abs() * major.max(minor) <= 1e-9 {
        let p = arc.point(arc.from);
        return Shape::Line(p, p);
    }
    Shape::Arc(arc)
}

/// The shape of a curve. An argument when a number is not finite or the curve leaves the plane z = 0.
pub fn shape(segment: &Segment) -> Result<Shape> {
    if !(segment.start.is_finite() && segment.end.is_finite()) {
        return Err(Error::argument("a curve of a drawing has a parameter that is not finite"));
    }
    match &segment.curve {
        Curve::Line { .. } => Ok(Shape::Line(flat(segment.start_point())?, flat(segment.end_point())?)),
        Curve::Circle { frame, radius } => Ok(arc_shape(round_arc(frame, *radius, *radius, segment)?)),
        Curve::Ellipse { frame, major, minor } => Ok(arc_shape(round_arc(frame, *major, *minor, segment)?)),
        Curve::Spline(spline) => {
            spline.check().map_err(Error::argument)?;
            for &p in &spline.points {
                flat(p)?;
            }
            let (first, last) = spline.domain();
            let (from, to) = (segment.start.min(segment.end), segment.start.max(segment.end));
            let room = 1e-9 * (last - first);
            if from < first - room || to > last + room {
                return Err(Error::argument("a piece of a spline reaches beyond its ends"));
            }
            let (from, to) = (from.max(first), to.min(last));
            if to - from <= room {
                let p = flat(spline.point(from))?;
                return Ok(Shape::Line(p, p));
            }
            let piece = spline.piece(from, to);
            let piece = if segment.end < segment.start { piece.reversed() } else { piece };
            Ok(Shape::Spline(piece))
        }
    }
}

impl Shape {
    /// Where the curve begins and where it ends.
    pub fn ends(&self) -> (Vec2, Vec2) {
        match self {
            Shape::Line(a, b) => (*a, *b),
            Shape::Arc(arc) => (arc.point(arc.from), arc.point(arc.from + arc.sweep)),
            Shape::Spline(s) => {
                let (first, last) = s.domain();
                let at = |t| {
                    let p = s.point(t);
                    Vec2::new(p.x, p.y)
                };
                (at(first), at(last))
            }
        }
    }
}

/// The Bézier curves of a spline, one after the other. Exact when the spline is not rational and its degree is at most
/// 3; otherwise within 0.001 mm.
pub fn spline_cubics(spline: &Spline) -> Result<Vec<Cubic>> {
    let pieces = spline.beziers()?;
    let two = |p: Vec3| Vec2::new(p.x, p.y);
    let mut found = Vec::new();
    if spline.weights.is_empty() && spline.degree <= 3 {
        for piece in pieces {
            let p = piece.raised(3).points;
            match p.as_slice() {
                &[a, b, c, d] => found.push([two(a), two(b), two(c), two(d)]),
                _ => return Err(Error::broken("a Bézier piece of degree 3 has not 4 points")),
            }
        }
        return Ok(found);
    }
    for piece in &pieces {
        let (first, last) = piece.domain();
        let at = |t: f64| {
            let [p, d, _] = piece.derivatives(t);
            (two(p), two(d))
        };
        approximate(&at, first, last, &mut found)?;
    }
    Ok(found)
}

/// Cubic curves through the ends of a curve with its directions there, halved until the measured distance is small.
fn approximate(at: &dyn Fn(f64) -> (Vec2, Vec2), from: f64, to: f64, out: &mut Vec<Cubic>) -> Result<()> {
    let mut open = vec![(from, to, 0)];
    while let Some((from, to, depth)) = open.pop() {
        let ((a, da), (b, db)) = (at(from), at(to));
        let third = (to - from) / 3.0;
        let cubic = [a, a + da * third, b - db * third, b];
        let near = (1..PLACES).all(|i| {
            let s = f64::from(i) / f64::from(PLACES);
            (cubic_point(&cubic, s) - at(from + (to - from) * s).0).length() <= NEAR
        });
        if near {
            out.push(cubic);
        } else if depth < 30 && out.len() + open.len() < MOST {
            let middle = (from + to) / 2.0;
            open.push((middle, to, depth + 1));
            open.push((from, middle, depth + 1));
        } else {
            return Err(Error::limit("a curve cannot be written as Bézier curves within 0.001 mm"));
        }
    }
    Ok(())
}

/// The point of a cubic Bézier curve at s from 0 to 1.
pub fn cubic_point(c: &Cubic, s: f64) -> Vec2 {
    let r = 1.0 - s;
    c[0] * (r * r * r) + c[1] * (3.0 * r * r * s) + c[2] * (3.0 * r * s * s) + c[3] * (s * s * s)
}

/// Bézier curves for an arc, within 0.001 mm: pieces of a quarter turn at most, and shorter for large radii.
pub fn arc_cubics(arc: &Arc) -> Vec<Cubic> {
    let (major, minor) = arc.radii();
    let radius = major.max(minor);
    // A quarter circle of this kind leaves the circle by 0.00027 of its radius, and that falls with the sixth power
    let quarter = std::f64::consts::FRAC_PI_2;
    let step = quarter * (NEAR / (0.000_273 * radius)).powf(1.0 / 6.0).min(1.0);
    let count = (arc.sweep.abs() / step).ceil().max(1.0) as u32;
    let each = arc.sweep / f64::from(count);
    let handle = 4.0 / 3.0 * (each / 4.0).tan();
    (0..count)
        .map(|i| {
            let from = arc.from + each * f64::from(i);
            let to = from + each;
            let (a, b) = (arc.point(from), arc.point(to));
            [a, a + arc.velocity(from) * handle, b - arc.velocity(to) * handle, b]
        })
        .collect()
}

/// The strokes, the words and the areas of a page that were checked, ready to be written.
pub struct Checked<'a> {
    /// For each pen that has lines, in the order of [`Pen::ALL`].
    pub pens: Vec<(Pen, Vec<Shape>)>,
    /// The borders of each black area.
    pub fills: Vec<Vec<Vec<Shape>>>,
    /// The words with the lines and arcs of their letters.
    pub words: Vec<(&'a Words, Vec<Shape>)>,
}

/// Checks a page: it has a size, all numbers are finite, curves lie flat, borders are closed, words have their
/// letters, and the title is one line.
pub fn check(page: &Page) -> Result<Checked<'_>> {
    let good = |x: f64| x > 0.0 && x <= FARTHEST;
    if !(good(page.size.x) && good(page.size.y)) {
        return Err(Error::argument("a page needs a width and a height above 0"));
    }
    if !good(page.group) {
        return Err(Error::argument("the width of the wide lines of a page is above 0"));
    }
    if page.title.chars().any(char::is_control) {
        return Err(Error::argument("the title of a page is one line without control characters"));
    }
    let Ink { strokes, words, fills } = &page.ink;
    let mut pens = Vec::new();
    for pen in Pen::ALL {
        let shapes: Vec<Shape> =
            strokes.iter().filter(|s| s.pen == pen).map(|s| shape(&s.curve)).collect::<Result<_>>()?;
        if !shapes.is_empty() {
            pens.push((pen, shapes));
        }
    }
    let mut areas = Vec::new();
    for fill in fills {
        let mut borders = Vec::new();
        for border in &fill.borders {
            let shapes: Vec<Shape> = border.iter().map(shape).collect::<Result<_>>()?;
            let next = shapes.iter().cycle().skip(1);
            if shapes.is_empty() || shapes.iter().zip(next).any(|(a, b)| (a.ends().1 - b.ends().0).length() > 1e-6) {
                return Err(Error::argument("the border of a black area is not closed"));
            }
            borders.push(shapes);
        }
        if borders.is_empty() {
            return Err(Error::argument("a black area has no border"));
        }
        areas.push(borders);
    }
    let mut lettered = Vec::new();
    for word in words {
        let letters = crate::font::strokes(word)?;
        lettered.push((word, letters.iter().map(shape).collect::<Result<_>>()?));
    }
    Ok(Checked { pens, fills: areas, words: lettered })
}

/// A number with at most six places behind the point, without zeros at its end.
pub fn number(x: f64) -> String {
    let mut text = format!("{x:.6}");
    if text.contains('.') {
        let kept = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(kept);
    }
    if text == "-0" {
        text = "0".into();
    }
    text
}
