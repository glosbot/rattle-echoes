// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The instructions that measure and move points.

use super::machine::{Machine, damaged};
use super::numbers::{Pair, UNIT, WHOLE, along, clamp, minus, ratio, share, stretched};
use super::state::{State, Zone};
use crate::font::Result;

/// From this length on, in 64ths of a pixel, the points between two others go by a factor in 65536ths.
const LONG: i32 = 0x8000;

impl Zone {
    pub fn now(&self, point: usize) -> Result<Pair> {
        self.now.get(point).copied().map_or_else(no_point, Ok)
    }

    pub fn before(&self, point: usize) -> Result<Pair> {
        self.before.get(point).copied().map_or_else(no_point, Ok)
    }

    fn step(&mut self, point: usize, by: Pair, touch: [bool; 2]) -> Result<()> {
        let (Some(now), Some(touched)) = (self.now.get_mut(point), self.touched.get_mut(point)) else {
            return no_point();
        };
        for axis in 0..2 {
            now[axis] = now[axis].wrapping_add(by[axis]);
            touched[axis] |= touch[axis];
        }
        Ok(())
    }
}

fn no_point<T>() -> Result<T> {
    damaged("asks for a point that is not there")
}

impl Machine<'_> {
    /// Does an instruction that has to do with points. False when there is none with this number.
    pub fn point_instruction(&mut self, code: u8) -> Result<bool> {
        match code {
            0x0F => self.crossing()?,
            0x27 => {
                let (b, a) = (self.index()?, self.index()?);
                let apart = self.measure(minus(self.zone(1).now(b)?, self.zone(0).now(a)?));
                let half = apart >> 1;
                self.shift(0, a, half)?;
                self.shift(1, b, half.wrapping_sub(apart))?;
            }
            0x29 => {
                let point = self.index()?;
                let along = self.moves_along();
                let Some(touched) = self.zone_mut(0).touched.get_mut(point) else { return no_point().map(|()| true) };
                for axis in 0..2 {
                    touched[axis] &= !along[axis];
                }
            }
            0x2E | 0x2F => self.fix(code)?,
            0x30 | 0x31 => {
                self.spend_points()?;
                self.interpolate_untouched(usize::from(code == 0x30));
            }
            0x32..=0x37 => self.follow(code)?,
            0x38 => {
                let length = self.pop()?;
                let by = self.memory.state.freedom.map(|v| share(length, v));
                let touch = self.moves_along();
                self.each(|machine, point| machine.zone_mut(2).step(point, by, touch))?;
            }
            0x39 => self.interpolate()?,
            0x3A | 0x3B => self.keep_apart(code)?,
            0x3C => {
                let to = self.zone(0).now(self.memory.state.reference[0])?;
                self.each(|machine, point| {
                    let off = machine.measure(minus(machine.zone(1).now(point)?, to));
                    machine.shift(1, point, -off)
                })?;
            }
            0x3E | 0x3F => self.fix_at_distance(code)?,
            0x46 | 0x47 => {
                let point = self.index()?;
                let State { projection, dual, .. } = self.memory.state;
                let zone = self.zone(2);
                let (place, way) =
                    if code == 0x46 { (zone.now(point)?, projection) } else { (zone.before(point)?, dual) };
                self.push(along(place, way))?;
            }
            0x48 => {
                let (to, point) = (self.pop()?, self.index()?);
                let from = self.measure(self.zone(2).now(point)?);
                self.shift(2, point, to.wrapping_sub(from))?;
                if !self.memory.state.letter[2] {
                    let own = &mut self.memory.own;
                    own.before[point] = own.now[point];
                    own.units[point] = own.now[point];
                }
            }
            0x49 | 0x4A => {
                let (a, b) = (self.index()?, self.index()?);
                let length = if code == 0x49 {
                    self.measure(minus(self.zone(0).now(b)?, self.zone(1).now(a)?))
                } else {
                    // The other way round than for the points as they stand now.
                    self.length_before((1, b), (0, a))?
                };
                self.push(length)?;
            }
            0x5D | 0x71 | 0x72 => {
                let range = if code == 0x5D { 0 } else { i32::from(code - 0x70) };
                for _ in 0..self.index()? {
                    let (point, exception) = (self.index()?, self.pop()?);
                    if let Some(by) = self.exception(exception, range) {
                        self.shift(0, point, by)?;
                    }
                }
            }
            0x80 => self.each(|machine, point| {
                let Some(on) = machine.letter.on_curve.get_mut(point) else { return no_point() };
                *on = !*on;
                Ok(())
            })?,
            0x81 | 0x82 => {
                let (last, first) = (self.index()?, self.index()?);
                let Some(range) = self.letter.on_curve.get_mut(first..=last.max(first)) else {
                    return no_point().map(|()| true);
                };
                range.fill(code == 0x81);
            }
            0xC0..=0xDF => self.stroke(code)?,
            0xE0.. => self.stroke_from_list(code)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Does something with as many points of the stack as SLOOP has said, once if it has said nothing.
    fn each(&mut self, mut act: impl FnMut(&mut Self, usize) -> Result<()>) -> Result<()> {
        for _ in 0..self.memory.state.repeat {
            let point = self.index()?;
            act(self, point)?;
        }
        self.state().repeat = 1;
        Ok(())
    }

    fn measure(&self, step: Pair) -> i32 {
        along(step, self.memory.state.projection)
    }

    /// How far it was from one point to another before any instruction. Every point goes with its pointer to a zone.
    fn length_before(&self, to: (usize, usize), from: (usize, usize)) -> Result<i32> {
        let State { dual, letter, .. } = self.memory.state;
        let (a, b) = (self.zone(from.0), self.zone(to.0));
        if letter[from.0] && letter[to.0] {
            let (Some(&a_units), Some(&b_units)) = (a.units.get(from.1), b.units.get(to.1)) else { return no_point() };
            // In whole units of the font: only then it is brought to the size.
            let step = minus(b_units, a_units);
            return Ok(match b.stretch {
                [WHOLE, WHOLE] => along(step, dual).wrapping_mul(b.scale),
                [x, y] if x == y => ratio(along(step, dual).wrapping_mul(b.scale), x, WHOLE),
                stretch => along(stretched(step.map(|v| v.wrapping_mul(b.scale)), stretch), dual),
            });
        }
        Ok(along(minus(b.before(to.1)?, a.before(from.1)?), dual))
    }

    /// Whether points move in x and in y.
    fn moves_along(&self) -> [bool; 2] {
        self.memory.state.freedom.map(|v| v != 0)
    }

    /// The step along the freedom direction that leads this far along the projection.
    fn way(&self, length: i32) -> Pair {
        let State { freedom, cosine, .. } = self.memory.state;
        if cosine == UNIT {
            return freedom.map(|v| share(length, v));
        }
        let x = if freedom[0] == cosine {
            length
        } else {
            // The half is added before the sign is seen, and what is left over falls away.
            let size = i64::from(cosine).abs();
            let steps = (size / 2 + i64::from(length) * i64::from(freedom[0])) / size;
            clamp(if cosine < 0 { -steps } else { steps })
        };
        [x, ratio(length, freedom[1], cosine)]
    }

    fn shift(&mut self, pointer: usize, point: usize, length: i32) -> Result<()> {
        let (by, touch) = (self.way(length), self.moves_along());
        self.zone_mut(pointer).step(point, by, touch)
    }

    /// Puts one of the font's own points at a distance from a place in the direction of measuring, before and now.
    fn place_own(&mut self, point: usize, from: Pair, length: i32) -> Result<()> {
        let by = self.memory.state.projection.map(|v| ratio(length, v, UNIT));
        let place = [from[0].wrapping_add(by[0]), from[1].wrapping_add(by[1])];
        let own = &mut self.memory.own;
        if point >= own.now.len() {
            return no_point();
        }
        (own.units[point], own.before[point], own.now[point]) = (place, place, place);
        Ok(())
    }

    /// MDAP: the point stays where it is, or goes to the grid.
    fn fix(&mut self, code: u8) -> Result<()> {
        let point = self.index()?;
        let at = self.measure(self.zone(0).now(point)?);
        let to = if code == 0x2F { self.memory.state.rounding.of(at) } else { at };
        self.shift(0, point, to.wrapping_sub(at))?;
        self.state().reference[0] = point;
        self.state().reference[1] = point;
        Ok(())
    }

    /// MIAP: the point goes to a place from the list of distances.
    fn fix_at_distance(&mut self, code: u8) -> Result<()> {
        let (which, point) = (self.index()?, self.index()?);
        let mut to = *self.distance(which)?;
        if !self.memory.state.letter[0] {
            self.place_own(point, [0; 2], to)?;
        }
        let State { cut_in, rounding, .. } = self.memory.state;
        let at = self.measure(self.zone(0).now(point)?);
        if code == 0x3F {
            if to.wrapping_sub(at).wrapping_abs() > cut_in {
                to = at;
            }
            to = rounding.of(to);
        }
        self.shift(0, point, to.wrapping_sub(at))?;
        self.state().reference[0] = point;
        self.state().reference[1] = point;
        Ok(())
    }

    /// MDRP: the point keeps the distance that it had from the reference point.
    fn stroke(&mut self, code: u8) -> Result<()> {
        let point = self.index()?;
        let State { reference, single, single_cut_in, rounding, .. } = self.memory.state;
        let mut length = self.length_before((1, point), (0, reference[0]))?;
        if length.wrapping_abs().wrapping_sub(single).wrapping_abs() < single_cut_in {
            length = if length < 0 { -single } else { single };
        }
        let rounded = if code & 0x04 != 0 { rounding.of(length) } else { length };
        self.end_of_stroke(code, point, length, rounded)
    }

    /// MIRP: the same with a distance from the list.
    fn stroke_from_list(&mut self, code: u8) -> Result<()> {
        let (which, point) = (self.pop()?, self.index()?);
        // -1 stands for no distance.
        let mut listed = match usize::try_from(which) {
            Ok(which) => *self.distance(which)?,
            Err(_) => 0,
        };
        let State { reference, letter, single, single_cut_in, cut_in, flip, rounding, dual, .. } = self.memory.state;
        if listed.wrapping_abs().wrapping_sub(single).wrapping_abs() < single_cut_in {
            listed = if listed < 0 { -single } else { single };
        }
        if !letter[1] {
            let from = self.zone(0).before(reference[0])?;
            self.place_own(point, from, listed)?;
        }
        let from = self.zone(0).before(reference[0])?;
        let length = along(minus(self.zone(1).before(point)?, from), dual);
        if flip && (length < 0) != (listed < 0) {
            listed = listed.wrapping_neg();
        }
        let rounded = if code & 0x04 != 0 {
            let off = listed.wrapping_sub(length).wrapping_abs() > cut_in;
            rounding.of(if off { length } else { listed })
        } else {
            listed
        };
        self.end_of_stroke(code, point, length, rounded)
    }

    /// Moves the point of MDRP and MIRP and makes it a reference point.
    fn end_of_stroke(&mut self, code: u8, point: usize, before: i32, mut length: i32) -> Result<()> {
        let State { reference, least, .. } = self.memory.state;
        if code & 0x08 != 0 {
            length = if before >= 0 { length.max(least) } else { length.min(least.wrapping_neg()) };
        }
        let now = self.measure(minus(self.zone(1).now(point)?, self.zone(0).now(reference[0])?));
        self.shift(1, point, length.wrapping_sub(now))?;
        let state = self.state();
        state.reference[1] = reference[0];
        state.reference[2] = point;
        if code & 0x10 != 0 {
            state.reference[0] = point;
        }
        Ok(())
    }

    /// MSIRP: a point goes to a distance from the reference point that stands on the stack.
    fn keep_apart(&mut self, code: u8) -> Result<()> {
        let (length, point) = (self.pop()?, self.index()?);
        let State { reference, letter, .. } = self.memory.state;
        if !letter[1] {
            let from = self.zone(0).before(reference[0])?;
            self.place_own(point, from, length)?;
        }
        let now = self.measure(minus(self.zone(1).now(point)?, self.zone(0).now(reference[0])?));
        self.shift(1, point, length.wrapping_sub(now))?;
        let state = self.state();
        state.reference[1] = reference[0];
        state.reference[2] = point;
        if code == 0x3B {
            state.reference[0] = point;
        }
        Ok(())
    }

    /// SHP, SHC and SHZ: points, a contour or all of them move as a reference point has moved.
    fn follow(&mut self, code: u8) -> Result<()> {
        let State { reference, letter, .. } = self.memory.state;
        let what = if code >= 0x34 { Some(self.pop()?) } else { None };
        let (pointer, leader) = if code & 1 == 1 { (0, reference[1]) } else { (1, reference[2]) };
        let zone = self.zone(pointer);
        let length = self.measure(minus(zone.now(leader)?, zone.before(leader)?));
        let by = self.memory.state.freedom.map(|v| ratio(length, v, self.memory.state.cosine));
        let touch = self.moves_along();
        let Some(what) = what else {
            return self.each(|machine, point| machine.zone_mut(2).step(point, by, touch));
        };
        self.spend_points()?;
        // For SHZ the number names the points, but those of pointer 2 move in every program that the format comes from.
        let zone = self.zone(2);
        let count = zone.ends.last().map_or(zone.now.len(), |last| last + 1);
        let (range, touch) = match (code, usize::try_from(what)) {
            (0x36.., _) => (0..count, [false; 2]),
            (_, Ok(0)) if zone.ends.is_empty() => (0..count, touch),
            (_, Ok(contour)) if contour < zone.ends.len() => {
                (if contour == 0 { 0 } else { zone.ends[contour - 1] + 1 }..zone.ends[contour] + 1, touch)
            }
            _ => return damaged("asks for a contour that is not there"),
        };
        for point in range {
            if point != leader || letter[pointer] != letter[2] {
                self.zone_mut(2).step(point, by, touch)?;
            }
        }
        Ok(())
    }

    /// IP: points keep their places between two reference points.
    fn interpolate(&mut self) -> Result<()> {
        let State { reference: [_, first, second], letter, projection, dual, .. } = self.memory.state;
        // Each step in units as far as all points belong to the letter and it has its own size.
        let in_units = letter == [true; 3] && self.letter.stretch == [WHOLE; 2];
        let step = |machine: &Self, pointer: usize, point: usize| -> Result<Pair> {
            if in_units {
                let units = &machine.letter.units;
                let (Some(&a), Some(&b)) = (units.get(first), units.get(point)) else { return no_point() };
                return Ok(minus(b, a));
            }
            Ok(minus(machine.zone(pointer).before(point)?, machine.zone(0).before(first)?))
        };
        let from = self.zone(0).now(first)?;
        // The whole counts in the direction of the letter before, and a part of it in the direction of now.
        let whole = along(step(self, 1, second)?, dual);
        let whole_now = self.measure(minus(self.zone(1).now(second)?, from));
        self.each(|machine, point| {
            let part = along(step(machine, 2, point)?, projection);
            let now = machine.measure(minus(machine.zone(2).now(point)?, from));
            // When both reference points were at one place, the bare number counts, even in units.
            let to = if whole == 0 { part } else { ratio(part, whole_now, whole) };
            machine.shift(2, point, to.wrapping_sub(now))
        })
    }

    /// IUP: in every contour the points that nobody has moved follow those before and after them that were moved.
    fn interpolate_untouched(&mut self, axis: usize) {
        let zone = &mut self.letter;
        let mut first = 0;
        for end in zone.ends.clone() {
            let points: Vec<usize> = (first..=end).collect();
            first = end + 1;
            let moved: Vec<usize> = (0..points.len()).filter(|&i| zone.touched[points[i]][axis]).collect();
            if let [only] = moved[..] {
                // They go with it from where they are now, not from where they were.
                let by = zone.now[points[only]][axis].wrapping_sub(zone.before[points[only]][axis]);
                for &point in points.iter().filter(|&&point| point != points[only]) {
                    zone.now[point][axis] = zone.now[point][axis].wrapping_add(by);
                }
                continue;
            }
            for (k, &i) in moved.iter().enumerate() {
                let next = moved[(k + 1) % moved.len()];
                let steps = (next + points.len() - i - 1) % points.len();
                let between = (1..=steps).map(|step| points[(i + step) % points.len()]);
                let between: Vec<usize> = between.collect();
                follow_neighbours(zone, axis, points[i], points[next], &between);
            }
        }
    }

    /// ISECT: the point goes to where two lines cross.
    fn crossing(&mut self) -> Result<()> {
        let mut ends = [[0; 2]; 4];
        for (i, end) in ends.iter_mut().enumerate() {
            let point = self.index()?;
            // The line on top belongs to pointer 0, the one below it to pointer 1.
            *end = self.zone(i / 2).now(point)?;
        }
        let point = self.index()?;
        let [b_end, b, a_end, a] = ends;
        let ([ax, ay], [bx, by], [sx, sy]) = (minus(a_end, a), minus(b_end, b), minus(b, a));
        let parallel = i64::from(ax) * i64::from(by) == i64::from(ay) * i64::from(bx);
        // How far along the first line the second one crosses it: `part` of `whole`, both measured across the second line.
        let (part, whole) = if bx.wrapping_abs() > by.wrapping_abs() {
            (sy.wrapping_sub(ratio(sx, by, bx)), ay.wrapping_sub(ratio(ax, by, bx)))
        } else {
            (sx.wrapping_sub(ratio(sy, bx, by)), ax.wrapping_sub(ratio(ay, bx, by)))
        };
        let place = if parallel || whole == 0 {
            let half = |p: Pair, q: Pair, axis: usize| p[axis].wrapping_add(q[axis]) >> 1;
            [0, 1].map(|axis| half(b_end, b, axis).wrapping_add(half(a_end, a, axis)) >> 1)
        } else {
            [a[0].wrapping_add(ratio(ax, part, whole)), a[1].wrapping_add(ratio(ay, part, whole))]
        };
        let zone = self.zone_mut(2);
        let from = zone.now(point)?;
        zone.step(point, minus(place, from), [true; 2])
    }
}

/// Moves the points between two that were moved, in one direction.
fn follow_neighbours(zone: &mut Zone, axis: usize, a: usize, b: usize, between: &[usize]) {
    // A stretched letter is compared as it stands, any other one in whole units.
    let at = |zone: &Zone, point: usize| {
        if zone.stretch == [WHOLE; 2] { zone.units[point][axis] } else { zone.before[point][axis] }
    };
    let (low, high) = if at(zone, a) >= at(zone, b) { (b, a) } else { (a, b) };
    let by = |zone: &Zone, point: usize| zone.now[point][axis].wrapping_sub(zone.before[point][axis]);
    let (low_by, high_by) = (by(zone, low), by(zone, high));
    let (low_at, high_at) = (at(zone, low), at(zone, high));
    let whole = i64::from(high_at) - i64::from(low_at);
    let whole_now = zone.now[high][axis].wrapping_sub(zone.now[low][axis]);
    for &point in between {
        let here = at(zone, point);
        zone.now[point][axis] = if whole == 0 {
            zone.now[point][axis].wrapping_add(low_by)
        } else if here <= low_at {
            zone.before[point][axis].wrapping_add(low_by)
        } else if here >= high_at {
            zone.before[point][axis].wrapping_add(high_by)
        } else {
            let part = i64::from(here) - i64::from(low_at);
            let step = if whole_now < LONG {
                (part * i64::from(whole_now) + whole / 2) / whole
            } else {
                let one = i64::from(WHOLE);
                (part * i64::from(ratio(whole_now, WHOLE, clamp(whole))) + one / 2) / one
            };
            zone.now[low][axis].wrapping_add(clamp(step))
        };
    }
}
