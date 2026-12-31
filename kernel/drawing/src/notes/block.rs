// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The words of a dimension: the number with its signs, its tolerance, brackets and box, laid out on one baseline.

use super::{Style, deviations};
use crate::font::width;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// What stands beside the number of a dimension.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Label {
    /// How many times the feature is there: 4 writes "4x " before all else. 0 and 1 write nothing.
    pub count: u32,
    /// Stands before the number and before the sign of its kind: "S" gives "S⌀" for a ball.
    pub prefix: String,
    /// Stands after the number and its tolerance.
    pub suffix: String,
    /// How exactly the size has to be kept.
    pub tolerance: Tolerance,
    /// A size for information only, in brackets.
    pub reference: bool,
    /// A theoretically exact size, in a box (ISO 1101).
    pub basic: bool,
}

/// The tolerance of a dimension. All deviations are sizes of the part in millimetres, or degrees for an angle.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Tolerance {
    /// None is written.
    #[default]
    None,
    /// The same above and below: ±0.1.
    Symmetric(f64),
    /// The upper and the lower deviation, one over the other.
    Deviations(f64, f64),
    /// The same, written as the largest and the smallest size.
    Limits(f64, f64),
    /// A class of ISO 286 such as "H7", written behind the number.
    Fit(String),
    /// The class and behind it, in brackets, its two deviations from the table.
    FitDeviations(String),
}

/// A number as it stands on a drawing: at most `decimals` digits after the sign, zeros at the end left off, never "-0".
pub fn number(value: f64, decimals: u8, comma: bool) -> String {
    let mut text = format!("{:.*}", usize::from(decimals), value);
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if text == "-0" {
        text.remove(0);
    }
    if comma { text.replace('.', ",") } else { text }
}

/// Deviations are microns: four decimals keep the half of an odd tolerance.
const FINE: u8 = 4;

/// The two numbers of a stack with the same count of decimals. Signed deviations carry a sign, but not a zero.
fn pair(upper: f64, lower: f64, signed: bool, decimals: u8, comma: bool) -> [String; 2] {
    let texts = [upper, lower].map(|v| number(v, decimals, false));
    let count = |t: &String| t.split_once('.').map_or(0, |(_, after)| after.len());
    let most = count(&texts[0]).max(count(&texts[1])) as u8;
    [upper, lower].map(|v| {
        let zero = signed && number(v, decimals, false) == "0";
        let mut text = if zero { "0".to_string() } else { format!("{:.*}", usize::from(most), v) };
        if signed && v > 0.0 && !zero {
            text.insert(0, '+');
        }
        if comma { text.replace('.', ",") } else { text }
    })
}

/// Words and boxes beside each other on the baseline y = 0, beginning at x = 0.
#[derive(Default)]
pub(super) struct Block {
    pub(super) ink: Ink,
    pub(super) width: f64,
    /// The highest and the lowest place of the ink, from the baseline.
    pub(super) top: f64,
    pub(super) bottom: f64,
}

impl Block {
    /// Words on a baseline at the height `y`, at the right end.
    pub(super) fn text(&mut self, text: &str, height: f64, y: f64) -> Result<()> {
        if !text.is_empty() {
            let wide = self.put(text, self.width, height, y)?;
            self.width += wide;
        }
        Ok(())
    }

    /// Writes words at a place, takes what reaches above and below them into account, and gives their width.
    fn put(&mut self, text: &str, x: f64, height: f64, y: f64) -> Result<f64> {
        self.ink.write(Vec2::new(x, y), height, Anchor::Left, text);
        let written = self.ink.words.last().ok_or_else(|| Error::broken("words that were not written"))?;
        for stroke in crate::font::strokes(written)? {
            let [low, high] = crate::flat::bounds(&stroke);
            self.bottom = self.bottom.min(low.y);
            self.top = self.top.max(high.y);
        }
        self.top = self.top.max(y + height);
        self.bottom = self.bottom.min(y);
        width(text, height)
    }

    /// One line of words over another, both smaller than the number beside them.
    fn stack(&mut self, lines: &[String; 2], height: f64) -> Result<()> {
        let small = height / 1.4;
        let begin = self.width + 0.15 * height;
        let mut widest = 0.0f64;
        for (text, y) in lines.iter().zip([small + 0.25 * height, 0.0]) {
            widest = widest.max(self.put(text, begin, small, y)?);
        }
        self.width = begin + widest;
        Ok(())
    }

    /// The same inside a box with a little room.
    fn boxed(self, height: f64) -> Result<Block> {
        let room = 0.3 * height;
        let (low, high) = (self.bottom - room, self.top + room);
        let mut out = Block { width: self.width + 2.0 * room, top: high, bottom: low, ..Block::default() };
        out.ink = self.ink.placed(1.0, 0.0, Vec2::new(room, 0.0))?;
        let right = out.width;
        let corners = [(0.0, low), (right, low), (right, high), (0.0, high), (0.0, low)];
        out.ink.path(&corners.map(|(x, y)| Vec2::new(x, y)), Pen::Thin);
        Ok(out)
    }

    /// The ink with the middle of its baseline at `at`, read in the way of `angle`.
    pub(super) fn centred(&self, at: Vec2, angle: f64) -> Result<Ink> {
        let way = Vec2::new(angle.cos(), angle.sin());
        self.ink.placed(1.0, angle, at - way * (self.width / 2.0))
    }
}

/// The words of a dimension. `main` is the sign of the kind of dimension and the number, `size` the number itself in
/// millimetres of the part, `unit` what stands behind each number ("°" for angles, else nothing).
pub(super) fn words(kind: &str, size: f64, unit: &str, label: &Label, style: &Style) -> Result<Block> {
    let h = style.height;
    let (decimals, comma) = (style.decimals, style.comma);
    let count = if label.count > 1 { format!("{}x ", label.count) } else { String::new() };
    let plain = |v: f64| format!("{}{unit}", number(v, decimals, comma));
    let mut block = Block::default();
    let open = if label.reference { "(" } else { "" };
    let lead = format!("{open}{count}{}{kind}", label.prefix);
    let finite = |v: f64| if v.is_finite() { Ok(()) } else { Err(Error::argument("a tolerance is a number")) };
    let ordered = |upper: f64, lower: f64| {
        finite(upper)?;
        finite(lower)?;
        if upper > lower { Ok(()) } else { Err(Error::argument("the upper deviation lies above the lower one")) }
    };
    let fit_of = |class: &str| {
        if unit.is_empty() { deviations(size, class) } else { Err(Error::argument("an angle has no fit of ISO 286")) }
    };
    match &label.tolerance {
        Tolerance::None => block.text(&format!("{lead}{}{}", plain(size), label.suffix), h, 0.0)?,
        Tolerance::Symmetric(both) => {
            finite(*both)?;
            if *both <= 0.0 {
                return Err(Error::argument("a symmetric tolerance is above 0"));
            }
            let both = number(*both, FINE, comma);
            block.text(&format!("{lead}{} ±{both}{unit}{}", plain(size), label.suffix), h, 0.0)?;
        }
        Tolerance::Deviations(upper, lower) => {
            ordered(*upper, *lower)?;
            block.text(&format!("{lead}{}", plain(size)), h, 0.0)?;
            block.stack(&pair(*upper, *lower, true, FINE, comma).map(|t| t + unit), h)?;
        }
        Tolerance::Limits(upper, lower) => {
            ordered(*upper, *lower)?;
            block.text(&lead, h, 0.0)?;
            block.stack(&pair(size + upper, size + lower, false, FINE, comma).map(|t| t + unit), h)?;
        }
        Tolerance::Fit(class) => {
            fit_of(class)?;
            block.text(&format!("{lead}{} {class}{}", plain(size), label.suffix), h, 0.0)?;
        }
        Tolerance::FitDeviations(class) => {
            let found = fit_of(class)?;
            block.text(&format!("{lead}{} {class} (", plain(size)), h, 0.0)?;
            block.stack(&pair(found.upper, found.lower, true, FINE, comma), h)?;
            block.text(")", h, 0.0)?;
        }
    }
    // With one line of words the suffix stands in it already; after a stack it follows as words of its own
    if matches!(label.tolerance, Tolerance::Deviations(..) | Tolerance::Limits(..) | Tolerance::FitDeviations(_)) {
        block.text(&label.suffix, h, 0.0)?;
    }
    if label.reference {
        block.text(")", h, 0.0)?;
    }
    if label.basic { block.boxed(h) } else { Ok(block) }
}
