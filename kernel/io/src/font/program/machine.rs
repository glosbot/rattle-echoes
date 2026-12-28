// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The machine that reads the instructions: its stack, its functions, choices, jumps and numbers. The instructions that
//! move points are in `points`.

use super::MOST_STEPS;
use super::numbers::{PIXEL, Pair, Rounding, UNIT, along, direction, minus};
use super::state::{State, Zone};
use crate::font::{Error, Result, error};
use num::Fault;

/// Below this cosine, in 16384ths, points would run away when they move along one direction until they have moved along
/// another one: then the way counts as it is. It is the limit of the program that the format comes from.
const LEAST_COSINE: i32 = 0x400;

/// So many points that an instruction moves at once count as one more, see `MOST_STEPS`.
const POINTS_A_STEP: usize = 8;

/// How deep functions may call each other, and how many numbers may wait on the stack.
const DEEPEST: usize = 256;
const MOST_NUMBERS: usize = 1 << 16;

/// Windows takes 96 pixels for an inch where no screen says anything else.
const PIXELS_PER_INCH: i32 = 96;
const POINTS_PER_INCH: i32 = 72;

/// Where a function begins: in which of the three programs, and where in it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Function {
    program: usize,
    start: usize,
}

/// What the programs of a font leave for each other.
#[derive(Clone, Debug)]
pub(super) struct Memory {
    pub functions: Vec<Option<Function>>,
    /// Instructions that the font itself has added.
    pub added: Vec<(u8, Function)>,
    pub stored: Vec<i32>,
    /// The list 'cvt ', in 64ths of a pixel.
    pub distances: Vec<i32>,
    /// The place of a variable font on its axes in 16384ths, empty for any other font.
    pub place: Vec<i32>,
    /// The font's points that belong to no letter.
    pub own: Zone,
    pub state: State,
    /// Pixels for the size of the letters.
    pub size: i32,
}

struct Call {
    back: (usize, usize),
    function: Function,
    /// How often it is still to be run, this time included.
    times: i32,
}

pub(super) struct Machine<'a> {
    pub memory: Memory,
    pub letter: Zone,
    programs: [&'a [u8]; 3],
    program: usize,
    /// The place of the next byte in the program.
    at: usize,
    stack: Vec<i32>,
    calls: Vec<Call>,
    /// How many more instructions it may do.
    pub left: usize,
}

impl<'a> Machine<'a> {
    pub fn new(memory: Memory, programs: [&'a [u8]; 3], letter: Zone) -> Machine<'a> {
        Machine { memory, letter, programs, program: 0, at: 0, stack: Vec::new(), calls: Vec::new(), left: MOST_STEPS }
    }

    /// Runs one of the three programs to its end.
    pub fn run(&mut self, program: usize) -> Result<()> {
        (self.program, self.at) = (program, 0);
        self.stack.clear();
        loop {
            if self.at >= self.programs[self.program].len() {
                // Only a function has to say where it ends.
                return if self.calls.is_empty() { Ok(()) } else { damaged("has a function without an end") };
            }
            self.spend(1)?;
            let code = self.byte()?;
            self.step(code)?;
        }
    }

    fn spend(&mut self, steps: usize) -> Result<()> {
        let Some(left) = self.left.checked_sub(steps) else {
            return damaged(&format!("takes more than {MOST_STEPS} steps for a letter"));
        };
        self.left = left;
        Ok(())
    }

    /// Counts what an instruction does with all points of the letter.
    pub fn spend_points(&mut self) -> Result<()> {
        self.spend(self.letter.now.len() / POINTS_A_STEP)
    }

    fn byte(&mut self) -> Result<u8> {
        let Some(&byte) = self.programs[self.program].get(self.at) else { return damaged("ends too early") };
        self.at += 1;
        Ok(byte)
    }

    fn word(&mut self) -> Result<i32> {
        Ok(i32::from(i16::from_be_bytes([self.byte()?, self.byte()?])))
    }

    pub fn state(&mut self) -> &mut State {
        &mut self.memory.state
    }

    pub fn pop(&mut self) -> Result<i32> {
        self.stack.pop().map_or_else(|| damaged("takes a number that is not there"), Ok)
    }

    /// A number that says which one of several.
    pub fn index(&mut self) -> Result<usize> {
        usize::try_from(self.pop()?).or_else(|_| damaged("counts with a negative number"))
    }

    pub fn push(&mut self, value: i32) -> Result<()> {
        if self.stack.len() >= MOST_NUMBERS {
            return damaged("puts too many numbers aside");
        }
        self.stack.push(value);
        Ok(())
    }

    /// Replaces the last number.
    fn one(&mut self, made: impl Fn(i32) -> i32) -> Result<()> {
        let a = self.pop()?;
        self.push(made(a))
    }

    /// Replaces the last two numbers.
    fn two(&mut self, made: impl Fn(i32, i32) -> i32) -> Result<()> {
        let (b, a) = (self.pop()?, self.pop()?);
        self.push(made(a, b))
    }

    fn step(&mut self, code: u8) -> Result<()> {
        match code {
            0x00..=0x0E | 0x86..=0x87 => self.directions(code),
            0x10..=0x12 => {
                let point = self.index()?;
                self.state().reference[usize::from(code - 0x10)] = point;
                Ok(())
            }
            0x13..=0x16 => self.zones(code),
            0x17 => {
                let times = self.pop()?;
                self.state().repeat = usize::try_from(times).unwrap_or(0);
                Ok(())
            }
            0x18 => self.rounding(Rounding::TO_GRID),
            0x19 => self.rounding(Rounding::TO_HALF_GRID),
            0x1A => self.set(|state, value| state.least = value),
            0x1B => self.skip(false), // ELSE after the part that was chosen
            0x1C => {
                let step = self.pop()?;
                self.jump(step)
            }
            0x1D => self.set(|state, value| state.cut_in = value),
            0x1E => self.set(|state, value| state.single_cut_in = value),
            0x1F => self.set(|state, value| state.single = value.wrapping_mul(PIXEL)),
            0x20..=0x26 | 0x8A => self.stack_only(code),
            0x2A..=0x2D | 0x89 => self.functions(code),
            0x3D => self.rounding(Rounding::TO_DOUBLE_GRID),
            0x40 | 0x41 | 0xB0..=0xBF => self.numbers(code),
            0x42..=0x45 | 0x70 | 0x73..=0x75 => self.lists(code),
            0x4B => self.push(self.memory.size), // MPPEM: the size in pixels
            0x4C => self.push(self.memory.size * POINTS_PER_INCH / PIXELS_PER_INCH), // MPS: the size in points
            0x4D | 0x4E => {
                self.state().flip = code == 0x4D;
                Ok(())
            }
            0x4F | 0x7E | 0x7F | 0x85 | 0x8D => self.pop().map(|_| ()), // settings for the filling of pixels
            0x50..=0x57 | 0x5A..=0x5C => self.questions(code),
            0x58 => {
                if self.pop()? == 0 {
                    self.skip(true)
                } else {
                    Ok(())
                }
            }
            0x59 => Ok(()), // EIF
            0x5E => self.set(|state, value| state.delta_base = value),
            0x5F => self.set(|state, value| state.delta_shift = value),
            0x60..=0x6F | 0x8B | 0x8C => self.sums(code),
            0x76 | 0x77 => {
                // S45ROUND counts in halves of the diagonal of a pixel.
                let grid = if code == 0x76 { UNIT } else { 0x2D41 };
                let byte = self.pop()?;
                match Rounding::described(byte, grid) {
                    Some(rounding) => self.rounding(rounding),
                    None => missing(format!("the font rounds in a way ({byte}) that its format keeps for later")),
                }
            }
            0x78 | 0x79 => {
                let (asked, step) = (self.pop()?, self.pop()?);
                if (asked != 0) == (code == 0x78) { self.jump(step) } else { Ok(()) }
            }
            0x7A => self.rounding(Rounding::OFF),
            0x7C => self.rounding(Rounding::UP_TO_GRID),
            0x7D => self.rounding(Rounding::DOWN_TO_GRID),
            0x88 => {
                let asked = self.pop()?;
                // The version of Windows' program for fonts, in black and white and not turned.
                let mut told = if asked & 1 != 0 { VERSION } else { 0 };
                // Whether the font is one with variations.
                if asked & 8 != 0 && !self.memory.place.is_empty() {
                    told |= 1 << 10;
                }
                self.push(told)
            }
            0x8E => self.instruction_control(),
            // GETVARIATION: the place on each axis, the first one first. Only fonts with variations have it.
            0x91 if !self.memory.place.is_empty() => {
                for i in 0..self.memory.place.len() {
                    self.push(self.memory.place[i])?;
                }
                Ok(())
            }
            _ => {
                let added = self.memory.added.iter().rev().find(|(added, _)| *added == code).copied();
                if let Some((_, function)) = added {
                    return self.call(function, 1);
                }
                if self.point_instruction(code)? {
                    return Ok(());
                }
                missing(format!("the font uses the instruction {code:#04x}, which this program does not know"))
            }
        }
    }

    fn set(&mut self, how: impl Fn(&mut State, i32)) -> Result<()> {
        let value = self.pop()?;
        how(self.state(), value);
        Ok(())
    }

    fn rounding(&mut self, rounding: Rounding) -> Result<()> {
        self.state().rounding = rounding;
        Ok(())
    }

    /// PUSHB, PUSHW, NPUSHB and NPUSHW: numbers that stand in the program.
    fn numbers(&mut self, code: u8) -> Result<()> {
        let count = match code {
            0x40 | 0x41 => self.byte()?,
            _ => (code & 7) + 1,
        };
        for _ in 0..count {
            let value = if matches!(code, 0x41 | 0xB8..) { self.word()? } else { i32::from(self.byte()?) };
            self.push(value)?;
        }
        Ok(())
    }

    /// DUP, POP, CLEAR, SWAP, DEPTH, CINDEX, MINDEX and ROLL.
    fn stack_only(&mut self, code: u8) -> Result<()> {
        match code {
            0x20 => {
                let value = self.pop()?;
                self.push(value)?;
                self.push(value)
            }
            0x21 => self.pop().map(|_| ()),
            0x22 => {
                self.stack.clear();
                Ok(())
            }
            0x24 => self.push(self.stack.len() as i32),
            _ => {
                // How far down the number is that comes to the top.
                let down = match code {
                    0x23 => 2,
                    0x8A => 3,
                    _ => self.index()?,
                };
                let count = self.stack.len();
                if down == 0 || down > count {
                    return damaged("takes a number that is not there");
                }
                let value = if code == 0x25 { self.stack[count - down] } else { self.stack.remove(count - down) };
                self.push(value)
            }
        }
    }

    /// LOOPCALL, CALL, FDEF, ENDF and IDEF.
    fn functions(&mut self, code: u8) -> Result<()> {
        match code {
            0x2A | 0x2B => {
                let number = self.index()?;
                let times = if code == 0x2A { self.pop()? } else { 1 };
                let Some(&Some(function)) = self.memory.functions.get(number) else {
                    return damaged("calls a function that is not there");
                };
                self.call(function, times)
            }
            0x2D => {
                let Some(mut call) = self.calls.pop() else { return damaged("ends a function outside of one") };
                call.times -= 1;
                if call.times > 0 {
                    self.at = call.function.start;
                    self.calls.push(call);
                } else {
                    (self.program, self.at) = call.back;
                }
                Ok(())
            }
            _ => {
                let number = self.index()?;
                let function = Function { program: self.program, start: self.at };
                if code == 0x89 {
                    self.memory.added.push((number as u8, function));
                } else {
                    // Some fonts have more functions than they say.
                    if number >= self.memory.functions.len() && number <= usize::from(u16::MAX) {
                        self.memory.functions.resize(number + 1, None);
                    }
                    let Some(place) = self.memory.functions.get_mut(number) else {
                        return damaged("has a function with a number that is too large");
                    };
                    *place = Some(function);
                }
                while self.byte_of_instruction()? != 0x2D {}
                Ok(())
            }
        }
    }

    fn call(&mut self, function: Function, times: i32) -> Result<()> {
        if self.calls.len() >= DEEPEST {
            return damaged("has functions that call each other for ever");
        }
        if times > 0 {
            self.calls.push(Call { back: (self.program, self.at), function, times });
            (self.program, self.at) = (function.program, function.start);
        }
        Ok(())
    }

    /// Reads an instruction without doing it, with the numbers that belong to it.
    fn byte_of_instruction(&mut self) -> Result<u8> {
        let code = self.byte()?;
        self.at += match code {
            0x40 => usize::from(self.byte()?),
            0x41 => 2 * usize::from(self.byte()?),
            0xB0..=0xB7 => usize::from(code - 0xB0) + 1,
            0xB8..=0xBF => 2 * usize::from(code - 0xB8) + 2,
            _ => 0,
        };
        Ok(code)
    }

    /// Goes on after the EIF that belongs to this place, or after its ELSE.
    fn skip(&mut self, or_else: bool) -> Result<()> {
        let mut depth = 0;
        loop {
            match self.byte_of_instruction()? {
                0x58 => depth += 1,
                0x59 if depth == 0 => return Ok(()),
                0x59 => depth -= 1,
                0x1B if depth == 0 && or_else => return Ok(()),
                _ => {}
            }
        }
    }

    /// The step counts from the instruction itself, which has one byte.
    fn jump(&mut self, step: i32) -> Result<()> {
        match (self.at - 1).checked_add_signed(step as isize) {
            Some(at) => {
                self.at = at;
                Ok(())
            }
            None => damaged("jumps out of itself"),
        }
    }

    /// LT, LTEQ, GT, GTEQ, EQ, NEQ, ODD, EVEN, AND, OR and NOT.
    fn questions(&mut self, code: u8) -> Result<()> {
        // Whole pixels, whatever rounding is set.
        let odd = |a: i32| Rounding::TO_GRID.of(a) & PIXEL != 0;
        match code {
            0x50 => self.two(|a, b| i32::from(a < b)),
            0x51 => self.two(|a, b| i32::from(a <= b)),
            0x52 => self.two(|a, b| i32::from(a > b)),
            0x53 => self.two(|a, b| i32::from(a >= b)),
            0x54 => self.two(|a, b| i32::from(a == b)),
            0x55 => self.two(|a, b| i32::from(a != b)),
            0x56 => self.one(|a| i32::from(odd(a))),
            0x57 => self.one(|a| i32::from(!odd(a))),
            0x5A => self.two(|a, b| i32::from(a != 0 && b != 0)),
            0x5B => self.two(|a, b| i32::from(a != 0 || b != 0)),
            _ => self.one(|a| i32::from(a == 0)),
        }
    }

    /// ADD, SUB, DIV, MUL, ABS, NEG, FLOOR, CEILING, ROUND, NROUND, MAX and MIN.
    fn sums(&mut self, code: u8) -> Result<()> {
        let rounding = self.memory.state.rounding;
        match code {
            0x60 => self.two(i32::wrapping_add),
            0x61 => self.two(i32::wrapping_sub),
            0x62 => {
                let (b, a) = (self.pop()?, self.pop()?);
                if b == 0 {
                    return damaged("divides by 0");
                }
                self.push((i64::from(a) * i64::from(PIXEL) / i64::from(b)) as i32)
            }
            0x63 => self.two(|a, b| ((i64::from(a) * i64::from(b) + i64::from(PIXEL / 2)) >> 6) as i32),
            0x64 => self.one(i32::wrapping_abs),
            0x65 => self.one(i32::wrapping_neg),
            0x66 => self.one(|a| a & -PIXEL),
            0x67 => self.one(|a| a.wrapping_add(PIXEL - 1) & -PIXEL),
            0x68..=0x6B => self.one(|a| rounding.of(a)),
            0x6C..=0x6F => Ok(()), // the compensation for a printer's ink, which is 0
            0x8B => self.two(i32::max),
            _ => self.two(i32::min),
        }
    }

    /// WS, RS, WCVTP, RCVT, WCVTF and DELTAC1 to 3: the storage and the list of distances.
    fn lists(&mut self, code: u8) -> Result<()> {
        if matches!(code, 0x73..=0x75) {
            for _ in 0..self.index()? {
                let (which, exception) = (self.index()?, self.pop()?);
                if let Some(by) = self.exception(exception, i32::from(code - 0x73)) {
                    let place = self.distance(which)?;
                    *place = place.wrapping_add(by);
                }
            }
            return Ok(());
        }
        let value = if matches!(code, 0x43 | 0x45) { 0 } else { self.pop()? };
        let which = self.index()?;
        match code {
            0x42 | 0x43 => {
                let Some(place) = self.memory.stored.get_mut(which) else {
                    return damaged("stores more numbers than it says");
                };
                if code == 0x42 {
                    *place = value;
                    return Ok(());
                }
                let value = *place;
                self.push(value)
            }
            0x45 => {
                let value = *self.distance(which)?;
                self.push(value)
            }
            _ => {
                *self.distance(which)? = if code == 0x44 { value } else { value.wrapping_mul(PIXEL) };
                Ok(())
            }
        }
    }

    /// A distance of the list 'cvt '.
    pub fn distance(&mut self, which: usize) -> Result<&mut i32> {
        self.memory.distances.get_mut(which).map_or_else(|| damaged("asks for a distance that is not in its list"), Ok)
    }

    /// How far an exception for one size moves something, `None` when it is for another size. `range` is 0, 1 or 2.
    pub fn exception(&self, exception: i32, range: i32) -> Option<i32> {
        let State { delta_base, delta_shift, .. } = self.memory.state;
        if delta_base + 16 * range + (exception >> 4 & 15) != self.memory.size {
            return None;
        }
        let steps = (exception & 15) - 8;
        Some((if steps >= 0 { steps + 1 } else { steps }) * (PIXEL >> delta_shift.clamp(0, 6)))
    }

    /// INSTCTRL, which only the program for a size may use.
    fn instruction_control(&mut self) -> Result<()> {
        let (which, value) = (self.pop()?, self.pop()?);
        if self.program == 1 {
            match which {
                1 => self.state().off = value != 0,
                2 => self.state().plain = value != 0,
                _ => {} // settings for letters in shades or colours
            }
        }
        Ok(())
    }

    /// SVTCA, SPVTCA, SFVTCA, SPVTL, SFVTL, SPVFS, SFVFS, GPV, GFV, SFVTPV and SDPVTL.
    fn directions(&mut self, code: u8) -> Result<()> {
        let axis = if code & 1 == 0 { [0, UNIT] } else { [UNIT, 0] };
        match code {
            0x00..=0x05 => {
                self.direct(code < 4, !matches!(code, 2 | 3), axis);
                if code < 2 {
                    self.state().cosine = UNIT;
                }
            }
            0x06..=0x09 | 0x86 | 0x87 => {
                let (a, b) = (self.index()?, self.index()?);
                let turned = |step: Pair| {
                    // A line of no length counts as one to the right.
                    let [x, y] = direction(step).unwrap_or([UNIT, 0]);
                    if code & 1 == 0 { [x, y] } else { [-y, x] }
                };
                let now = turned(minus(self.zone(1).now(b)?, self.zone(2).now(a)?));
                if code < 0x80 {
                    self.direct(code < 8, code >= 8, now);
                } else {
                    let before = turned(minus(self.zone(1).before(b)?, self.zone(2).before(a)?));
                    self.direct(true, false, now);
                    self.state().dual = before;
                }
            }
            0x0A | 0x0B => {
                let (y, x) = (self.pop()?, self.pop()?);
                let short = |v: i32| i32::from(v as i16);
                self.direct(code == 0x0A, code == 0x0B, [short(x), short(y)]);
            }
            0x0C | 0x0D => {
                let State { projection, freedom, .. } = self.memory.state;
                let [x, y] = if code == 0x0C { projection } else { freedom };
                self.push(x)?;
                self.push(y)?;
            }
            _ => {
                self.state().freedom = self.memory.state.projection;
                self.state().cosine = UNIT;
            }
        }
        Ok(())
    }

    fn direct(&mut self, projection: bool, freedom: bool, way: Pair) {
        let state = self.state();
        if projection {
            (state.projection, state.dual) = (way, way);
        }
        if freedom {
            state.freedom = way;
        }
        let cosine = along(state.projection, state.freedom);
        state.cosine = match cosine {
            _ if cosine.abs() >= LEAST_COSINE => cosine,
            ..0 => -UNIT,
            _ => UNIT,
        };
    }

    /// SZP0, SZP1, SZP2 and SZPS.
    fn zones(&mut self, code: u8) -> Result<()> {
        let letter = self.which_zone()?;
        match code {
            0x16 => self.state().letter = [letter; 3],
            _ => self.state().letter[usize::from(code - 0x13)] = letter,
        }
        Ok(())
    }

    /// Whether a number means the letter's points; otherwise it means the font's own.
    pub fn which_zone(&mut self) -> Result<bool> {
        match self.pop()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => damaged("names points that no font has"),
        }
    }

    /// The points to which one of the three pointers leads.
    pub fn zone(&self, pointer: usize) -> &Zone {
        if self.memory.state.letter[pointer] { &self.letter } else { &self.memory.own }
    }

    pub fn zone_mut(&mut self, pointer: usize) -> &mut Zone {
        if self.memory.state.letter[pointer] { &mut self.letter } else { &mut self.memory.own }
    }
}

/// What GETINFO tells. Fonts ask for it to know what a program can do.
const VERSION: i32 = 42;

/// The error for something that this program does not do.
pub(super) fn missing<T>(text: String) -> Result<T> {
    Err(Error { fault: Fault::Missing, text, case: None })
}

/// The error for a program that cannot be right.
pub(super) fn damaged<T>(what: &str) -> Result<T> {
    error(format!("the font is damaged: a program in it {what}"))
}
