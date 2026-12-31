// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Reading SVG: the lines, paths with arcs and Bézier curves, groups with their width and dashes, and black paths.

use super::read::{Drawn, Pen, number};
use echoes_kernel::{Error, Result, Vec2};
use std::f64::consts::TAU;

/// What the value of an attribute of an element says.
fn attribute<'a>(element: &'a str, name: &str) -> Option<&'a str> {
    let from = element.find(&format!(" {name}=\""))? + name.len() + 3;
    element[from..].split('"').next()
}

fn value(element: &str, name: &str) -> Result<f64> {
    number(attribute(element, name).ok_or_else(|| Error::argument(format!("an element without {name}")))?)
}

pub(super) fn read(data: &[u8]) -> Result<Drawn> {
    let text = std::str::from_utf8(data).map_err(|_| Error::argument("the file is not text"))?;
    let mut drawn = Drawn { pages: 1, ..Drawn::default() };
    let (mut width, mut dashes, mut pen) = (0.0, Vec::new(), Pen::default());
    for element in text.split('<').skip(1) {
        // SVG counts downwards from the top
        let top = drawn.size.y;
        let point = |x: f64, y: f64| Vec2::new(x, top - y);
        match element.split([' ', '>']).next().unwrap_or_default() {
            "svg" => {
                let size = attribute(element, "viewBox").ok_or_else(|| Error::argument("a picture without a size"))?;
                let sizes: Vec<f64> = size.split(' ').map(number).collect::<Result<_>>()?;
                drawn.size = Vec2::new(sizes[2], sizes[3]);
            }
            "g" => {
                drawn.words += usize::from(attribute(element, "class") == Some("WORDS"));
                width = value(element, "stroke-width")?;
                let list = attribute(element, "stroke-dasharray").map(|list| list.split(' ').map(number).collect());
                dashes = list.unwrap_or_else(|| Ok(Vec::new()))?;
            }
            "line" => {
                pen.to(point(value(element, "x1")?, value(element, "y1")?));
                pen.line(point(value(element, "x2")?, value(element, "y2")?));
                pen.stroke(&mut drawn, width, &dashes);
            }
            "path" => {
                path(attribute(element, "d").unwrap_or_default(), top, &mut pen)?;
                if attribute(element, "class") == Some("FILL") {
                    pen.fill(&mut drawn);
                } else {
                    pen.stroke(&mut drawn, width, &dashes);
                }
            }
            _ => {}
        }
    }
    Ok(drawn)
}

/// The commands M, L, C, A and Z of a path, with absolute places.
fn path(data: &str, top: f64, pen: &mut Pen) -> Result<()> {
    let mut rest = data;
    while let Some(command) = rest.chars().next() {
        let end = rest[1..].find(|c: char| c.is_ascii_uppercase()).map_or(rest.len(), |at| at + 1);
        let values: Vec<f64> = rest[1..end].split(' ').filter(|w| !w.is_empty()).map(number).collect::<Result<_>>()?;
        let point = |i: usize| Vec2::new(values[i], top - values[i + 1]);
        match command {
            'M' => pen.to(point(0)),
            'L' => pen.line(point(0)),
            'C' => pen.bezier([point(0), point(2), point(4)]),
            'A' => {
                let from = pen.runs.last().and_then(|run| run.last()).copied().unwrap_or(Vec2::ZERO);
                let flags = (values[3] != 0.0, values[4] != 0.0);
                arc(pen, Vec2::new(from.x, top - from.y), [values[0], values[1], values[2]], flags, point(5), top);
            }
            _ => {}
        }
        rest = &rest[end..];
    }
    Ok(())
}

/// An arc of an ellipse from the two ends and the flags, as the SVG standard says (appendix "arc implementation").
/// `from` is in the coordinates of the file, `to` already on the sheet.
fn arc(pen: &mut Pen, from: Vec2, shape: [f64; 3], (large, sweep): (bool, bool), to: Vec2, top: f64) {
    let [major, minor, turn] = shape;
    let to = Vec2::new(to.x, top - to.y);
    let (sin, cos) = turn.to_radians().sin_cos();
    let back = |p: Vec2| Vec2::new(cos * p.x + sin * p.y, -sin * p.x + cos * p.y);
    let forth = |p: Vec2| Vec2::new(cos * p.x - sin * p.y, sin * p.x + cos * p.y);
    let half = back((from - to) * 0.5);
    let (mut a, mut b) = (major, minor);
    let grow = (half.x / a).powi(2) + (half.y / b).powi(2);
    if grow > 1.0 {
        (a, b) = (a * grow.sqrt(), b * grow.sqrt());
    }
    let below = (a * half.y).powi(2) + (b * half.x).powi(2);
    let share = (((a * b).powi(2) - below) / below).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let local = Vec2::new(share * a * half.y / b, -share * b * half.x / a);
    let centre = forth(local) + (from + to) * 0.5;
    let angle = |p: Vec2| ((p.y - local.y) / b).atan2((p.x - local.x) / a);
    let start = angle(half);
    let mut way = (angle(half * -1.0) - start).rem_euclid(TAU);
    if !sweep {
        way -= TAU;
    }
    let at = |t: f64| start + way * t;
    let point = |t: f64| {
        let p = centre + forth(Vec2::new(a * at(t).cos(), b * at(t).sin()));
        Vec2::new(p.x, top - p.y)
    };
    pen.curve(point, |t| way.abs() * Vec2::new(a * at(t).sin(), b * at(t).cos()).length());
}
