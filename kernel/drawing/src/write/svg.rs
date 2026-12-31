// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A page as SVG 1.1. The unit is the millimetre, and y is turned over, since SVG counts it downwards.
//!
//! The lines of each pen stand in a group whose `class` is the name of the pen, in the order of [`Pen::ALL`](crate::Pen).
//! Each curve is one element: `line`, or `path` with arcs of circles and ellipses, and cubic Bézier curves for splines
//! (exact for splines without weights up to degree 3, otherwise within 0.001 mm). Words are drawn with the letters of
//! the crate, and the group of each line of words carries its text as `aria-label` and `title`, so that a program can
//! find it. The paper is a white rectangle.

use crate::ink::{Page, Pen};
use crate::write::shape::{self, Arc, Shape, number};
use num::{Result, Vec2};
use std::f64::consts::PI;
use std::fmt::Write;

/// The longest arc that one command draws: with arcs below half a turn there is no doubt which one is meant.
const LONGEST: f64 = 2.0 * PI / 3.0;

/// The file of a page. An argument when the page has no size, a number is not finite, a curve leaves the plane z = 0,
/// a border of a black area is not closed, a character is not in the font, or the title holds a control character.
pub fn write(page: &Page) -> Result<Vec<u8>> {
    let checked = shape::check(page)?;
    let flip = Flip(page.size.y);
    let (wide, high) = (number(page.size.x), number(page.size.y));
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" width=\"{wide}mm\" height=\"{high}mm\" \
         viewBox=\"0 0 {wide} {high}\">"
    );
    let _ = writeln!(out, "<title>{}</title>", escape(&page.title));
    let _ = writeln!(out, "<rect width=\"{wide}\" height=\"{high}\" fill=\"#fff\"/>");
    for (pen, shapes) in &checked.pens {
        let width = pen.width(page.group);
        let _ = writeln!(
            out,
            "<g class=\"{}\" fill=\"none\" stroke=\"#000\" stroke-width=\"{}\" stroke-linecap=\"round\" \
             stroke-linejoin=\"round\"{}>",
            pen.name(),
            number(width),
            dashes(*pen, width)
        );
        for shape in shapes {
            element(&mut out, shape, &flip)?;
        }
        out.push_str("</g>\n");
    }
    for borders in &checked.fills {
        let mut data = String::new();
        for border in borders {
            path(&mut data, border, &flip)?;
            data.push('Z');
        }
        let _ = writeln!(out, "<path class=\"FILL\" fill=\"#000\" stroke=\"none\" d=\"{data}\"/>");
    }
    for (words, letters) in &checked.words {
        let text = escape(&words.text);
        let _ = writeln!(
            out,
            "<g class=\"WORDS\" fill=\"none\" stroke=\"#000\" stroke-width=\"{}\" stroke-linecap=\"round\" \
             stroke-linejoin=\"round\" aria-label=\"{text}\"><title>{text}</title>",
            number(words.height * crate::font::THICKNESS)
        );
        for shape in letters {
            element(&mut out, shape, &flip)?;
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    Ok(out.into_bytes())
}

/// The dashes of a pen as the attribute. Round caps make each dash longer by the width of the line, so it is written
/// shorter by that and the gap longer; a dot becomes a dash of almost no length.
fn dashes(pen: Pen, width: f64) -> String {
    let lengths: Vec<String> = pen
        .dashes()
        .chunks(2)
        .flat_map(|pair| {
            let dash = (pair[0] - 1.0).max(0.01);
            [dash, pair[0] + pair[1] - dash]
        })
        .map(|length| number(length * width))
        .collect();
    if lengths.is_empty() { String::new() } else { format!(" stroke-dasharray=\"{}\"", lengths.join(" ")) }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// From the page, y up, to the file, y down.
struct Flip(f64);

impl Flip {
    fn point(&self, p: Vec2) -> String {
        format!("{} {}", number(p.x), number(self.0 - p.y))
    }
}

/// One curve as an element of its own.
fn element(out: &mut String, shape: &Shape, flip: &Flip) -> Result<()> {
    if let Shape::Line(a, b) = shape {
        let _ = writeln!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
            number(a.x),
            number(flip.0 - a.y),
            number(b.x),
            number(flip.0 - b.y)
        );
    } else {
        let mut data = String::new();
        path(&mut data, std::slice::from_ref(shape), flip)?;
        let _ = writeln!(out, "<path d=\"{data}\"/>");
    }
    Ok(())
}

/// The path through curves that follow each other. It begins with a move; a gap between two of them is another one.
fn path(data: &mut String, shapes: &[Shape], flip: &Flip) -> Result<()> {
    let mut at: Option<Vec2> = None;
    for shape in shapes {
        let (start, end) = shape.ends();
        if at.is_none_or(|p| (p - start).length() > 1e-6) {
            let _ = write!(data, "M{}", flip.point(start));
        }
        match shape {
            Shape::Line(_, to) => {
                let _ = write!(data, "L{}", flip.point(*to));
            }
            Shape::Arc(arc) => arcs(data, arc, flip),
            Shape::Spline(spline) => {
                for c in shape::spline_cubics(spline)? {
                    let _ = write!(data, "C{} {} {}", flip.point(c[1]), flip.point(c[2]), flip.point(c[3]));
                }
            }
        }
        at = Some(end);
    }
    Ok(())
}

fn arcs(data: &mut String, arc: &Arc, flip: &Flip) {
    let (major, minor) = arc.radii();
    // Turned over, the axis u has the opposite angle
    let turn = if arc.round() { 0.0 } else { -arc.u.y.atan2(arc.u.x).to_degrees() };
    // SVG's positive way is clockwise to the eye
    let way = u8::from(!arc.counter_clockwise());
    let count = (arc.sweep.abs() / LONGEST).ceil().max(1.0) as u32;
    for i in 1..=count {
        let to = arc.point(arc.from + arc.sweep * f64::from(i) / f64::from(count));
        let _ = write!(data, "A{} {} {} 0 {way} {}", number(major), number(minor), number(turn), flip.point(to));
    }
}
