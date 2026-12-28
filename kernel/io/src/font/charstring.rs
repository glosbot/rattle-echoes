// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Runs the program that draws a letter of 'CFF ' or 'CFF2' (a 'Type 2 charstring', Adobe technical note 5177).

use super::bytes::Bytes;
use super::cff::{Cff, Group, List};
use super::dict::small;
use super::glyf::push;
use super::store::Store;
use super::{Error, Result, error};
use num::{Fault, Vec2};
use sketch::letters::{Contour, Outline, Piece};

/// Subroutines may call each other this deep; the format allows 10.
const DEEPEST: usize = 10;
/// How many steps a letter may take, so that a damaged file can't keep us busy for ever.
const MOST_STEPS: usize = 1_000_000;
/// The numbers that may wait, and the ones that a program can put aside.
const MOST_NUMBERS: usize = 513;
const ASIDE: usize = 32;

const OP_HFLEX: u16 = 12 << 8 | 34;
const OP_FLEX: u16 = 12 << 8 | 35;
const OP_HFLEX1: u16 = 12 << 8 | 36;
const OP_FLEX1: u16 = 12 << 8 | 37;

/// The outline of a letter in the numbers of its program, and for a letter that is built from two others the step of the
/// second and the two codes.
pub(super) fn run<'a>(
    font: &Cff,
    cff: Bytes<'a>,
    group: &Group,
    store: Option<Store<'a>>,
    place: &'a [f64],
    program: Bytes<'a>,
) -> Result<(Outline, Option<[f64; 4]>)> {
    let mut run = Run {
        cff,
        global: font.global,
        local: group.subroutines,
        two: font.two,
        store,
        place,
        variations: group.variations,
        scalars: None,
        stack: Vec::new(),
        aside: [0.0; ASIDE],
        at: Vec2::ZERO,
        stems: 0,
        width_seen: font.two,
        steps: 0,
        open: None,
        outline: Outline::default(),
        built: None,
    };
    if !run.run(program, 0)? && !font.two {
        return Err(cff.wrong("has a letter without an end"));
    }
    run.close();
    Ok((run.outline, run.built))
}

struct Run<'a> {
    cff: Bytes<'a>,
    global: List,
    local: List,
    two: bool,
    store: Option<Store<'a>>,
    place: &'a [f64],
    /// The part of the store for `blend`, and how much each of its regions counts.
    variations: u16,
    scalars: Option<Vec<f64>>,
    stack: Vec<f64>,
    aside: [f64; ASIDE],
    at: Vec2,
    /// Hints count only because some instructions carry one bit for each.
    stems: usize,
    width_seen: bool,
    steps: usize,
    open: Option<Contour>,
    outline: Outline,
    built: Option<[f64; 4]>,
}

impl<'a> Run<'a> {
    /// Gives whether the letter has ended, and not only this subroutine.
    fn run(&mut self, code: Bytes<'a>, depth: usize) -> Result<bool> {
        if depth > DEEPEST {
            return Err(self.cff.wrong("has subroutines that call each other too deeply"));
        }
        let mut at = 0;
        while at < code.len() {
            self.steps += 1;
            if self.steps > MOST_STEPS {
                return Err(self.cff.wrong("has a letter that never ends"));
            }
            let b = code.u8(at)?;
            at += 1;
            match b {
                28 => {
                    self.stack.push(f64::from(code.i16(at)?));
                    at += 2;
                }
                255 => {
                    self.stack.push(f64::from(code.u32(at)? as i32) / 65536.0);
                    at += 4;
                }
                32..=254 => self.stack.push(small(code, b, &mut at)?),
                10 | 29 => {
                    let number = self.pop()?;
                    let list = if b == 10 { self.local } else { self.global };
                    if self.run(list.subroutine(self.cff, number)?, depth + 1)? {
                        return Ok(true);
                    }
                }
                11 if !self.two => return Ok(false),
                14 if !self.two => {
                    let odd = self.stack.len() == 1 || self.stack.len() == 5;
                    self.width(odd);
                    if let [x, y, base, accent] = self.stack[..] {
                        self.built = Some([x, y, base, accent]);
                    } else if !self.stack.is_empty() {
                        return Err(self.cff.wrong("has a letter that ends with numbers left"));
                    }
                    return Ok(true);
                }
                15 if self.two => {
                    let number = self.pop()?;
                    self.variations = number as u16;
                    self.scalars = None;
                    self.stack.clear();
                }
                16 if self.two => self.blend()?,
                1 | 3 | 18 | 23 | 19 | 20 => {
                    // Hints. The two masks (19, 20) may follow the last ones without an instruction in between.
                    let odd = self.stack.len() % 2 == 1;
                    self.width(odd);
                    self.stems += self.stack.len() / 2;
                    self.stack.clear();
                    if b == 19 || b == 20 {
                        at += self.stems.div_ceil(8);
                    }
                }
                _ => {
                    let operator = if b == 12 {
                        at += 1;
                        12 << 8 | u16::from(code.u8(at - 1)?)
                    } else {
                        u16::from(b)
                    };
                    if !self.sum(operator)? {
                        self.draw(operator)?;
                        self.stack.clear();
                    }
                }
            }
            if self.stack.len() > MOST_NUMBERS {
                return Err(self.cff.wrong("has a letter with too many numbers"));
            }
        }
        Ok(false)
    }

    fn pop(&mut self) -> Result<f64> {
        self.stack.pop().ok_or(self.short())
    }

    fn short(&self) -> Error {
        self.cff.wrong("has a letter with a number missing")
    }

    /// Adds to the last numbers their changes at the place of a variable font.
    fn blend(&mut self) -> Result<()> {
        if self.scalars.is_none() {
            let store = self.store.ok_or(self.cff.wrong("blends numbers without a store of variations"))?;
            self.scalars = Some(store.scalars(self.variations, self.place)?);
        }
        let count = self.pop()?;
        let Some(scalars) = &self.scalars else { return Ok(()) };
        let regions = scalars.len();
        let count = if count >= 0.0 && count <= MOST_NUMBERS as f64 { count as usize } else { MOST_NUMBERS };
        let Some(start) = count.checked_mul(regions + 1).and_then(|all| self.stack.len().checked_sub(all)) else {
            return Err(self.cff.wrong("has a letter with a number missing"));
        };
        for i in 0..count {
            for (k, scalar) in scalars.iter().enumerate() {
                self.stack[start + i] += self.stack[start + count + i * regions + k] * scalar;
            }
        }
        self.stack.truncate(start + count);
        Ok(())
    }

    /// The arithmetic, storage and conditional instructions, which leave the numbers in place. False for any other one.
    fn sum(&mut self, operator: u16) -> Result<bool> {
        if operator >> 8 != 12 || self.two {
            return Ok(false);
        }
        let truth = |yes: bool| if yes { 1.0 } else { 0.0 };
        match operator & 0xFF {
            0 => {} // dotsection, an old hint
            3 | 4 | 10 | 11 | 12 | 15 | 24 => {
                let (b, a) = (self.pop()?, self.pop()?);
                let value = match operator & 0xFF {
                    3 => truth(a != 0.0 && b != 0.0),
                    4 => truth(a != 0.0 || b != 0.0),
                    10 => a + b,
                    11 => a - b,
                    12 if b == 0.0 => return Err(self.cff.wrong("has a letter that divides by 0")),
                    12 => a / b,
                    15 => truth(a == b),
                    _ => a * b,
                };
                self.stack.push(value);
            }
            5 | 9 | 14 | 26 => {
                let a = self.pop()?;
                let value = match operator & 0xFF {
                    5 => truth(a == 0.0),
                    9 => a.abs(),
                    14 => -a,
                    _ if a < 0.0 => return Err(self.cff.wrong("has a letter that takes the root of a number below 0")),
                    _ => a.sqrt(),
                };
                self.stack.push(value);
            }
            18 => _ = self.pop()?,
            20 | 21 => {
                let i = self.pop()?;
                if !(i >= 0.0 && i < ASIDE as f64) {
                    return Err(self.cff.wrong("has a letter that puts a number where there is no room"));
                }
                if operator & 0xFF == 20 {
                    self.aside[i as usize] = self.pop()?;
                } else {
                    self.stack.push(self.aside[i as usize]);
                }
            }
            22 => {
                let (v2, v1, s2, s1) = (self.pop()?, self.pop()?, self.pop()?, self.pop()?);
                self.stack.push(if v1 <= v2 { s1 } else { s2 });
            }
            23 => {
                let text = "the font draws a letter with random numbers, which would differ from one time to the next";
                return Err(Error { fault: Fault::Missing, text: text.to_string(), case: None });
            }
            27 => {
                let a = self.pop()?;
                self.stack.extend([a, a]);
            }
            28 => {
                let (b, a) = (self.pop()?, self.pop()?);
                self.stack.extend([b, a]);
            }
            29 => {
                let i = self.pop()?.max(0.0) as usize;
                let from = self.stack.len().checked_sub(1).and_then(|last| last.checked_sub(i));
                let value = self.stack[from.ok_or(self.short())?];
                self.stack.push(value);
            }
            30 => {
                let (by, count) = (self.pop()?, self.pop()?);
                if !(count >= 0.0 && count <= self.stack.len() as f64 && by.is_finite()) {
                    return Err(self.short());
                }
                let start = self.stack.len() - count as usize;
                let part = &mut self.stack[start..];
                if !part.is_empty() {
                    let by = (by as i64).rem_euclid(part.len() as i64) as usize;
                    part.rotate_right(by);
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The first instruction may have the letter's width before its own numbers. Table 'hmtx' has it too.
    fn width(&mut self, there: bool) {
        if !self.width_seen && there && !self.stack.is_empty() {
            self.stack.remove(0);
        }
        self.width_seen = true;
    }

    fn draw(&mut self, operator: u16) -> Result<()> {
        if let 21 | 22 | 4 = operator {
            let numbers = if operator == 21 { 2 } else { 1 };
            let more = self.stack.len() > numbers;
            self.width(more);
        }
        let s = std::mem::take(&mut self.stack);
        let n = s.len();
        let fits = match operator {
            21 => n == 2,
            22 | 4 => n == 1,
            5 => n >= 2 && n.is_multiple_of(2),
            6 | 7 => n >= 1,
            8 => n >= 6 && n.is_multiple_of(6),
            24 => n >= 8 && n % 6 == 2,
            25 => n >= 8 && n.is_multiple_of(2),
            26 | 27 => n >= 4 && n % 4 <= 1,
            30 | 31 => n >= 4 && n % 4 <= 1,
            OP_HFLEX => n == 7,
            OP_FLEX => n == 13,
            OP_HFLEX1 => n == 9,
            OP_FLEX1 => n == 11,
            _ => {
                return error(format!(
                    "the font uses instruction {operator} to draw a letter, which this program doesn't read"
                ));
            }
        };
        if !fits {
            return Err(self.short());
        }
        match operator {
            21 => self.move_by(s[0], s[1]),
            22 => self.move_by(s[0], 0.0),
            4 => self.move_by(0.0, s[0]),
            5 => self.lines(&s)?,
            6 | 7 => {
                for (i, step) in s.iter().enumerate() {
                    // Level and upright lines in turn.
                    if (i % 2 == 0) == (operator == 6) { self.line(*step, 0.0)? } else { self.line(0.0, *step)? }
                }
            }
            8 => self.curves(&s)?,
            24 => {
                self.curves(&s[..n - 2])?;
                self.lines(&s[n - 2..])?;
            }
            25 => {
                self.lines(&s[..n - 6])?;
                self.curves(&s[n - 6..])?;
            }
            26 | 27 => {
                // Curves that begin and end upright (26) or level (27); the first may begin with a step aside.
                let upright = operator == 26;
                let mut aside = if n % 4 == 1 { s[0] } else { 0.0 };
                for c in s[n % 4..].as_chunks::<4>().0 {
                    if upright {
                        self.curve([aside, c[0], c[1], c[2], 0.0, c[3]])?;
                    } else {
                        self.curve([c[0], aside, c[1], c[2], c[3], 0.0])?;
                    }
                    aside = 0.0;
                }
            }
            30 | 31 => {
                // Curves that begin upright and end level, and the other way round, in turn.
                let count = n / 4;
                for i in 0..count {
                    let c = &s[4 * i..4 * i + 4];
                    let last = if i + 1 == count && n % 4 == 1 { s[n - 1] } else { 0.0 };
                    if (i % 2 == 0) == (operator == 31) {
                        self.curve([c[0], 0.0, c[1], c[2], last, c[3]])?;
                    } else {
                        self.curve([0.0, c[0], c[1], c[2], c[3], last])?;
                    }
                }
            }
            OP_HFLEX => {
                self.curve([s[0], 0.0, s[1], s[2], s[3], 0.0])?;
                self.curve([s[4], 0.0, s[5], -s[2], s[6], 0.0])?;
            }
            OP_FLEX => self.curves(&s[..12])?,
            OP_HFLEX1 => {
                self.curve([s[0], s[1], s[2], s[3], s[4], 0.0])?;
                self.curve([s[5], 0.0, s[6], s[7], s[8], -(s[1] + s[3] + s[7])])?;
            }
            _ => {
                let (x, y) = (s[0] + s[2] + s[4] + s[6] + s[8], s[1] + s[3] + s[5] + s[7] + s[9]);
                let (end_x, end_y) = if x.abs() > y.abs() { (s[10], -y) } else { (-x, s[10]) };
                self.curves(&s[..6])?;
                self.curve([s[6], s[7], s[8], s[9], end_x, end_y])?;
            }
        }
        Ok(())
    }

    fn move_by(&mut self, x: f64, y: f64) {
        self.close();
        self.at = self.at + Vec2::new(x, y);
        self.open = Some(Contour { start: self.at, pieces: Vec::new() });
    }

    /// Closes the contour. The next one still counts from where the drawing ended.
    fn close(&mut self) {
        if let Some(mut contour) = self.open.take() {
            let mut end = self.at;
            push(&mut contour.pieces, &mut end, Piece::Line(contour.start));
            if !contour.pieces.is_empty() {
                self.outline.contours.push(contour);
            }
        }
    }

    fn add(&mut self, piece: Piece) -> Result<()> {
        match &mut self.open {
            Some(contour) => {
                push(&mut contour.pieces, &mut self.at, piece);
                Ok(())
            }
            None => Err(self.cff.wrong("has a letter that draws before it says where")),
        }
    }

    fn line(&mut self, x: f64, y: f64) -> Result<()> {
        self.add(Piece::Line(self.at + Vec2::new(x, y)))
    }

    fn lines(&mut self, steps: &[f64]) -> Result<()> {
        for &[x, y] in steps.as_chunks::<2>().0 {
            self.line(x, y)?;
        }
        Ok(())
    }

    fn curve(&mut self, s: [f64; 6]) -> Result<()> {
        let a = self.at + Vec2::new(s[0], s[1]);
        let b = a + Vec2::new(s[2], s[3]);
        self.add(Piece::Cubic(a, b, b + Vec2::new(s[4], s[5])))
    }

    fn curves(&mut self, steps: &[f64]) -> Result<()> {
        for &six in steps.as_chunks::<6>().0 {
            self.curve(six)?;
        }
        Ok(())
    }
}
