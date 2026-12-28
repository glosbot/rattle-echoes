// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a text is set and drawn beyond what [`Text`](super::Text) says, and the places that it can have.

use super::bidi::Base;
use super::curves::Curves;
use super::place::TextPath;
use super::shape::Shaping;
use num::Vec2;

/// How a text is set and drawn. The default draws what Fusion draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// What the height of the text means.
    pub size: Size,
    /// How characters become letters.
    pub setting: Setting,
    /// Which curves the borders of the letters have.
    pub curves: Curves,
    /// How much thicker every stroke gets, as a part of the em: for a font without bold letters, 1/24 looks usual. The
    /// letters become the sum of themselves and a square of this size, so straight strokes stay straight and every curve
    /// stays the curve of the font. They grow to the right, and up and down by one half; their widths grow as well.
    pub bold: f64,
    /// By which angle the letters lean to the right, for a font without slanted ones; 12 degrees look usual. In radians.
    pub slant: f64,
    /// How wide the letters are beside what the font has: 1 leaves them, 0.8 makes them narrow.
    pub width: f64,
    /// A line runs under the text, where the font wants it. A font that doesn't say gets one with its middle 0.1 em below
    /// the baseline, 0.05 em thick.
    pub underlined: bool,
    /// A line runs through the text. A font that doesn't say gets one 0.25 em above the baseline, 0.05 em thick.
    pub struck: bool,
    /// How far lines lie below each other, as a multiple of ascent and descent together.
    pub pitch: f64,
    /// The gap that the font asks for between two lines is added to ascent and descent.
    pub gap: bool,
    /// Every width of a letter is multiplied by this: 1 leaves them. Joined letters come apart or run into each other.
    pub spread: f64,
    /// What happens to a word that is wider than its box.
    pub words: Words,
    /// A tab leads to the next multiple of so many spaces. Without it, a tab is refused like any letter that the font
    /// doesn't have.
    pub tab: Option<u32>,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            size: Size::Capitals,
            setting: Setting::Fusion,
            curves: Curves::Font,
            bold: 0.0,
            slant: 0.0,
            width: 1.0,
            underlined: false,
            struck: false,
            pitch: 1.0,
            gap: false,
            spread: 1.0,
            words: Words::Refuse,
            tab: None,
        }
    }
}

/// What the height of a text means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// How high the letter A is drawn, as in Fusion.
    Capitals,
    /// The size of the font's em, as in OpenCascade and in most programs. The `size` of OpenSCAD is 0.72 of it.
    Em,
}

/// How characters become letters.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    /// As Fusion does it: one letter for each character, from left to right, with the pairs of table `kern` in a box and
    /// without pairs along a path. How Fusion sets text that is read from right to left was not measured, so that is
    /// refused here.
    Fusion,
    /// By all rules of the font, and in the order in which people read.
    Font {
        /// Which rules hold.
        shaping: Shaping,
        /// Which way the letters follow each other.
        flow: Flow,
    },
}

/// Which way letters follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Each script in its own direction, by the rules of Unicode for text of both directions.
    Mixed(Base),
    /// All letters from left to right.
    LeftToRight,
    /// All letters from right to left, Latin ones too.
    RightToLeft,
    /// Below each other, the lines from right to left. Only from a point.
    Down,
    /// Above each other, the first letter at the bottom. Only from a point.
    Up,
}

/// What happens to a word that is wider than its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    /// It is refused, because nobody knows what Fusion does.
    Refuse,
    /// It gets a line of its own and runs out of the box.
    RunOut,
    /// It is broken between two letters.
    Break,
}

/// A text beside a point, without a frame around it. Only `\n` ends a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextPoint {
    /// The point.
    pub at: Vec2,
    /// What of each line lies on the point, from left to right.
    pub across: Side,
    /// What of the whole text lies on the point, from top to bottom.
    pub down: Level,
    /// Left and right change places, about the point.
    pub mirrored: bool,
    /// Top and bottom change places, about the point.
    pub upside_down: bool,
    /// Then the text turns by this angle counter-clockwise, about the point.
    pub angle: f64,
}

/// What of a line lies on a point. For letters below each other it is a column as wide as ascent and descent together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The place where its first letter from the left begins.
    Left,
    /// The middle of its width.
    Middle,
    /// The end of its width.
    Right,
    /// The left end of what is drawn.
    DrawnLeft,
    /// The middle of what is drawn.
    DrawnMiddle,
    /// The right end of what is drawn.
    DrawnRight,
}

/// Which height of a text lies on a point. For letters below each other the baseline and the top are where the first one
/// begins, and the last baseline and the bottom are where the last one ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// The baseline of the first line.
    Baseline,
    /// The baseline of the last line.
    LastBaseline,
    /// The top of the first line's A.
    Capitals,
    /// The ascent of the first line.
    Top,
    /// Halfway between top and bottom.
    Middle,
    /// The descent of the last line.
    Bottom,
    /// The highest point that is drawn.
    DrawnTop,
    /// Halfway between the highest and the lowest point that are drawn.
    DrawnMiddle,
    /// The lowest point that is drawn.
    DrawnBottom,
}

/// A text along a path of any curves, with all that can be asked for there.
#[derive(Clone, Debug, PartialEq)]
pub struct TextAlong {
    /// The path, the side of it, and the place along it.
    pub on: TextPath,
    /// What happens when the text is shorter or longer than its path.
    pub fit: Fit,
    /// The text is its own mirror image from left to right, about its middle along the path.
    pub mirrored: bool,
    /// The letters are their own mirror images from top to bottom, about the middle height of the A.
    pub upside_down: bool,
}

impl From<TextPath> for TextAlong {
    fn from(on: TextPath) -> TextAlong {
        TextAlong { on, fit: Fit::Refuse, mirrored: false, upside_down: false }
    }
}

/// How a text gets the length of its path. Where the path ends in its own start, `Spaces` leaves the same room between
/// the last letter and the first one as between the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// It stays as it is, and one that is longer than its path is refused.
    Refuse,
    /// It stays as it is, and one that is longer than its path runs straight on at both ends, or at the end where
    /// [`Align`](super::Align) leaves it. A closed path has no end to run on from.
    RunOn,
    /// The rooms between the letters all grow or shrink by the same length. A single letter goes where [`Align`](super::Align) says.
    Spaces,
    /// The letters get wider or narrower.
    Letters,
    /// The whole text gets larger or smaller.
    Size,
}
