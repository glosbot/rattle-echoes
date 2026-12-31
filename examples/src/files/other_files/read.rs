// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a plotter or a viewer reads out of the bytes of a drawing: the lines with their widths and dashes and the black
//! areas, in millimetres from the lower left corner of the sheet. It reads the SVG and the PDF that the kernel writes,
//! and nothing of the drawing that they were made of.

use echoes_kernel::{Error, Result, Vec2};

/// A line of the file as straight steps fine enough to see.
pub(super) struct Line {
    pub points: Vec<Vec2>,
    pub width: f64,
    /// Lengths of dashes and gaps in turn; empty for a whole line.
    pub dashes: Vec<f64>,
}

/// Everything that a file draws.
pub(super) struct Drawn {
    pub size: Vec2,
    pub pages: usize,
    pub lines: Vec<Line>,
    /// The black areas, each with its borders.
    pub areas: Vec<Vec<Vec<Vec2>>>,
    /// How many lines of words the file says that it has.
    pub words: usize,
    /// The length of all curves, borders of black areas too, measured on the curves and not on the steps.
    pub length: f64,
}

impl Default for Drawn {
    fn default() -> Drawn {
        Drawn { size: Vec2::ZERO, pages: 0, lines: Vec::new(), areas: Vec::new(), words: 0, length: 0.0 }
    }
}

/// The path that is being read.
#[derive(Default)]
pub(super) struct Pen {
    pub runs: Vec<Vec<Vec2>>,
    pub length: f64,
}

impl Pen {
    pub fn to(&mut self, point: Vec2) {
        self.runs.push(vec![point]);
    }

    fn at(&self) -> Vec2 {
        self.runs.last().and_then(|run| run.last()).copied().unwrap_or(Vec2::ZERO)
    }

    pub fn line(&mut self, to: Vec2) {
        self.length += (to - self.at()).length();
        self.push(to);
    }

    fn push(&mut self, point: Vec2) {
        if let Some(run) = self.runs.last_mut() {
            run.push(point);
        }
    }

    /// A curve by its point and its way for a parameter from 0 to 1: measured with 24 places of Gauss's rule and cut
    /// into steps of about a millimetre.
    pub fn curve(&mut self, point: impl Fn(f64) -> Vec2, speed: impl Fn(f64) -> f64) {
        const PLACES: [(f64, f64); 4] = [
            (-0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
            (-0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
            (0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
            (0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
        ];
        let mut length = 0.0;
        for part in 0..6 {
            for (place, weight) in PLACES {
                length += weight / 12.0 * speed((f64::from(part) + (place + 1.0) / 2.0) / 6.0);
            }
        }
        self.length += length;
        let steps = (length / 0.8).ceil().clamp(2.0, 64.0);
        for step in 1..=steps as u32 {
            self.push(point(f64::from(step) / steps));
        }
    }

    pub fn bezier(&mut self, to: [Vec2; 3]) {
        let [a, b, c, d] = [self.at(), to[0], to[1], to[2]];
        let point = |t: f64| {
            let s = 1.0 - t;
            a * (s * s * s) + b * (3.0 * s * s * t) + c * (3.0 * s * t * t) + d * (t * t * t)
        };
        let speed = |t: f64| {
            let s = 1.0 - t;
            ((b - a) * (3.0 * s * s) + (c - b) * (6.0 * s * t) + (d - c) * (3.0 * t * t)).length()
        };
        self.curve(point, speed);
    }

    /// Gives what was read so far to the file: as lines of a width, or as the borders of one black area.
    pub fn stroke(&mut self, into: &mut Drawn, width: f64, dashes: &[f64]) {
        into.length += std::mem::take(&mut self.length);
        for points in self.runs.drain(..).filter(|run| run.len() > 1) {
            into.lines.push(Line { points, width, dashes: dashes.to_vec() });
        }
    }

    pub fn fill(&mut self, into: &mut Drawn) {
        into.length += std::mem::take(&mut self.length);
        into.areas.push(std::mem::take(&mut self.runs));
    }
}

pub(super) fn number(text: &str) -> Result<f64> {
    text.parse().map_err(|_| Error::argument(format!("\"{text}\" is not a number")))
}
