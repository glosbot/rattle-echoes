// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests of the notes look at: words, boxes of words, lines, and a small SVG picture of ink.

use drawing::{Anchor, Ink, Pen, Words};
use geom::{Curve, Segment};
use num::{Vec2, Vec3};

pub fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

pub fn near(a: Vec2, b: Vec2) -> bool {
    (a - b).length() < 1e-6
}

/// The words of all ink, sorted as they were written.
pub fn texts(ink: &Ink) -> Vec<String> {
    ink.words.iter().map(|w| w.text.clone()).collect()
}

/// The words with this text.
#[track_caller]
pub fn word<'a>(ink: &'a Ink, text: &str) -> &'a Words {
    ink.words.iter().find(|w| w.text == text).unwrap_or_else(|| panic!("no words {text:?} in {:?}", texts(ink)))
}

pub fn ends(curve: &Segment) -> [Vec2; 2] {
    [curve.start, curve.end].map(|t| {
        let p = curve.curve.point(t);
        v(p.x, p.y)
    })
}

/// Whether a straight line from one point to the other, in either way, is drawn with this pen.
pub fn has_line(ink: &Ink, a: Vec2, b: Vec2, pen: Pen) -> bool {
    ink.strokes.iter().any(|s| {
        let [p, q] = ends(&s.curve);
        s.pen == pen
            && matches!(s.curve.curve, Curve::Line { .. })
            && (near(p, a) && near(q, b) || near(p, b) && near(q, a))
    })
}

/// The tips of the filled arrows and the way each points: the first corner, and from the middle of the other two to it.
pub fn arrows(ink: &Ink) -> Vec<(Vec2, Vec2)> {
    let three = ink.fills.iter().filter(|f| f.borders[0].len() == 3);
    three
        .map(|f| {
            let corners: Vec<Vec2> = f.borders[0].iter().map(|s| ends(s)[0]).collect();
            // The tip is the corner opposite to the shortest side
            let tip = (0..3)
                .min_by(|&i, &j| {
                    let side = |k: usize| (corners[(k + 1) % 3] - corners[(k + 2) % 3]).length();
                    side(i).total_cmp(&side(j))
                })
                .unwrap();
            let base = (corners[(tip + 1) % 3] + corners[(tip + 2) % 3]) / 2.0;
            let way = corners[tip] - base;
            (corners[tip], way / way.length())
        })
        .collect()
}

fn width(words: &Words) -> f64 {
    drawing::font::width(&words.text, words.height).unwrap()
}

/// The place in the own axes of the words (x along the reading way, y up from the baseline).
fn local(words: &Words, p: Vec2) -> Vec2 {
    let (x, y) = (v(words.angle.cos(), words.angle.sin()), v(-words.angle.sin(), words.angle.cos()));
    let shift = match words.anchor {
        Anchor::Left => 0.0,
        Anchor::Middle => width(words) / 2.0,
        Anchor::Right => width(words),
    };
    v((p - words.at).dot(x) + shift, (p - words.at).dot(y))
}

/// The text of the first words through whose letters a line of the ink runs.
pub fn crossed(ink: &Ink) -> Option<String> {
    for words in &ink.words {
        let (wide, high) = (width(words), words.height);
        for stroke in &ink.strokes {
            let c = &stroke.curve;
            for i in 0..=600 {
                let t = c.start + (c.end - c.start) * f64::from(i) / 600.0;
                let p: Vec3 = c.curve.point(t);
                let q = local(words, v(p.x, p.y));
                if q.x > 0.15 && q.x < wide - 0.15 && q.y > 0.15 && q.y < high - 0.15 {
                    return Some(format!("{:?} by {:?} at {p:?}", words.text, stroke.pen));
                }
            }
        }
    }
    None
}

/// An SVG picture of ink, for looking at: `size` in millimetres, ten dots to the millimetre.
pub fn svg(ink: &Ink, size: Vec2) -> String {
    let y = |p: f64| size.y - p;
    let mut out = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='{}' viewBox='0 0 {} {}'>\
         <rect width='100%' height='100%' fill='white'/>",
        size.x * 10.0,
        size.y * 10.0,
        size.x,
        size.y
    );
    let path = |curve: &Segment, first: bool| {
        let n = if matches!(curve.curve, Curve::Line { .. }) { 1 } else { 60 };
        let mut d = String::new();
        for i in 0..=n {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / f64::from(n));
            let letter = if i == 0 && first { "M" } else { "L" };
            d += &format!("{letter}{:.3} {:.3}", p.x, y(p.y));
        }
        d
    };
    for stroke in &ink.strokes {
        let width = stroke.pen.width(0.5);
        let dashes: Vec<String> = stroke.pen.dashes().iter().map(|d| format!("{}", d * width)).collect();
        out += &format!(
            "<path d='{}' fill='none' stroke='black' stroke-width='{width}' stroke-dasharray='{}'/>",
            path(&stroke.curve, true),
            dashes.join(" ")
        );
    }
    for fill in &ink.fills {
        let d: String = fill
            .borders
            .iter()
            .map(|b| b.iter().enumerate().map(|(i, c)| path(c, i == 0)).collect::<String>() + "Z")
            .collect();
        out += &format!("<path d='{d}' fill='black' fill-rule='evenodd'/>");
    }
    for words in &ink.words {
        let width = words.height * drawing::font::THICKNESS;
        for curve in drawing::font::strokes(words).unwrap() {
            out += &format!(
                "<path d='{}' fill='none' stroke='black' stroke-width='{width}' stroke-linecap='round'/>",
                path(&curve, true)
            );
        }
    }
    out + "</svg>"
}
