// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The flat pattern: its outline, its bend lines, marks for the press brake, and all of it as a DXF file.

use crate::flat::{Axes, Borders, FAR, NEAR, both, down, line, polygon, up};
use crate::form::Form;
use crate::part::{Sheet, way_of};
use area2d::Border;
use geom::{Curve, Segment};
use io::dxf::{self, Layer};
use num::{Error, Result, Vec2};
use std::f64::consts::{FRAC_PI_2, TAU};

/// What is cut out of the raw sheet, and where it is bent afterwards.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatPattern {
    /// The outer border counter-clockwise, then the holes clockwise.
    pub outline: Vec<Border>,
    /// In mm².
    pub area: f64,
    /// The corner of its box with the smallest x and y.
    pub low: Vec2,
    /// The corner with the largest x and y.
    pub high: Vec2,
    /// One for each bend, in the order of [`Sheet::bends`].
    pub lines: Vec<BendLine>,
    /// What is pressed into the sheet: the borders of each louvre and dimple.
    pub forms: Vec<Border>,
}

/// Where and how the flat sheet is bent.
#[derive(Clone, Debug, PartialEq)]
pub struct BendLine {
    /// The middle of the strip, where the tool of the press brake comes down: one line, or several where a cut divides it.
    pub middle: Vec<Segment>,
    /// The lines where the bend begins and where it ends.
    pub ends: [Vec<Segment>; 2],
    /// By how much the sheet turns, in radians: above 0 up, below 0 down.
    pub angle: f64,
    /// The inner radius, in millimetres.
    pub radius: f64,
    /// The length of the flat strip, in millimetres.
    pub width: f64,
}

/// A mark that shows where to lay the sheet into the press brake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// The whole bend lines, to be engraved.
    Whole,
    /// Only their ends, this long in millimetres.
    Ends(f64),
    /// A short line across the bend line at both of its ends, this long in millimetres.
    Across(f64),
}

impl Sheet {
    /// The flat pattern.
    pub fn flat_pattern(&self) -> Result<FlatPattern> {
        let all: Vec<Border> = self.parts().flat_map(|(_, areas)| areas.iter().flatten().cloned()).collect();
        let lines = self.bends.iter().map(|bend| {
            let axes = bend.axes();
            let at = |v: f64| across(&axes, &bend.areas, v, bend.width);
            let (middle, ends) = (at(bend.width / 2.0)?, [at(0.0)?, at(bend.width)?]);
            Ok(BendLine { middle, ends, angle: bend.angle, radius: bend.radius, width: bend.width })
        });
        let lines = lines.collect::<Result<_>>()?;
        FlatPattern::of(&all, lines, self.forms.iter().map(Form::outline).collect::<Result<_>>()?)
    }

    /// The sheet with small V-shaped notches in its outline at both ends of every bend line, as marks for the press brake.
    /// Width along the edge and depth in millimetres. A bend line that ends at a relief or at a hole gets none there: only
    /// ends in the outline count that lie in a straight side of the strip.
    pub fn notched(&self, width: f64, depth: f64) -> Result<Sheet> {
        if !(width > NEAR && depth > NEAR && width.is_finite() && depth.is_finite()) {
            return Err(Error::refused("a notch needs a width and a depth"));
        }
        let mut cuts = Vec::new();
        for (bend, line) in self.bends.iter().zip(self.flat_pattern()?.lines) {
            let axes = bend.axes();
            for piece in &line.middle {
                if 2.0 * depth >= (piece.end - piece.start).abs() {
                    return Err(Error::refused(format!("two notches of {depth} mm meet on a bend line")));
                }
                let ends = [piece.start_point(), piece.end_point()].map(down);
                for (end, other) in [(ends[0], ends[1]), (ends[1], ends[0])] {
                    let Some(inwards) = (other - end).unit() else { continue };
                    let (half, v) = (crate::flat::left(inwards) * (width / 2.0), axes.local(end).y);
                    let square = bend.areas.iter().flatten().flatten().any(|(_, piece)| {
                        let own = [piece.start_point(), piece.end_point()].map(|p| axes.local(down(p)));
                        let u = axes.local(end).x;
                        way_of(piece).is_some()
                            && own.iter().all(|p| (p.x - u).abs() < NEAR)
                            && own[0].y.min(own[1].y) < v
                            && own[0].y.max(own[1].y) > v
                    });
                    if square {
                        cuts.push(polygon(&[end + half, end - half, end + inwards * depth])?);
                    }
                }
            }
        }
        self.cut(&cuts)
    }
}

impl FlatPattern {
    /// The pattern of the area that these borders enclose together.
    pub(crate) fn of(all: &[Border], lines: Vec<BendLine>, forms: Vec<Border>) -> Result<FlatPattern> {
        let joined = area2d::join(all)?;
        let [whole] = &joined[..] else {
            return Err(Error::refused(format!("the flat pattern falls into {} pieces", joined.len())));
        };
        let mut span = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
        for p in whole.borders.iter().flatten().flat_map(|(_, piece)| extremes(piece)) {
            span[0] = [span[0][0].min(p.x), span[0][1].min(p.y)];
            span[1] = [span[1][0].max(p.x), span[1][1].max(p.y)];
        }
        Ok(FlatPattern {
            lines,
            outline: whole.borders.clone(),
            area: whole.size,
            low: Vec2::new(span[0][0], span[0][1]),
            high: Vec2::new(span[1][0], span[1][1]),
            forms,
        })
    }

    /// The marks for the press brake: for each bend its lines.
    pub fn marks(&self, mark: Mark) -> Result<Vec<Vec<Segment>>> {
        let marks = |piece: &Segment| -> Result<Vec<Segment>> {
            let (a, b) = (piece.start_point(), piece.end_point());
            let way = (b - a).unit().ok_or_else(|| Error::broken("a bend line without a length"))?;
            match mark {
                Mark::Whole => Ok(vec![piece.clone()]),
                Mark::Ends(length) if length > NEAR && 2.0 * length < (b - a).length() => {
                    Ok(vec![line(a, a + way * length)?, line(b - way * length, b)?])
                }
                Mark::Ends(length) if length > NEAR && length.is_finite() => Ok(vec![piece.clone()]),
                Mark::Across(length) if length > NEAR && length <= FAR => {
                    let half = num::Vec3::Z.cross(way) * (length / 2.0);
                    Ok(vec![line(a - half, a + half)?, line(b - half, b + half)?])
                }
                _ => Err(Error::refused("a mark needs a length")),
            }
        };
        self.lines.iter().map(|own| Ok(own.middle.iter().map(marks).collect::<Result<Vec<_>>>()?.concat())).collect()
    }

    /// The pattern as a DXF file in millimetres, in the form of AutoCAD R12. Its layers: `OUTLINE` with the outer border,
    /// `CUTOUTS` with the holes, `BEND_UP` and `BEND_DOWN` with the middle lines of the bends, `BEND_ENDS` with the lines
    /// where they begin and end, `BEND_TEXT` with angle and radius of each, `FORMS` with the borders of louvres and dimples.
    /// Lines and arcs of the outline stay exact.
    ///
    /// `program` is the name of the program that writes the file. The same pattern gives the same bytes.
    pub fn dxf(&self, program: &str) -> Result<Vec<u8>> {
        let corners = |border: &Border| dxf::outline(border.iter().map(|(_, piece)| piece)).map_err(Error::from);
        let layer = |name: &str, borders: &[Border]| {
            Ok::<_, Error>(Layer {
                name: name.into(),
                outlines: borders.iter().map(corners).collect::<Result<Vec<_>>>()?,
            })
        };
        let (outer, holes) = self.outline.split_at(1.min(self.outline.len()));
        let layers = [
            layer("OUTLINE", outer)?,
            layer("CUTOUTS", holes)?,
            layer("BEND_UP", &[])?,
            layer("BEND_DOWN", &[])?,
            layer("BEND_ENDS", &[])?,
            layer("BEND_TEXT", &[])?,
            layer("FORMS", &self.forms)?,
        ];
        let written = String::from_utf8(dxf::write(program, &layers)?);
        let written = written.map_err(|_| Error::broken("a DXF file that is no text"))?;
        let end = "  0\nENDSEC\n  0\nEOF\n";
        let Some(whole) = written.strip_suffix(end) else {
            return Err(Error::broken("a DXF file with another end"));
        };
        let mut text = whole.to_string();
        for own in &self.lines {
            let name = if own.angle > 0.0 { "BEND_UP" } else { "BEND_DOWN" };
            own.middle.iter().for_each(|piece| line_entity(&mut text, name, piece));
            own.ends.iter().flatten().for_each(|piece| line_entity(&mut text, "BEND_ENDS", piece));
            if let Some(piece) = own.middle.first() {
                let words = format!(
                    "{} {:.1} R {:.2}",
                    if own.angle > 0.0 { "UP" } else { "DOWN" },
                    own.angle.abs().to_degrees(),
                    own.radius
                );
                text_entity(&mut text, piece, &words, (own.width / 2.0).clamp(1.0, 5.0));
            }
        }
        text.push_str(end);
        Ok(text.into_bytes())
    }
}

fn number(x: f64) -> String {
    let text = format!("{:.9}", if x.abs() < 5e-10 { 0.0 } else { x });
    let short = text.trim_end_matches('0');
    if short.ends_with('.') { format!("{short}0") } else { short.to_string() }
}

fn line_entity(text: &mut String, layer: &str, piece: &Segment) {
    let (a, b) = (piece.start_point(), piece.end_point());
    text.push_str(&format!("  0\nLINE\n  8\n{layer}\n"));
    for (code, value) in [(10, a.x), (20, a.y), (30, 0.0), (11, b.x), (21, b.y), (31, 0.0)] {
        text.push_str(&format!("{code:3}\n{}\n", number(value)));
    }
}

/// Words along a line, a little beside it.
fn text_entity(text: &mut String, piece: &Segment, words: &str, height: f64) {
    let (a, b) = (down(piece.start_point()), down(piece.end_point()));
    // Readable from below or from the right
    let (a, b) = if b.x < a.x - NEAR || (b.x < a.x + NEAR && b.y < a.y) { (b, a) } else { (a, b) };
    let way = (b - a).unit().unwrap_or(Vec2::new(1.0, 0.0));
    let at = a + way * height + crate::flat::left(way) * (height * 0.3);
    text.push_str("  0\nTEXT\n  8\nBEND_TEXT\n");
    let angle = way.y.atan2(way.x).to_degrees();
    for (code, value) in [(10, at.x), (20, at.y), (30, 0.0), (40, height)] {
        text.push_str(&format!("{code:3}\n{}\n", number(value)));
    }
    text.push_str(&format!("  1\n{words}\n 50\n{}\n", number(angle)));
}

/// The parts of the line at this height above the axes that lie in the areas.
fn across(axes: &Axes, areas: &[Borders], v: f64, width: f64) -> Result<Vec<Segment>> {
    let [[u0, u1], _] = axes.span(areas.iter().flatten());
    let u = [u0 - 1.0, u1 + 1.0];
    let is_first = v < width / 2.0;
    let half = axes.rectangle(u, if is_first { [v, width + 1.0] } else { [-1.0, v] })?;
    let mut found = Vec::new();
    for (_, piece) in both(areas, &[half])?.iter().flatten().flatten() {
        let ends = [piece.start_point(), piece.end_point()].map(|p| axes.local(down(p)));
        if way_of(piece).is_some() && ends.iter().all(|p| (p.y - v).abs() < NEAR) {
            found.push([ends[0].x.min(ends[1].x), ends[0].x.max(ends[1].x)]);
        }
    }
    found.sort_by(|a, b| a[0].total_cmp(&b[0]));
    found.iter().map(|u| line(up(axes.point(u[0], v)), up(axes.point(u[1], v)))).collect()
}

/// Places of a flat curve among which are those that lie furthest in x and in y.
fn extremes(piece: &Segment) -> Vec<Vec2> {
    let mut all = vec![down(piece.start_point()), down(piece.end_point())];
    let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
    match &piece.curve {
        Curve::Line { .. } => {}
        Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => {
            let (a, b) = match piece.curve {
                Curve::Ellipse { major, minor, .. } => (major, minor),
                _ => (1.0, 1.0),
            };
            for (x, y) in [(frame.x.x, frame.y.x), (frame.x.y, frame.y.y)] {
                let first = (b * y).atan2(a * x);
                for k in 0..2 {
                    let t = low + (first + f64::from(k) * 2.0 * FRAC_PI_2 - low).rem_euclid(TAU);
                    if t < high {
                        all.push(down(piece.curve.point(t)));
                    }
                }
            }
        }
        Curve::Spline(spline) => {
            let steps = 64 * spline.points.len();
            let at = |i: usize| low + (high - low) * i as f64 / steps as f64;
            all.extend((1..steps).map(|i| down(piece.curve.point(at(i)))));
        }
    }
    all
}
