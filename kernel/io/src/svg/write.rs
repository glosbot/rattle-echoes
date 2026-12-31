// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Writing curves as an SVG file.

use super::path::is_far;
use super::{Drawn, Rule, Svg};
use crate::Error;
use crate::text::decimal;
use crate::xml::xml;
use geom::{Curve, Segment, Spline};
use num::{Vec2, Vec3};
use std::f64::consts::PI;

/// The longest arc that one command draws. Near half a turn the last digit of a radius moves the centre a lot.
const LONGEST: f64 = 2.0 * PI / 3.0;
/// How far a Bézier curve may lie from a curve that is none, in millimetres.
const NEAR: f64 = 0.001;
/// So often a curve is halved at most until that is so.
const DEEPEST: usize = 20;

/// A file of the shapes, in millimetres. Lines, arcs of circles and ellipses, and splines without weights up to the third
/// degree are exact to a millionth of a millimetre; other splines become Bézier curves within 0.001 mm.
///
/// Without a size the page is as large as the shapes, with the widest line around them; what lies elsewhere than at the
/// origin comes back there, because the file says so.
pub fn write(svg: &Svg) -> Result<Vec<u8>, Error> {
    let wrong = |shape: &Drawn, what: &str| Error::new(&shape.name, what);
    let mut corners: Option<[Vec2; 2]> = svg.size.map(|size| [Vec2::ZERO, size]);
    if svg.shapes.iter().all(|shape| shape.paths.is_empty()) {
        return Err(Error::new(&svg.name, "there is nothing to write"));
    }
    if svg.size.is_none() {
        for shape in &svg.shapes {
            for piece in shape.paths.iter().flat_map(|path| &path.pieces) {
                check(piece).map_err(|what| wrong(shape, &what))?;
                grow(&mut corners, piece, shape.stroke.map_or(0.0, |_| shape.width / 2.0));
            }
        }
    }
    let [low, high] = corners.unwrap_or([Vec2::ZERO; 2]);
    let size = high - low;
    if !(size.x > 1e-6 && size.y > 1e-6 && size.length() < 1e8) {
        return Err(Error::new(&svg.name, "the page has no size, or one of a hundred kilometres"));
    }
    // Some programs take the upper left corner of a page for the origin, whatever the file says, so that is where it is
    let origin = Vec3::new(low.x, high.y, 0.0);
    let mut bodies = Vec::new();
    for shape in &svg.shapes {
        let mut path = Pen { out: Vec::new(), origin };
        for outline in &shape.paths {
            let first = outline.pieces.first().ok_or_else(|| wrong(shape, "a path without curves"))?;
            path.put(b"M", &[first.start_point()]);
            for (i, piece) in outline.pieces.iter().enumerate() {
                let gap = |next: &Segment| (next.start_point() - piece.end_point()).length();
                if outline.pieces.get(i + 1).is_some_and(|next| gap(next) > 1e-5) {
                    return Err(wrong(shape, "the curves of a path do not hang together"));
                }
                draw(&mut path, piece).map_err(|what| wrong(shape, &what))?;
            }
            if outline.closed {
                path.out.push(b'Z');
            }
        }
        bodies.push(path.out);
    }
    let mut out =
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"".to_vec();
    let numbers = |out: &mut Vec<u8>, numbers: &[f64]| {
        for (i, number) in numbers.iter().enumerate() {
            if i > 0 {
                out.push(b' ');
            }
            decimal(out, *number, 9);
        }
    };
    numbers(&mut out, &[size.x]);
    out.extend_from_slice(b"mm\" height=\"");
    numbers(&mut out, &[size.y]);
    out.extend_from_slice(b"mm\" viewBox=\"");
    numbers(&mut out, &[0.0, 0.0, size.x, size.y]);
    out.extend_from_slice(b"\">\n");
    if !svg.name.is_empty() {
        out.extend_from_slice(format!("<title>{}</title>\n", xml(&svg.name)).as_bytes());
    }
    let mut layer = "";
    for (shape, path) in svg.shapes.iter().zip(bodies) {
        if shape.layer != layer {
            if !layer.is_empty() {
                out.extend_from_slice(b"</g>\n");
            }
            layer = &shape.layer;
            if !layer.is_empty() {
                out.extend_from_slice(format!("<g id=\"{}\">\n", xml(layer)).as_bytes());
            }
        }
        out.extend_from_slice(b"<path");
        if !shape.name.is_empty() {
            out.extend_from_slice(format!(" id=\"{}\"", xml(&shape.name)).as_bytes());
        }
        paint(&mut out, "fill", shape.fill);
        if shape.rule == Rule::EvenOdd {
            out.extend_from_slice(b" fill-rule=\"evenodd\"");
        }
        if shape.stroke.is_some() {
            paint(&mut out, "stroke", shape.stroke);
            out.extend_from_slice(b" stroke-width=\"");
            numbers(&mut out, &[shape.width]);
            out.push(b'"');
        }
        out.extend_from_slice(b" d=\"");
        out.extend(path);
        out.extend_from_slice(b"\"/>\n");
    }
    if !layer.is_empty() {
        out.extend_from_slice(b"</g>\n");
    }
    out.extend_from_slice(b"</svg>\n");
    Ok(out)
}

fn paint(out: &mut Vec<u8>, name: &str, colour: Option<[u8; 4]>) {
    let text = match colour {
        None => format!(" {name}=\"none\""),
        Some([r, g, b, 255]) => format!(" {name}=\"#{r:02x}{g:02x}{b:02x}\""),
        Some([r, g, b, a]) => {
            format!(" {name}=\"#{r:02x}{g:02x}{b:02x}\" {name}-opacity=\"{}\"", f64::from(a) / 255.0)
        }
    };
    out.extend_from_slice(text.as_bytes());
}

/// The text of a path that is being written.
struct Pen {
    out: Vec<u8>,
    /// The upper left corner of the page.
    origin: Vec3,
}

impl Pen {
    /// A command with its points, y down.
    fn put(&mut self, command: &[u8], points: &[Vec3]) {
        self.out.extend_from_slice(command);
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                self.out.push(b' ');
            }
            decimal(&mut self.out, p.x - self.origin.x, 9);
            self.out.push(b',');
            decimal(&mut self.out, self.origin.y - p.y, 9);
        }
    }
}

fn draw(out: &mut Pen, piece: &Segment) -> Result<(), String> {
    let (frame, major, minor) = match &piece.curve {
        Curve::Line { .. } => {
            out.put(b"L", &[piece.end_point()]);
            return check(piece);
        }
        Curve::Circle { frame, radius } => (frame, *radius, *radius),
        Curve::Ellipse { frame, major, minor } => (frame, *major, *minor),
        Curve::Spline(_) => {
            check(piece)?;
            let whole = piece.to_spline();
            for spline in whole.beziers().map_err(|error| error.to_string())? {
                free(out, &spline)?;
            }
            return Ok(());
        }
    };
    if frame.x.z.abs() > 1e-9 || frame.y.z.abs() > 1e-9 {
        return Err("a curve does not lie in the plane of x and y".into());
    }
    check(piece)?;
    let turn = piece.end - piece.start;
    let parts = (turn.abs() / LONGEST).ceil().max(1.0) as usize;
    let angle = -frame.x.y.atan2(frame.x.x).to_degrees();
    // Counter-clockwise from above is clockwise in a file, where y goes down: the sweep 0
    let sweep = u8::from((turn > 0.0) != (frame.z.z > 0.0));
    for i in 1..=parts {
        let end = piece.curve.point(piece.start + turn * i as f64 / parts as f64);
        out.out.push(b'A');
        for number in [major, minor, angle] {
            decimal(&mut out.out, number, 9);
            out.out.push(b' ');
        }
        out.out.extend_from_slice(format!("0 {sweep} ").as_bytes());
        out.put(b"", &[end]);
    }
    Ok(())
}

fn check(piece: &Segment) -> Result<(), String> {
    let ends = [piece.start_point(), piece.end_point()];
    if is_far(piece) {
        return Err("a curve goes farther away than ten kilometres".into());
    }
    if ends.iter().any(|p| p.z.abs() > 1e-5) {
        return Err("a curve does not lie in the plane of x and y".into());
    }
    Ok(())
}

/// One Bézier curve: as it is, or as several of the third degree that lie near it.
fn free(out: &mut Pen, spline: &Spline) -> Result<(), String> {
    if spline.points.iter().any(|p| p.z.abs() > 1e-5) {
        return Err("a curve does not lie in the plane of x and y".into());
    }
    let is_even = spline.weights.iter().all(|weight| *weight == spline.weights[0]);
    match (is_even, spline.degree) {
        (true, 1) => out.put(b"L", &spline.points[1..]),
        (true, 2) => out.put(b"Q", &spline.points[1..]),
        (true, 3) => out.put(b"C", &spline.points[1..]),
        _ => {
            let (low, high) = spline.domain();
            let mut left = vec![(low, high, 0)];
            while let Some((from, to, depth)) = left.pop() {
                let third = (to - from) / 3.0;
                let ([a, da, _], [d, dd, _]) = (spline.derivatives(from), spline.derivatives(to));
                let (b, c) = (a + da * third, d - dd * third);
                let is_near = (1..8).all(|i| {
                    let t = f64::from(i) / 8.0;
                    let s = 1.0 - t;
                    let p = a * (s * s * s) + b * (3.0 * s * s * t) + c * (3.0 * s * t * t) + d * (t * t * t);
                    // Half of what is allowed, because there are places between these seven
                    (p - spline.point(from + (to - from) * t)).length() <= NEAR / 2.0
                });
                if is_near {
                    out.put(b"C", &[b, c, d]);
                } else if depth >= DEEPEST {
                    return Err("a curve cannot be written with Bezier curves".into());
                } else {
                    let middle = f64::midpoint(from, to);
                    left.push((middle, to, depth + 1));
                    left.push((from, middle, depth + 1));
                }
            }
        }
    }
    Ok(())
}

/// Makes the corners of a box hold a curve, with some room around it.
fn grow(corners: &mut Option<[Vec2; 2]>, piece: &Segment, room: f64) {
    let (low, high) = piece.to_spline().bounds();
    let [a, b] =
        corners.unwrap_or([Vec2::new(f64::INFINITY, f64::INFINITY), Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY)]);
    *corners = Some([
        Vec2::new(a.x.min(low.x - room), a.y.min(low.y - room)),
        Vec2::new(b.x.max(high.x + room), b.y.max(high.y + room)),
    ]);
}
