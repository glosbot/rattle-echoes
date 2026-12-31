// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What stands on a drawing: lines with a pen, words and black areas, flat in the plane z = 0. A view, a dimension and a
//! frame are all ink, so they can be moved, turned, made larger and put on one page.

use geom::{Curve, Frame, Segment};
use num::{Error, Matrix, Result, Vec2, Vec3};

/// What a line stands for. Its width and its dashes follow from that, after ISO 128-2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pen {
    /// A visible edge or outline: wide, whole.
    Visible,
    /// A hidden edge or outline: narrow, dashed.
    Hidden,
    /// A visible edge at which two faces pass smoothly into each other: narrow, whole.
    Smooth,
    /// The same behind something: narrow, dashed.
    HiddenSmooth,
    /// An axis, a middle, a pitch circle: narrow, long dashes with dots.
    Centre,
    /// Where a section runs: wide at its ends and corners, narrow long dashes with dots between.
    Cut,
    /// Dimension lines, extension lines, leaders, crests of threads, letters: narrow, whole.
    Thin,
    /// The lines that fill a cut face: narrow, whole.
    Hatch,
    /// The border of a view that was broken off: narrow, whole, drawn by a shaky hand or as a zigzag.
    Break,
    /// A neighbouring or moved part: narrow, long dashes with two dots.
    Phantom,
    /// The frame of the sheet and of its title block: wide, whole.
    Frame,
}

impl Pen {
    /// All pens, in the order in which they are drawn: what comes later lies on top.
    pub const ALL: [Pen; 11] = [
        Pen::Hatch,
        Pen::HiddenSmooth,
        Pen::Hidden,
        Pen::Centre,
        Pen::Phantom,
        Pen::Smooth,
        Pen::Thin,
        Pen::Break,
        Pen::Cut,
        Pen::Visible,
        Pen::Frame,
    ];

    /// A name for layers and classes in a file: letters and `_` alone.
    pub fn name(self) -> &'static str {
        match self {
            Pen::Visible => "VISIBLE",
            Pen::Hidden => "HIDDEN",
            Pen::Smooth => "SMOOTH",
            Pen::HiddenSmooth => "HIDDEN_SMOOTH",
            Pen::Centre => "CENTRE",
            Pen::Cut => "CUT",
            Pen::Thin => "THIN",
            Pen::Hatch => "HATCH",
            Pen::Break => "BREAK",
            Pen::Phantom => "PHANTOM",
            Pen::Frame => "FRAME",
        }
    }

    /// Whether the line is one of the wide ones.
    pub fn is_wide(self) -> bool {
        matches!(self, Pen::Visible | Pen::Cut | Pen::Frame)
    }

    /// The width on paper for a group of lines, in millimetres. ISO 128-2 names a group after its wide line: 0.5 for most
    /// sheets, 0.7 for large ones. A narrow line has half of it.
    pub fn width(self, group: f64) -> f64 {
        if self.is_wide() { group } else { group / 2.0 }
    }

    /// The lengths of dashes and gaps in turn, in line widths, a dot being a dash of 0.5. Empty for a whole line.
    pub fn dashes(self) -> &'static [f64] {
        match self {
            Pen::Hidden | Pen::HiddenSmooth => &[12.0, 3.0],
            Pen::Centre | Pen::Cut => &[24.0, 3.0, 0.5, 3.0],
            Pen::Phantom => &[24.0, 3.0, 0.5, 3.0, 0.5, 3.0],
            _ => &[],
        }
    }
}

/// A line of a drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// In the plane z = 0, in millimetres.
    pub curve: Segment,
    /// What it stands for.
    pub pen: Pen,
}

/// Which point of a line of words stands at its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// Where the first letter begins.
    Left,
    /// The middle of its width.
    Middle,
    /// Where the last letter ends.
    Right,
}

/// One line of words. It is drawn with the pen of [`Pen::Thin`], a tenth of its height wide, in the letters of
/// [`font`](crate::font).
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    /// The place on the line on which the letters stand.
    pub at: Vec2,
    /// The height of a capital letter, in millimetres. ISO 3098: 2.5, 3.5, 5, 7, 10.
    pub height: f64,
    /// The way in which one reads, in radians from the x axis, counter-clockwise.
    pub angle: f64,
    /// Which point of the words stands at `at`.
    pub anchor: Anchor,
    /// What they say. A character that the font has not is an error when the words are drawn.
    pub text: String,
}

/// A black area: an arrowhead, a dot, the triangle of a datum.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    /// Closed borders, the outer one counter-clockwise, holes clockwise.
    pub borders: Vec<Vec<Segment>>,
}

/// Ink on a drawing. The x axis points to the right, the y axis up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ink {
    /// The lines.
    pub strokes: Vec<Stroke>,
    /// The words.
    pub words: Vec<Words>,
    /// The black areas.
    pub fills: Vec<Fill>,
}

impl Ink {
    /// Whether nothing is drawn.
    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty() && self.words.is_empty() && self.fills.is_empty()
    }

    /// Puts other ink on the same drawing, over what is there.
    pub fn add(&mut self, other: Ink) {
        self.strokes.extend(other.strokes);
        self.words.extend(other.words);
        self.fills.extend(other.fills);
    }

    /// Draws a curve. It lies in the plane z = 0.
    pub fn draw(&mut self, curve: Segment, pen: Pen) {
        self.strokes.push(Stroke { curve, pen });
    }

    /// Draws a straight line. Nothing when both ends are one point.
    pub fn line(&mut self, from: Vec2, to: Vec2, pen: Pen) {
        self.strokes.extend(line(from, to).map(|curve| Stroke { curve, pen }));
    }

    /// Draws straight lines from each point to the next one.
    pub fn path(&mut self, points: &[Vec2], pen: Pen) {
        points.windows(2).for_each(|two| self.line(two[0], two[1], pen));
    }

    /// Draws a whole circle. The radius is above 0.
    pub fn circle(&mut self, centre: Vec2, radius: f64, pen: Pen) {
        self.draw(arc(centre, radius, 0.0, std::f64::consts::TAU), pen);
    }

    /// Writes words that are read from left to right.
    pub fn write(&mut self, at: Vec2, height: f64, anchor: Anchor, text: impl Into<String>) {
        self.words.push(Words { at, height, angle: 0.0, anchor, text: text.into() });
    }

    /// Fills the area inside of a polygon, given counter-clockwise.
    pub fn fill(&mut self, corners: &[Vec2]) {
        let next = corners.iter().cycle().skip(1);
        let border: Vec<Segment> = corners.iter().zip(next).filter_map(|(a, b)| line(*a, *b)).collect();
        if border.len() > 2 {
            self.fills.push(Fill { borders: vec![border] });
        }
    }

    /// Fills a circle.
    pub fn dot(&mut self, centre: Vec2, radius: f64) {
        self.fills.push(Fill { borders: vec![vec![arc(centre, radius, 0.0, std::f64::consts::TAU)]] });
    }

    /// The same ink made larger by `scale`, turned by `angle` in radians about the origin, and moved so that the origin
    /// comes to `to`. Words grow with it. An argument when the scale is not above 0.
    pub fn placed(&self, scale: f64, angle: f64, to: Vec2) -> Result<Ink> {
        if !(scale > 0.0 && scale.is_finite() && angle.is_finite() && to.x.is_finite() && to.y.is_finite()) {
            return Err(Error::argument("ink needs a scale above 0 and a place that is a number"));
        }
        let (sin, cos) = angle.sin_cos();
        let put = Matrix {
            x: Vec3::new(cos * scale, sin * scale, 0.0),
            y: Vec3::new(-sin * scale, cos * scale, 0.0),
            z: Vec3::Z * scale,
            origin: Vec3::new(to.x, to.y, 0.0),
        };
        let curve =
            |curve: &Segment| curve.moved(&put).ok_or_else(|| Error::broken("a line does not follow its drawing"));
        let strokes = self.strokes.iter().map(|s| Ok(Stroke { curve: curve(&s.curve)?, pen: s.pen }));
        let words = self.words.iter().map(|words| {
            let at = put.point(Vec3::new(words.at.x, words.at.y, 0.0));
            let (height, angle) = (words.height * scale, words.angle + angle);
            Words { at: Vec2::new(at.x, at.y), height, angle, ..words.clone() }
        });
        let fills = self.fills.iter().map(|fill| {
            let borders = fill.borders.iter().map(|border| border.iter().map(curve).collect::<Result<Vec<_>>>());
            Ok(Fill { borders: borders.collect::<Result<_>>()? })
        });
        Ok(Ink {
            strokes: strokes.collect::<Result<_>>()?,
            words: words.collect(),
            fills: fills.collect::<Result<_>>()?,
        })
    }

    /// The lower left and the upper right corner of the box around everything, words with their letters. `None` when
    /// nothing is drawn. Curves are measured to 1e-9 of their size where they are lines, circles and ellipses, and to
    /// about 1e-6 mm where they are splines.
    pub fn bounds(&self) -> Result<Option<[Vec2; 2]>> {
        let mut found: Option<[Vec2; 2]> = None;
        let mut take = |curve: &Segment| {
            let [low, high] = crate::flat::bounds(curve);
            found = Some(match found {
                None => [low, high],
                Some([a, b]) => {
                    [Vec2::new(a.x.min(low.x), a.y.min(low.y)), Vec2::new(b.x.max(high.x), b.y.max(high.y))]
                }
            });
        };
        self.strokes.iter().for_each(|stroke| take(&stroke.curve));
        self.fills.iter().flat_map(|fill| fill.borders.iter().flatten()).for_each(&mut take);
        for words in &self.words {
            crate::font::strokes(words)?.iter().for_each(&mut take);
        }
        Ok(found)
    }
}

/// A sheet of paper with ink on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Its width and height, in millimetres.
    pub size: Vec2,
    /// What stands on it, from its lower left corner.
    pub ink: Ink,
    /// The width of the wide lines, in millimetres; narrow ones have half of it. 0.5 suits most sheets.
    pub group: f64,
    /// The name of the drawing, for the file.
    pub title: String,
}

/// The line between two points in the plane z = 0. `None` when they are one.
pub fn line(from: Vec2, to: Vec2) -> Option<Segment> {
    let (a, b) = (Vec3::new(from.x, from.y, 0.0), Vec3::new(to.x, to.y, 0.0));
    let direction = (b - a).unit()?;
    Some(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}

/// A piece of a circle in the plane z = 0, from one angle to another, in radians from the x axis. Clockwise when the
/// second one is smaller.
pub fn arc(centre: Vec2, radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(centre.x, centre.y, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }
}
