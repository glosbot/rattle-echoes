// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What repeats itself on a surface: the grain of wood, the threads of cloth, the layers of a print. It is a picture for
//! the screen, chosen by eye. A viewer draws it from these numbers and needs no picture files.

use crate::fields::Fields;
use crate::look::Colour;
use io::json::Json;

/// An axis of the part itself: it turns with the part. A side means a side of the part's box in these axes. Sides that differ
/// by less than 0.01 mm are equal, and then x goes before y and y before z.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Along x.
    X,
    /// Along y.
    Y,
    /// Along z.
    Z,
    /// Along the longest side.
    Longest,
    /// Along the shortest side: through the thickness of a board, however it lies.
    Shortest,
}

impl Direction {
    /// Every direction.
    pub const ALL: [Direction; 5] = [Direction::X, Direction::Y, Direction::Z, Direction::Longest, Direction::Shortest];

    /// The word in a file.
    pub fn key(self) -> &'static str {
        match self {
            Direction::X => "x",
            Direction::Y => "y",
            Direction::Z => "z",
            Direction::Longest => "longest",
            Direction::Shortest => "shortest",
        }
    }
}

/// What a pattern shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternKind {
    /// Wood. The direction runs along the fibres; the scale is the distance of two year rings.
    Grain,
    /// Cloth. The direction runs along the warp; the scale goes from thread to thread.
    Weave,
    /// Brushed metal. The direction runs along the strokes; the scale is the width of a broad stroke.
    Brushed,
    /// Glass cloth under the mask of a circuit board. The direction runs along one set of bundles; the scale goes from
    /// bundle to bundle.
    Board,
    /// Plywood. The direction runs across the plies; the scale is the thickness of one. One ply lies in the middle of the
    /// part's box, so the two outer ones are equally thick and mostly thinner. The fibres of the outer ply run along the
    /// longer of the two other sides, those of the next one across them, and so on.
    Plies,
}

impl PatternKind {
    /// Every kind.
    pub const ALL: [PatternKind; 5] =
        [PatternKind::Grain, PatternKind::Weave, PatternKind::Brushed, PatternKind::Board, PatternKind::Plies];

    /// The word in a file.
    pub fn key(self) -> &'static str {
        match self {
            PatternKind::Grain => "grain",
            PatternKind::Weave => "weave",
            PatternKind::Brushed => "brushed",
            PatternKind::Board => "board",
            PatternKind::Plies => "plies",
        }
    }
}

/// Fibres, threads, strokes or plies.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    /// What it shows.
    pub kind: PatternKind,
    /// Above 0. `PatternKind` says what it measures.
    pub scale_mm: f64,
    /// `PatternKind` says what runs along it.
    pub direction: Direction,
    /// How clearly it is seen, from 0 to 1. Without it, 1.
    pub strength: Option<f64>,
    /// Only for plies: the colour of every second one, counted from the outer one, which has the colour of the look. Without
    /// it all have that colour.
    pub dark_colour: Option<Colour>,
}

impl Pattern {
    /// Nothing after a fault with the kind or the direction.
    pub(crate) fn read(mut fields: Fields<'_>) -> Option<Pattern> {
        let kind = fields.word("kind", &PatternKind::ALL, PatternKind::key);
        let scale_mm = fields.number("scaleMm");
        let direction = fields.word("direction", &Direction::ALL, Direction::key);
        let strength = fields.number_if_there("strength");
        let dark_colour = Colour::take_if_there(&mut fields, "darkColour");
        fields.close();
        Some(Pattern { kind: kind?, scale_mm, direction: direction?, strength, dark_colour })
    }

    pub(crate) fn write(&self) -> Json {
        let mut fields = vec![
            ("kind", Json::text(self.kind.key())),
            ("scaleMm", Json::Number(self.scale_mm)),
            ("direction", Json::text(self.direction.key())),
        ];
        fields.extend(self.strength.map(|strength| ("strength", Json::Number(strength))));
        fields.extend(self.dark_colour.map(|colour| ("darkColour", Json::Text(colour.write()))));
        Json::object(fields)
    }
}

/// The layers of a print.
#[derive(Clone, Debug, PartialEq)]
pub struct Layers {
    /// The height of one layer, above 0.
    pub height_mm: f64,
    /// How clearly the layers are seen, from 0 to 1.
    pub strength: f64,
    /// The one in which the part was built up, across the layers.
    pub direction: Direction,
}

impl Layers {
    /// Nothing after a fault with the direction.
    pub(crate) fn read(mut fields: Fields<'_>) -> Option<Layers> {
        let (height_mm, strength) = (fields.number("heightMm"), fields.number("strength"));
        let direction = fields.word("direction", &Direction::ALL, Direction::key);
        fields.close();
        Some(Layers { height_mm, strength, direction: direction? })
    }

    pub(crate) fn write(&self) -> Json {
        Json::object(vec![
            ("heightMm", Json::Number(self.height_mm)),
            ("strength", Json::Number(self.strength)),
            ("direction", Json::text(self.direction.key())),
        ])
    }
}
