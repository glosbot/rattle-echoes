// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A page as a DXF file of AutoCAD 2000 (AC1015), ASCII, in millimetres, in the model space.
//!
//! Each pen is a layer with its linetype and lineweight. Curves stay what they are: `LINE`, `CIRCLE`, `ARC`,
//! `ELLIPSE` and `SPLINE` with its knots and weights. Black areas are solid `HATCH` entities, words are `TEXT` with
//! height, angle and alignment on the layer of thin lines; characters beyond ASCII are written as `%%c`, `%%d`, `%%p`
//! or `\U+XXXX`. The height of the text is that of the words; its letters are those of the program that shows it, so
//! its width is not that of the letters of this crate.

use crate::ink::{Anchor, Page, Pen, Words};
use crate::write::dxf_frame::{self as frame, Handles, Tags};
use crate::write::shape::{self, Arc, Shape};
use geom::Spline;
use num::{Result, Vec2};
use std::f64::consts::{PI, TAU};

/// The file of a page. It refuses what [`svg::write`](crate::svg::write) refuses.
pub fn write(page: &Page) -> Result<Vec<u8>> {
    let checked = shape::check(page)?;
    let mut tags = Tags::new();
    let handles = Handles::new(&mut tags);
    frame::header(&mut tags, page, &escape(&page.title));
    frame::tables(&mut tags, page, &handles);
    frame::blocks(&mut tags, &handles);
    tags.tags(&[(0, "SECTION"), (2, "ENTITIES")]);
    let owner = &handles.model;
    for (pen, shapes) in &checked.pens {
        shapes.iter().for_each(|shape| entity(&mut tags, owner, pen.name(), shape));
    }
    for borders in &checked.fills {
        hatch(&mut tags, owner, borders);
    }
    for (words, _) in &checked.words {
        text(&mut tags, owner, words);
    }
    tags.tag(0, "ENDSEC");
    frame::objects(&mut tags, page, &handles);
    Ok(tags.out.into_bytes())
}

/// The beginning of an entity, up to its own class.
fn begin(tags: &mut Tags, owner: &str, layer: &str, kind: &str, class: &str) {
    let handle = tags.handle();
    tags.tags(&[(0, kind), (5, &handle), (330, owner), (100, "AcDbEntity"), (8, layer), (100, class)]);
}

/// The axes of an arc as DXF wants them: the longer one first, and the other one a quarter turn from it
/// counter-clockwise. With them the arc runs counter-clockwise from the first angle to the second, in radians.
fn counter_clockwise(arc: &Arc) -> (Vec2, f64, f64, f64) {
    let (mut u, mut v, mut from) = (arc.u, arc.v, arc.from);
    if v.length() > u.length() * (1.0 + 1e-12) {
        (u, v, from) = (v, -u, from - PI / 2.0);
    }
    // In a mirrored frame the angle runs the other way
    let mirror = if u.x * v.y - u.y * v.x < 0.0 { -1.0 } else { 1.0 };
    let (one, two) = (from * mirror, (from + arc.sweep) * mirror);
    let (start, end) = if one <= two { (one, two) } else { (two, one) };
    let turned = start.rem_euclid(TAU);
    let ratio = v.length() / u.length();
    (u, ratio, turned, if arc.whole() { turned + TAU } else { turned + (end - start) })
}

/// The angle of a direction, in degrees from 0 to 360.
fn degrees(v: Vec2) -> f64 {
    v.y.atan2(v.x).to_degrees().rem_euclid(360.0)
}

fn entity(tags: &mut Tags, owner: &str, layer: &str, shape: &Shape) {
    match shape {
        Shape::Line(a, b) => {
            begin(tags, owner, layer, "LINE", "AcDbLine");
            tags.point(10, a.x, a.y);
            tags.point(11, b.x, b.y);
        }
        Shape::Arc(arc) if arc.round() => {
            let radius = arc.radii().0;
            let kind = if arc.whole() { "CIRCLE" } else { "ARC" };
            begin(tags, owner, layer, kind, "AcDbCircle");
            tags.point(10, arc.centre.x, arc.centre.y);
            tags.real(40, radius);
            if !arc.whole() {
                let (a, b) = shape.ends();
                let (from, to) = if arc.counter_clockwise() { (a, b) } else { (b, a) };
                tags.tag(100, "AcDbArc");
                tags.real(50, degrees(from - arc.centre));
                tags.real(51, degrees(to - arc.centre));
            }
        }
        Shape::Arc(arc) => {
            let (major, ratio, start, end) = counter_clockwise(arc);
            begin(tags, owner, layer, "ELLIPSE", "AcDbEllipse");
            tags.point(10, arc.centre.x, arc.centre.y);
            tags.point(11, major.x, major.y);
            tags.tags(&[(210, "0"), (220, "0"), (230, "1")]);
            tags.real(40, ratio);
            // A whole ellipse runs from 0 to 2π
            let (start, end) = if arc.whole() { (0.0, TAU) } else { (start, end) };
            tags.tag(41, format!("{start:.12}"));
            tags.tag(42, format!("{end:.12}"));
        }
        Shape::Spline(spline) => {
            begin(tags, owner, layer, "SPLINE", "AcDbSpline");
            tags.tags(&[(210, "0"), (220, "0"), (230, "1")]);
            // Flat, and with weights when it has them
            tags.tag(70, if spline.weights.is_empty() { 8 } else { 12 });
            tags.tag(71, spline.degree);
            tags.tag(72, spline.knots.len());
            tags.tag(73, spline.points.len());
            tags.tags(&[(74, "0"), (42, "0.0000000001"), (43, "0.0000000001")]);
            nurbs(tags, spline, true);
        }
    }
}

/// The knots, weights and points of a spline, in all their digits. `z` adds the third coordinate of the points.
fn nurbs(tags: &mut Tags, spline: &Spline, z: bool) {
    spline.knots.iter().for_each(|knot| tags.tag(40, knot));
    if z {
        spline.weights.iter().for_each(|weight| tags.tag(41, weight));
    }
    for (i, p) in spline.points.iter().enumerate() {
        tags.real(10, p.x);
        tags.real(20, p.y);
        if z {
            tags.real(30, 0.0);
        } else if let Some(weight) = spline.weights.get(i) {
            tags.tag(42, weight);
        }
    }
}

/// An arc of an ellipse as a rational spline of degree 2, exact: pieces of a quarter turn at most.
fn rational(arc: &Arc) -> Spline {
    let count = (arc.sweep.abs() / (PI / 2.0)).ceil().max(1.0) as usize;
    let each = arc.sweep / count as f64;
    let middle = (each / 2.0).cos();
    let lift = |p: Vec2| num::Vec3::new(p.x, p.y, 0.0);
    let mut points = vec![lift(arc.point(arc.from))];
    let mut weights = vec![1.0];
    let mut knots = vec![0.0; 3];
    for i in 0..count {
        let from = arc.from + each * i as f64;
        let mid = arc.point(from + each / 2.0);
        // The point where the tangents of both ends meet
        points.push(lift(arc.centre + (mid - arc.centre) / middle));
        points.push(lift(arc.point(from + each)));
        weights.extend([middle, 1.0]);
        knots.extend([(i + 1) as f64; 2]);
    }
    knots.push(count as f64);
    Spline { degree: 2, knots, points, weights }
}

/// A solid fill. The borders are lists of edges: lines, arcs of circles, and splines for all else.
fn hatch(tags: &mut Tags, owner: &str, borders: &[Vec<Shape>]) {
    begin(tags, owner, Pen::Thin.name(), "HATCH", "AcDbHatch");
    tags.point(10, 0.0, 0.0);
    tags.tags(&[(210, "0"), (220, "0"), (230, "1"), (2, "SOLID"), (70, "1"), (71, "0")]);
    tags.tag(91, borders.len());
    for (i, border) in borders.iter().enumerate() {
        // The first border is the outer one
        tags.tag(92, u8::from(i == 0));
        tags.tag(93, border.len());
        for shape in border {
            match shape {
                Shape::Line(a, b) => {
                    tags.tag(72, 1);
                    tags.real(10, a.x);
                    tags.real(20, a.y);
                    tags.real(11, b.x);
                    tags.real(21, b.y);
                }
                Shape::Arc(arc) if arc.round() => {
                    tags.tag(72, 2);
                    tags.real(10, arc.centre.x);
                    tags.real(20, arc.centre.y);
                    tags.real(40, arc.radii().0);
                    let ccw = arc.counter_clockwise();
                    let from = degrees(shape.ends().0 - arc.centre);
                    // The angles of a clockwise edge are counted clockwise too
                    let from = if ccw { from } else { (360.0 - from).rem_euclid(360.0) };
                    tags.real(50, from);
                    tags.real(51, from + arc.sweep.abs().to_degrees());
                    tags.tag(73, u8::from(ccw));
                }
                Shape::Arc(arc) => spline_edge(tags, &rational(arc)),
                Shape::Spline(spline) => spline_edge(tags, spline),
            }
        }
        tags.tag(97, 0);
    }
    tags.tags(&[(75, "0"), (76, "1"), (98, "0")]);
}

fn spline_edge(tags: &mut Tags, spline: &Spline) {
    tags.tag(72, 4);
    tags.tag(94, spline.degree);
    tags.tag(73, u8::from(!spline.weights.is_empty()));
    tags.tag(74, 0);
    tags.tag(95, spline.knots.len());
    tags.tag(96, spline.points.len());
    nurbs(tags, spline, false);
}

/// Text in ASCII, with the codes of DXF for the rest.
fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '⌀' => out.push_str("%%c"),
            '°' => out.push_str("%%d"),
            '±' => out.push_str("%%p"),
            '%' => out.push_str("%%%"),
            '^' => out.push_str("^ "),
            ' '..='~' if c != '\\' => out.push(c),
            _ => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    out.push_str(&format!("\\U+{unit:04X}"));
                }
            }
        }
    }
    out
}

fn text(tags: &mut Tags, owner: &str, words: &Words) {
    begin(tags, owner, Pen::Thin.name(), "TEXT", "AcDbText");
    tags.point(10, words.at.x, words.at.y);
    tags.real(40, words.height);
    tags.tag(1, escape(&words.text));
    tags.real(50, words.angle.to_degrees());
    tags.tag(7, "Standard");
    let align = match words.anchor {
        Anchor::Left => 0,
        Anchor::Middle => 1,
        Anchor::Right => 2,
    };
    if align != 0 {
        tags.tag(72, align);
        tags.point(11, words.at.x, words.at.y);
    }
    tags.tag(100, "AcDbText");
}
