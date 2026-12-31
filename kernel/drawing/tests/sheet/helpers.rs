// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests of sheets share: views of a block, boxes of words, a picture of a page.

use drawing::sheet::{PartView, Rect, width};
use drawing::{Anchor, Ink, Page, Pen, Words};
use num::Vec2;
use std::fmt::Write;

/// An outline of a box, in the plane of the paper.
pub fn outline(low: (f64, f64), high: (f64, f64)) -> Ink {
    let mut ink = Ink::default();
    let (a, b) = (Vec2::new(low.0, low.1), Vec2::new(high.0, high.1));
    ink.path(&[a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y), a], Pen::Visible);
    ink
}

/// A view of exactly this box, with a mark (a small cross) that tells it from the others.
pub fn view(low: (f64, f64), high: (f64, f64)) -> PartView {
    let ink = outline(low, high);
    PartView { ink, bounds: Rect::new(low.0, low.1, high.0, high.1), title: String::new() }
}

/// The box of words, worked out from their width: from the foot of the letters to their top.
pub fn words_box(words: &Words) -> Rect {
    let wide = width(&words.text, words.height).unwrap();
    let left = match words.anchor {
        Anchor::Left => words.at.x,
        Anchor::Middle => words.at.x - wide / 2.0,
        Anchor::Right => words.at.x - wide,
    };
    Rect::new(left, words.at.y, left + wide, words.at.y + words.height)
}

/// All straight lines of ink as pairs of ends.
pub fn straight(ink: &Ink) -> Vec<[Vec2; 2]> {
    let point = |p: num::Vec3| Vec2::new(p.x, p.y);
    ink.strokes
        .iter()
        .filter(|s| matches!(s.curve.curve, geom::Curve::Line { .. }))
        .map(|s| [point(s.curve.curve.point(s.curve.start)), point(s.curve.curve.point(s.curve.end))])
        .collect()
}

/// Whether there is a straight line between these two places, either way round.
pub fn has_line(ink: &Ink, a: (f64, f64), b: (f64, f64)) -> bool {
    let (a, b) = (Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
    let near = |p: Vec2, q: Vec2| (p - q).length() < 1e-6;
    straight(ink).iter().any(|l| (near(l[0], a) && near(l[1], b)) || (near(l[0], b) && near(l[1], a)))
}

/// The words of ink that say `text`.
pub fn said<'a>(ink: &'a Ink, text: &str) -> Vec<&'a Words> {
    ink.words.iter().filter(|w| w.text == text).collect()
}

/// A picture of a page as SVG: the lines, the areas and the letters. Written to the folder in `SHEET_OUT`, if set.
pub fn picture(name: &str, page: &Page) {
    let Ok(folder) = std::env::var("SHEET_OUT") else {
        return;
    };
    let (w, h) = (page.size.x, page.size.y);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\n\
         <rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>\n"
    );
    let points = |curve: &geom::Segment| {
        let steps = if matches!(curve.curve, geom::Curve::Line { .. }) { 1 } else { 48 };
        (0..=steps)
            .map(|i| {
                let t = curve.start + (curve.end - curve.start) * f64::from(i) / f64::from(steps);
                let p = curve.curve.point(t);
                format!("{:.3},{:.3}", p.x, h - p.y)
            })
            .collect::<Vec<_>>()
    };
    let mut line = |curve: &geom::Segment, wide: f64, dashes: &[f64]| {
        let dashes: Vec<String> = dashes.iter().map(|d| format!("{}", d * wide)).collect();
        writeln!(
            svg,
            "<polyline points=\"{}\" fill=\"none\" stroke=\"black\" stroke-width=\"{wide}\" \
             stroke-dasharray=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
            points(curve).join(" "),
            dashes.join(" ")
        )
        .unwrap();
    };
    for stroke in &page.ink.strokes {
        line(&stroke.curve, stroke.pen.width(page.group), stroke.pen.dashes());
    }
    for words in &page.ink.words {
        let letters = drawing::font::strokes(words).unwrap_or_else(|e| panic!("{}: {e:?}", words.text));
        letters.iter().for_each(|l| line(l, words.height / 10.0, &[]));
    }
    for fill in &page.ink.fills {
        let mut path = String::new();
        for border in &fill.borders {
            let all: Vec<String> = border.iter().flat_map(&points).collect();
            write!(path, "M {} Z ", all.join(" L ")).unwrap();
        }
        writeln!(svg, "<path d=\"{path}\" fill=\"black\"/>").unwrap();
    }
    svg.push_str("</svg>\n");
    std::fs::write(format!("{folder}/{name}.svg"), svg).unwrap();
}
