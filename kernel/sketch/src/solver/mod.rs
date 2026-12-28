// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moves the points of a sketch, as little as possible, until its constraints and dimensions hold, and tells what is
//! still free, said twice or contradictory. README.md beside this file lists the kinds.
//!
//! The same sketch always gives the same result, to the last bit.

mod contact;
mod curves;
mod drawing;
mod entities;
mod equations;
pub mod formula;
mod freedom;
mod names;
mod number;
mod parameters;
mod part;
mod patterns;
mod relations;
mod rows;
mod sizes;
mod sketch;
mod system;
mod track;

use std::fmt;

pub use drawing::{Links, solve, solve_by};
pub use sketch::{Along, Constraint, Curve, CurveId, Dimension, Entity, Point, PointId, Shape, Size, Sketch};

pub use freedom::Movement;
pub use parameters::{Names, Values};

use freedom::state;
use names::missing;
use num::{Fault, Vec2};
use part::{Conflict, HOLDS, worst};
use system::System;
use track::View;

/// A constraint or a dimension by its place in the lists of the sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Link {
    /// Its place in `Sketch::constraints`.
    Constraint(usize),
    /// Its place in `Sketch::dimensions`.
    Dimension(usize),
}

/// How well a sketch is defined.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// In how many independent directions it can still move; 0 when it is fully defined.
    pub free: usize,
    /// The points and curves that can still move.
    pub loose: Vec<Entity>,
    /// What only repeats other constraints and dimensions. A sketch without any is not over-constrained.
    pub repeated: Vec<Link>,
    /// Everything that takes part in such a repetition.
    pub involved: Vec<Link>,
    /// What vanished when the sketch was solved, though its rules hold: circles, arcs and ellipses whose radius, and lines
    /// whose length, had a size before and is now less than `area2d::OPEN`, 0.00005 mm. They no longer border an area. The
    /// solver leaves it to its caller whether that is a fault. Empty from `Sketch::state`, which solves nothing.
    pub vanished: Vec<CurveId>,
}

/// Why a sketch cannot be solved. It stays as it was.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// These cannot all hold: near the sketch as it is there is no position for that.
    Contradiction {
        /// Those that the conflict is about, in order.
        links: Vec<Link>,
        /// What is missing at the best compromise, in millimetres. Infinite where a rule has no meaning there, such as the
        /// direction of a line without a length.
        gap: f64,
    },
    /// This constraint or dimension cannot be used.
    Unsuitable {
        /// Which one.
        link: Link,
        /// `Refused`: it does not go with what it refers to. `Missing`: this solver does not know the combination, though
        /// it makes sense. `Broken`: it refers to nothing.
        fault: Fault,
        /// The reason, as the end of a sentence.
        why: &'static str,
    },
    /// Its position is not a number.
    BadPoint(PointId),
    /// It refers to points that do not exist, or it has no proper size.
    BadCurve(CurveId),
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Link::Constraint(i) => write!(f, "constraint {i}"),
            Link::Dimension(i) => write!(f, "dimension {i}"),
        }
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Contradiction { links, gap } => {
                write!(f, "these contradict each other, {}:", missing(*gap))?;
                for (i, link) in links.iter().enumerate() {
                    write!(f, "{} {link}", if i == 0 { "" } else { "," })?;
                }
                Ok(())
            }
            Trouble::Unsuitable { link, why, .. } => write!(f, "{link} cannot be used: {why}"),
            Trouble::BadPoint(id) => write!(f, "the position of point {id} is not a number"),
            Trouble::BadCurve(id) => write!(f, "curve {id} has no proper size, or a point of it does not exist"),
        }
    }
}

impl std::error::Error for Trouble {}

impl From<Trouble> for num::Error {
    fn from(trouble: Trouble) -> num::Error {
        let fault = match trouble {
            Trouble::Unsuitable { fault, .. } => fault,
            _ => Fault::Refused,
        };
        num::Error { fault, text: trouble.to_string(), case: None }
    }
}

impl State {
    /// Nothing can move any more.
    pub fn is_fully_defined(&self) -> bool {
        self.free == 0
    }

    /// Something is said more often than needed. It does not contradict itself.
    pub fn is_over_constrained(&self) -> bool {
        !self.repeated.is_empty()
    }
}

impl Sketch {
    /// Moves the points and sizes to the nearest place where all constraints and driving dimensions hold. What is fixed
    /// or holds already stays where it is, to the last bit. After an error the sketch is unchanged.
    ///
    /// A circle may shrink and a line may shorten until nothing is left of them: `State::vanished` names them. A solution
    /// that is a million times farther away than the sketch is large counts as none.
    pub fn solve(&mut self) -> Result<State, Trouble> {
        let mut system = System::new(self)?;
        system.write()?;
        let numbers = solve_all(&mut system)?;
        system.let_go();
        let mut state = state(&system, &numbers);
        let (sizes, free) = (std::mem::take(&mut system.sizes), std::mem::take(&mut system.free));
        let had_size: Vec<bool> = (0..self.curves.len()).map(|curve| self.has_size(curve)).collect();
        self.take(&numbers, &sizes, &free);
        state.vanished = (0..self.curves.len()).filter(|&curve| had_size[curve] && !self.has_size(curve)).collect();
        Ok(state)
    }

    /// Whether a line has a length, and a circle, an arc or an ellipse its radii. Other curves always count as if.
    fn has_size(&self, curve: CurveId) -> bool {
        let between = |a: PointId, b: PointId| (self.points[a].at - self.points[b].at).length();
        let size = match &self.curves[curve].shape {
            Shape::Line { start, end } => between(*start, *end),
            Shape::Circle { radius, .. } => *radius,
            Shape::Arc { centre, start, .. } => between(*centre, *start),
            Shape::Ellipse { first, second, .. } => first.min(*second),
            _ => return true,
        };
        size >= area2d::OPEN
    }

    /// The state of the sketch as it is; constraints that do not hold yet count as if they did.
    pub fn state(&self) -> Result<State, Trouble> {
        let mut system = System::new(self)?;
        system.write()?;
        let numbers = system.start.clone();
        Ok(state(&system, &numbers))
    }

    /// What a dimension of this kind reads now, in millimetres or radians, never negative.
    pub fn measure(&self, size: &Size) -> Result<f64, &'static str> {
        let mut system = System::new(self).map_err(|_| "the sketch has a point or a curve without proper numbers")?;
        let rows = system.size(size).map_err(|reason| reason.text)?;
        let value = system.sum(&rows[0].terms).abs();
        if value.is_finite() { Ok(value) } else { Err("a line without length has no direction") }
    }

    /// The angle that a dimension shows whose text stands at `text`: the lines divide the plane into four sectors, and
    /// the text stands in one of them. `None` for parallel lines and for anything but lines.
    pub fn angle_at(&self, one: CurveId, two: CurveId, text: Vec2) -> Option<Size> {
        let line = |curve: CurveId| match self.curves.get(curve)?.shape {
            Shape::Line { start, end } => {
                let (start, end) = (self.points.get(start)?.at, self.points.get(end)?.at);
                Some((start, end - start))
            }
            _ => None,
        };
        let ((a, u), (b, v)) = (line(one)?, line(two)?);
        let turn = u.cross(v);
        if turn == 0.0 {
            return None;
        }
        let corner = a + u * ((b - a).cross(v) / turn);
        let out = text - corner;
        Some(Size::Angle { one, two, turned: (out.cross(v) / turn) * (u.cross(out) / turn) < 0.0 })
    }

    fn take(&mut self, numbers: &[f64], sizes: &[usize], free: &[bool]) {
        for (i, point) in self.points.iter_mut().enumerate() {
            point.at = Vec2::new(numbers[2 * i], numbers[2 * i + 1]);
        }
        for (curve, &size) in self.curves.iter_mut().zip(sizes) {
            match &mut curve.shape {
                Shape::Circle { radius, .. } => *radius = numbers[size],
                Shape::Ellipse { direction, first, second, .. } => {
                    (*direction, *first, *second) = (numbers[size], numbers[size + 1], numbers[size + 2]);
                }
                Shape::Fitted { points, closed: false, start, end } if points.len() > 1 => {
                    for (handle, slot) in [(start, size), (end, size + 1)] {
                        if free[slot] {
                            *handle = Some(numbers[slot]);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// The numbers at which all equations hold, nearest to where they are now.
fn solve_all(system: &mut System) -> Result<Vec<f64>, Trouble> {
    let mut numbers = system.start.clone();
    let mut links = Vec::new();
    let mut gap = None;
    // A place that an end of its curve holds may leave it on the way, so its numbers belong to its part all the same.
    let free = system.free.clone();
    for contact in &system.contacts {
        for slot in contact.slots() {
            system.free[slot] = true;
        }
    }
    let parts = parts(system, &system.start);
    system.free = free;
    for (equations, slots) in parts {
        let space = system.space();
        let holds = {
            let view = View::new(&system.known, &space, &system.start);
            equations.iter().all(|&i| !system.counts(i) || system.equations[i].off(&view).abs() <= HOLDS)
        };
        if holds {
            continue;
        }
        match solve_part(system, &equations, &slots) {
            Ok(values) => {
                for (&slot, value) in slots.iter().zip(values) {
                    numbers[slot] = value;
                }
            }
            Err(conflict) => {
                links.extend(conflict.links);
                gap = Some(conflict.gap.max(gap.unwrap_or(0.0)));
            }
        }
    }
    let Some(gap) = gap else { return Ok(numbers) };
    links.sort_unstable();
    links.dedup();
    Err(Trouble::Contradiction { links, gap })
}

/// Solves one part. Where two curves can touch in several places, each is tried, and the shortest way counts.
fn solve_part(system: &mut System, equations: &[usize], slots: &[usize]) -> Result<Vec<f64>, Conflict> {
    let contacts = system.contacts_of(slots);
    if contacts.is_empty() {
        return part::solve(system, equations, slots, &contacts);
    }
    let start = system.start.clone();
    let way = |system: &System, values: &[f64]| -> f64 {
        let of = |(&slot, value): (&usize, &f64)| ((value - start[slot]) / system.weights[slot]).powi(2);
        slots.iter().zip(values).filter(|(slot, _)| !system.follower[**slot]).map(of).sum()
    };
    let ranks = contacts.iter().map(|&i| system.contacts[i].starts.len()).max().unwrap_or(1);
    let mut best: Option<(f64, Vec<f64>, Vec<bool>)> = None;
    let mut trouble = None;
    for rank in 0..ranks {
        for &contact in &contacts {
            system.begin(contact, rank);
        }
        match solve_with_feet(system, equations, slots, &contacts) {
            Ok(values) => {
                let own = way(system, &values);
                if best.as_ref().is_none_or(|(known, ..)| own < *known) {
                    best = Some((own, values, system.free.clone()));
                }
            }
            Err(conflict) => trouble = trouble.or(Some(conflict)),
        }
        system.start.clone_from(&start);
    }
    let Some((_, values, free)) = best else {
        return Err(trouble.unwrap_or(Conflict { links: Vec::new(), gap: 0.0 }));
    };
    system.free = free;
    for (&slot, &value) in slots.iter().zip(&values) {
        if contacts.iter().any(|&i| system.contacts[i].slots().any(|own| own == slot)) {
            system.start[slot] = value;
        }
    }
    Ok(values)
}

/// How often a shortest way may turn out to be shorter elsewhere: before the search goes on from where it is, and before
/// it ends.
const FEET: [usize; 2] = [3, 60];

/// Solves one part from the places where its contacts begin, until every shortest way in it is the shortest of all.
fn solve_with_feet(
    system: &mut System,
    equations: &[usize],
    slots: &[usize],
    contacts: &[usize],
) -> Result<Vec<f64>, Conflict> {
    for round in 0..FEET[1] {
        let values = solve_between_ends(system, equations, slots, contacts)?;
        let mut numbers = system.start.clone();
        for (&slot, &value) in slots.iter().zip(&values) {
            numbers[slot] = value;
        }
        if !system.better_feet(contacts, &numbers) {
            return Ok(values);
        }
        // Two ways of nearly the same length take turns: from the last place on they settle where both hold.
        if round >= FEET[0] {
            for (&slot, &value) in slots.iter().zip(&values).filter(|(slot, _)| !system.follower[**slot]) {
                system.start[slot] = value;
            }
        }
    }
    Err(missed(system, equations))
}

/// All that these equations say, as a conflict.
fn missed(system: &System, equations: &[usize]) -> Conflict {
    let view = View::of(&system.known, &system.start);
    let counted = || equations.iter().copied().filter(|&i| system.counts(i)).map(|i| &system.equations[i]);
    let mut links: Vec<Link> = counted().filter_map(|equation| equation.link).collect();
    links.dedup();
    let misses: Vec<f64> = counted().map(|equation| equation.off(&view)).collect();
    Conflict { links, gap: worst(&misses) }
}

/// Solves one part from the places where its contacts begin. Where a place on an open curve runs off its end it stops
/// there, and the others go on.
fn solve_between_ends(
    system: &mut System,
    equations: &[usize],
    slots: &[usize],
    contacts: &[usize],
) -> Result<Vec<f64>, Conflict> {
    let mut rounds = 2 * contacts.len() + 2;
    loop {
        let counted: Vec<usize> = equations.iter().copied().filter(|&i| system.counts(i)).collect();
        let open: Vec<usize> = slots.iter().copied().filter(|&slot| system.free[slot]).collect();
        let values = part::solve(system, &counted, &open, contacts)?;
        let mut numbers = system.start.clone();
        for (&slot, value) in open.iter().zip(values) {
            numbers[slot] = value;
        }
        if rounds == 0 || !system.stop_at_ends(contacts, &numbers) {
            let values: Vec<f64> = slots.iter().map(|&slot| numbers[slot]).collect();
            if slots.iter().zip(&values).any(|(&slot, &t)| system.is_outside(slot, t)) {
                // It never came to rest at the ends.
                system.stop_at_ends(contacts, &numbers);
                return Err(missed(system, equations));
            }
            return Ok(values);
        }
        rounds -= 1;
    }
}

/// The equations that depend on each other, with the unknowns in them.
fn parts(system: &System, numbers: &[f64]) -> Vec<(Vec<usize>, Vec<usize>)> {
    let space = system.space();
    let mut leader: Vec<usize> = (0..system.start.len()).collect();
    let find = |leader: &mut Vec<usize>, mut slot: usize| {
        while leader[slot] != slot {
            leader[slot] = leader[leader[slot]];
            slot = leader[slot];
        }
        slot
    };
    let mut used = vec![false; system.start.len()];
    let mut firsts = Vec::new();
    let view = View::new(&system.known, &space, numbers);
    for (i, equation) in system.equations.iter().enumerate() {
        if !system.counts(i) {
            firsts.push(None);
            continue;
        }
        let slots = equation.unknowns(&view);
        for &slot in &slots {
            used[slot] = true;
            let (a, b) = (find(&mut leader, slots[0]), find(&mut leader, slot));
            leader[a.max(b)] = a.min(b);
        }
        firsts.push(slots.first().copied());
    }
    let mut place = vec![usize::MAX; system.start.len()];
    let mut parts: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    for (i, first) in firsts.iter().enumerate() {
        let Some(first) = *first else {
            if !system.counts(i) {
                continue;
            }
            parts.push((vec![i], Vec::new()));
            continue;
        };
        let leader = find(&mut leader, first);
        if place[leader] == usize::MAX {
            place[leader] = parts.len();
            parts.push((Vec::new(), Vec::new()));
        }
        parts[place[leader]].0.push(i);
    }
    for slot in 0..used.len() {
        if used[slot] {
            let leader = find(&mut leader, slot);
            parts[place[leader]].1.push(slot);
        }
    }
    parts
}
