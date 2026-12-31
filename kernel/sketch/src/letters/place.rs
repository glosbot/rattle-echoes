// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where each letter of a text stands: in a box, or along a path.

use super::line::{Line, Paragraph, Setter, leaning, letter};
use super::style::{Level, Side, Size, Style, TextAlong, TextPoint};
use super::{Band, Contour, Font, Outline, Piece, Spot, areas, areas_in, lines, track};
use crate::Area;
use crate::plane::{REACH, TOUCH};
use geom::Segment;
use num::{Error, Fault, Result, Vec2};

/// By how many millimetres the box of each letter after the first grows on all four sides when a text runs along a path.
/// Measured in Fusion with 17 texts, where it is the same for all of them; in a box no letter has it.
const PATH_MARGIN: f64 = 0.01;

/// A text to be drawn. Lengths are in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// What it says. `\n` begins a new line, and so does a word that has no room left in its box.
    pub text: String,
    /// How high the letter A is drawn. That is what Fusion means by the height of a text.
    pub height: f64,
    /// Added after every letter, in percent of the average width that the font tells.
    pub spacing: f64,
    /// Where it stands.
    pub place: Place,
}

/// Where a text stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// In a rectangle.
    Box(TextBox),
    /// Along a path, as Fusion does it.
    Path(TextPath),
    /// Along a path, with more to choose.
    Along(TextAlong),
    /// Beside a point, without a frame.
    Point(TextPoint),
}

/// A rectangle with a text in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextBox {
    /// A corner, at the bottom left.
    pub low: Vec2,
    /// The opposite corner. Corners in another order are put right.
    pub high: Vec2,
    /// Left, centre or right.
    pub across: Align,
    /// Top, middle or bottom.
    pub down: Align,
    /// Left and right change places, about the middle of the box.
    pub mirrored: bool,
    /// Top and bottom change places, about the middle of the box.
    pub upside_down: bool,
    /// Then the text turns by this angle counter-clockwise, about the middle of the box.
    pub angle: f64,
}

/// Lines and curves of any kind that follow each other in the plane z = 0, with a text along them. Along ellipses and
/// splines the letters keep the distances that they have along a line, measured along the curve; how Fusion spaces them
/// there was not measured.
#[derive(Clone, Debug, PartialEq)]
pub struct TextPath {
    /// Each begins where the one before it ends.
    pub path: Vec<Segment>,
    /// On the left side of the path as one walks along it, otherwise on the right side. It reads the same way.
    pub above: bool,
    /// At the start, in the middle or at the end of the path.
    pub across: Align,
}

/// Where a text lies in the room that it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Left, at the top, or at the start of a path.
    Start,
    /// In the middle.
    Middle,
    /// Right, at the bottom, or at the end of a path.
    End,
}

/// A text with every letter in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Lettering {
    /// The areas of all letters, from the first to the last. Letters that overlap each other are not joined.
    pub areas: Vec<Area>,
    /// The lowest and the highest corner of the box around the letters, `None` when nothing is drawn. It is made of the
    /// boxes that Windows tells of each letter, as in Fusion: with the points that pull a curve, and for a sign without
    /// an outline, as a space, a square of one unit of the font, down and to the right of its origin. Along a path every
    /// letter after the first has 0.01 mm more on each side.
    pub bounds: Option<(Vec2, Vec2)>,
}

impl Lettering {
    /// Everything that is drawn as areas that don't overlap: where letters or lines under them do, they become one.
    pub fn joined(&self) -> Result<Vec<Area>> {
        let borders: Vec<_> = self.areas.iter().flat_map(|area| area.borders.clone()).collect();
        Ok(area2d::join(&borders)?.into_iter().map(crate::area::in_space).collect())
    }
}

/// Letters and lines in their places.
#[derive(Default)]
pub(super) struct Drawn {
    pub letters: Vec<(u16, Spot)>,
    pub bands: Vec<Area>,
}

/// Draws a text as Fusion does.
pub fn draw(text: &Text, font: &impl Font) -> Result<Lettering> {
    draw_in(text, &Style::default(), font)
}

/// Draws a text in a style. Behind the letters come the lines under and through them. The box around them is that of
/// Fusion only where the letters are set as Fusion does it, otherwise the smallest one around all that is drawn.
pub fn draw_in(text: &Text, style: &Style, font: &impl Font) -> Result<Lettering> {
    let set = Setter::new(font, style, text.spacing, along(text))?;
    let drawn = drawn(text, &set)?;
    let mut out = Lettering { areas: Vec::new(), bounds: None };
    let mut blanks = None;
    let mut next = 0;
    for (glyph, spot) in drawn.letters {
        let outline = set.outline(glyph)?;
        if outline.contours.is_empty() && set.fusion() {
            let (a, b) = (spot.origin, spot.origin + spot.right - spot.up);
            blanks =
                around(blanks, Some((Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::new(a.x.max(b.x), a.y.max(b.y)))));
        }
        out.areas.extend(areas_in(&outline, spot, style.curves, &mut next)?);
        let moved = outline.contours.iter().map(|contour| contour.moved(spot.origin, spot.right, spot.up));
        let moved = Outline { contours: moved.collect() };
        let mut frame = if set.fusion() { moved.frame() } else { style.curves.outline(&moved).bounds() };
        if let (true, true, Some(_), Some((low, high))) = (along(text), set.fusion(), out.bounds, &mut frame) {
            let margin = Vec2::new(PATH_MARGIN, PATH_MARGIN);
            (*low, *high) = (*low - margin, *high + margin);
        }
        out.bounds = around(out.bounds, frame);
    }
    if out.bounds.is_some() {
        out.bounds = around(out.bounds, blanks);
    }
    for mut area in drawn.bands {
        for (number, segment) in area.borders.iter_mut().flatten() {
            *number = next;
            next += 1;
            let (low, high) = segment.bounds();
            out.bounds = around(out.bounds, Some((Vec2::new(low.x, low.y), Vec2::new(high.x, high.y))));
        }
        out.areas.push(area);
    }
    Ok(out)
}

fn along(text: &Text) -> bool {
    matches!(text.place, Place::Path(_) | Place::Along(_))
}

/// Where each letter of a text stands: its number in the font, and its place.
pub fn spots(text: &Text, font: &impl Font) -> Result<Vec<(u16, Spot)>> {
    spots_in(text, &Style::default(), font)
}

/// Where each letter of a text in a style stands. The outline of a bold letter that is computed is not that of the font.
pub fn spots_in(text: &Text, style: &Style, font: &impl Font) -> Result<Vec<(u16, Spot)>> {
    Ok(drawn(text, &Setter::new(font, style, text.spacing, along(text))?)?.letters)
}

fn drawn<F: Font>(text: &Text, set: &Setter<F>) -> Result<Drawn> {
    if !(text.height >= TOUCH && text.height <= REACH && text.spacing.abs() <= REACH) {
        return Err(Error::refused(format!(
            "a text cannot have the height {} mm and the spacing {} %",
            text.height, text.spacing
        )));
    }
    let (size, capitals) = match set.style.size {
        Size::Capitals => (text.height / capital(set.font)?, text.height),
        Size::Em => {
            let size = text.height / set.font.em();
            // Only some places ask how high the A is, and a font without one can do without them.
            (size, capital(set.font).map_or(f64::NAN, |high| high * size))
        }
    };
    let needs_capitals = match &text.place {
        Place::Point(place) => place.down == Level::Capitals,
        Place::Along(place) => !place.on.above || place.upside_down,
        Place::Path(place) => !place.above,
        Place::Box(_) => true,
    };
    if needs_capitals && capitals.is_nan() {
        capital(set.font)?;
    }
    match &text.place {
        Place::Box(place) => in_box(&text.text, place, set, size, capitals),
        Place::Path(place) => track::along(&text.text, &TextAlong::from(place.clone()), set, size, capitals),
        Place::Along(place) => track::along(&text.text, place, set, size, capitals),
        Place::Point(place) => at_point(&text.text, place, set, size, capitals),
    }
}

/// How high the A is drawn. The font's own number for the height of its capitals can differ: Arial says 1467 and draws
/// 1466.
fn capital(font: &impl Font) -> Result<f64> {
    let a = letter(font, 'A')?;
    match font.outline(a)?.bounds() {
        Some((_, high)) if high.y > 0.0 => Ok(high.y),
        _ => Err(Error::refused("the font's 'A' has no height, so a text in it has none")),
    }
}

/// How far lines lie below each other, in the font's units.
fn pitch<F: Font>(set: &Setter<F>) -> f64 {
    let measures = set.font.measures();
    let gap = if set.style.gap { measures.line_gap } else { 0.0 };
    (measures.ascent + measures.descent + gap) * set.style.pitch
}

/// Where the lines of a block go: a point, and what a step to the right and one upwards become there.
struct Room {
    middle: Vec2,
    right: Vec2,
    up: Vec2,
}

impl Room {
    fn new(middle: Vec2, angle: f64, mirrored: bool, upside_down: bool) -> Room {
        let sign = |flipped: bool| if flipped { -1.0 } else { 1.0 };
        let (sin, cos) = angle.sin_cos();
        let right = Vec2::new(cos, sin) * sign(mirrored);
        Room { middle, right, up: Vec2::new(-sin, cos) * sign(upside_down) }
    }

    /// A place that is given by its step from the middle.
    fn at(&self, from_middle: Vec2) -> Vec2 {
        self.middle + self.right * from_middle.x + self.up * from_middle.y
    }

    /// Puts the letters of a line there, and its lines. `start` is its beginning, seen from the middle of the room.
    fn put<F: Font>(&self, out: &mut Drawn, set: &Setter<F>, line: &Line, start: Vec2, size: f64) -> Result<()> {
        let wide = size * set.style.width;
        let down = set.down().is_some();
        let (right, up) = (self.right * wide, self.up * size + self.right * (wide * set.style.slant.tan()));
        for letter in &line.letters {
            let step = if down { Vec2::new(0.0, -letter.x * size) } else { Vec2::new(letter.x * wide, 0.0) };
            let origin = self.at(start + step);
            for &(glyph, shift) in &letter.parts {
                let own = origin + right * shift.x + self.up * (shift.y * size);
                out.letters.push((glyph, Spot { origin: own, right, up }));
            }
        }
        for Band { middle, thickness } in track::bands(set) {
            if down {
                return Err(missing("lines beside letters that stand below each other"));
            }
            if line.width > 0.0 {
                let p = |x: f64, y: f64| Vec2::new(x, y);
                let (low, high, end) = (middle - thickness / 2.0, middle + thickness / 2.0, line.width);
                let sides = [p(end, low), p(end, high), p(0.0, high), p(0.0, low)].map(Piece::Line);
                let block = Outline { contours: vec![Contour { start: p(0.0, low), pieces: sides.to_vec() }] };
                let spot = Spot { origin: self.at(start), right, up: self.up * size };
                out.bands.extend(areas(&block, spot, &mut 0)?);
            }
        }
        Ok(())
    }
}

fn in_box<F: Font>(text: &str, place: &TextBox, set: &Setter<F>, size: f64, capital: f64) -> Result<Drawn> {
    if set.down().is_some() {
        return Err(missing("letters below each other in a box"));
    }
    let wide = size * set.style.width;
    let (a, b) = (place.low, place.high);
    let (low, high) = (Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::new(a.x.max(b.x), a.y.max(b.y)));
    let middle = (low + high) / 2.0;
    let room = Room::new(middle, place.angle, place.mirrored, place.upside_down);

    let mut found = Vec::new();
    for paragraph in text.split('\n') {
        let paragraph = set.paragraph(paragraph)?;
        let ranges = lines::broken(
            &paragraph.text,
            (high.x - low.x) * (1.0 + 1e-9),
            set.style.words,
            |range| Ok(set.line(&paragraph, range)?.width * wide),
            |range| set.ends(&paragraph, range),
        )?;
        for range in ranges {
            found.push(set.line(&paragraph, range)?);
        }
    }
    let pitch = pitch(set) * size;
    // From the top of the first line's A to the last baseline. What reaches higher or lower doesn't count.
    let height = capital + (found.len() - 1) as f64 * pitch;
    let top = match place.down {
        Align::Start => high.y,
        Align::Middle => middle.y + height / 2.0,
        Align::End => low.y + height,
    };

    let mut out = Drawn::default();
    for (i, line) in found.iter().enumerate() {
        let Some((left_end, right_end)) = set.drawn(line)? else { continue };
        let start = match place.across {
            Align::Start => low.x,
            Align::Middle => middle.x - (left_end + right_end) / 2.0 * wide,
            Align::End => high.x - line.width * wide,
        };
        let baseline = top - capital - i as f64 * pitch;
        room.put(&mut out, set, line, Vec2::new(start, baseline) - middle, size)?;
    }
    Ok(out)
}

fn at_point<F: Font>(text: &str, place: &TextPoint, set: &Setter<F>, size: f64, capital: f64) -> Result<Drawn> {
    let wide = size * set.style.width;
    let mut found = Vec::new();
    for paragraph in text.split('\n') {
        let paragraph: Paragraph = set.paragraph(paragraph)?;
        found.push(set.line(&paragraph, 0..paragraph.text.len())?);
    }
    let measures = set.font.measures();
    let (ascent, descent) = (measures.ascent * size, measures.descent * size);
    let pitch = pitch(set) * size;
    let down = set.down().is_some();
    // First everything beside the point itself: the starts of the lines, then what is drawn.
    let mut starts = Vec::new();
    let mut box_ = None;
    for (i, line) in found.iter().enumerate() {
        let step = i as f64 * pitch;
        let ends = drawn_box(set, line, size)?;
        let (left, right) = ends.map_or((0.0, 0.0), |(low, high)| (low.x, high.x));
        let width = if down { 0.0 } else { line.width * wide };
        let half = if down { (ascent + descent) / 2.0 } else { 0.0 };
        let x = match place.across {
            Side::Left => half,
            Side::Middle => -width / 2.0,
            Side::Right => -width - half,
            Side::DrawnLeft => -left,
            Side::DrawnMiddle => -(left + right) / 2.0,
            Side::DrawnRight => -right,
        };
        let start = if down { Vec2::new(x - step, 0.0) } else { Vec2::new(x, -step) };
        starts.push(start);
        box_ = around(box_, ends.map(|(low, high)| (low + start, high + start)));
    }
    let last = (found.len() - 1) as f64 * pitch;
    let longest = found.iter().map(|line| line.width * size).fold(0.0, f64::max);
    let (top, bottom) = if down { (0.0, -longest) } else { (ascent, -last - descent) };
    let (low, high) = box_.map_or((0.0, 0.0), |(low, high)| (low.y, high.y));
    let y = match place.down {
        Level::Baseline => 0.0,
        Level::LastBaseline => {
            if down {
                bottom
            } else {
                -last
            }
        }
        Level::Capitals => {
            if down {
                top
            } else {
                capital
            }
        }
        Level::Top => top,
        Level::Middle => (top + bottom) / 2.0,
        Level::Bottom => bottom,
        Level::DrawnTop => high,
        Level::DrawnMiddle => (low + high) / 2.0,
        Level::DrawnBottom => low,
    };
    let room = Room::new(place.at, place.angle, place.mirrored, place.upside_down);
    let mut out = Drawn::default();
    for (line, start) in found.iter().zip(starts) {
        room.put(&mut out, set, line, start - Vec2::new(0.0, y), size)?;
    }
    Ok(out)
}

/// The box around what is drawn of a line, in millimetres from its start.
fn drawn_box<F: Font>(set: &Setter<F>, line: &Line, size: f64) -> Result<Option<(Vec2, Vec2)>> {
    let wide = size * set.style.width;
    let mut out = None;
    for letter in &line.letters {
        let step = if set.down().is_some() { Vec2::new(0.0, -letter.x) } else { Vec2::new(letter.x, 0.0) };
        for &(glyph, shift) in &letter.parts {
            let bounds = leaning(&*set.outline(glyph)?, set.style.slant).bounds();
            let at = |p: Vec2| Vec2::new((p.x + step.x + shift.x) * wide, (p.y + step.y + shift.y) * size);
            out = around(out, bounds.map(|(low, high)| (at(low), at(high))));
        }
    }
    Ok(out)
}

/// The error for what is not written.
pub(super) fn missing(what: &str) -> Error {
    Error { fault: Fault::Missing, text: format!("{what}: not written yet"), case: None }
}

/// The error for what has not been measured in Fusion yet, so that nobody knows how it has to look.
pub(super) fn unknown(what: String) -> Error {
    Error { fault: Fault::Missing, text: format!("{what} is not known yet"), case: None }
}

fn around(a: Option<(Vec2, Vec2)>, b: Option<(Vec2, Vec2)>) -> Option<(Vec2, Vec2)> {
    match (a, b) {
        (Some((a, b)), Some((c, d))) => {
            Some((Vec2::new(a.x.min(c.x), a.y.min(c.y)), Vec2::new(b.x.max(d.x), b.y.max(d.y))))
        }
        _ => a.or(b),
    }
}
