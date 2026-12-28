// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Dimensions with names and formulas: `width = 2 * height + 5 mm`.

use num::{Error, Result};

use super::formula::{Formulas, Quantity, Unit};
use super::sketch::{Constraint, Size, Sketch};
use super::{HOLDS, State};

/// So often a sketch is solved at most until the formulas and what they read in it agree.
const ROUNDS: usize = 40;

/// Names for dimensions, each with the place of its dimension in `Sketch::dimensions`.
pub type Names = Vec<(String, usize)>;

/// The value of each named formula and each named dimension.
pub type Values = Vec<(String, Quantity)>;

impl Size {
    /// Whether it is an angle, in radians, and not a length. `sketch` is the one that it belongs to.
    pub fn is_angle(&self, sketch: &Sketch) -> bool {
        match *self {
            Size::Angle { .. } | Size::Slope(_) | Size::AngleAt { .. } | Size::Sweep(_) => true,
            Size::StepOf(id) | Size::SpanOf(id) => matches!(sketch.constraints.get(id), Some(Constraint::Ring { .. })),
            _ => false,
        }
    }
}

/// The sketch solved with some values, and what the formulas make of it.
struct Solved {
    sketch: Sketch,
    state: State,
    values: Values,
    /// What the driven dimensions read that formulas ask for.
    read: Vec<f64>,
}

impl Sketch {
    /// Solves a sketch whose dimensions have names. A driving dimension with a formula of its name gets the value of
    /// this formula; bare numbers are millimetres, or degrees for an angle. Formulas may use the names of all other
    /// dimensions: a driving one gives its value, a driven one what it reads in the solved sketch, even when that
    /// depends on the formula again. Gives the values of all formulas and named dimensions.
    ///
    /// Refused: a formula for a driven dimension, a negative value, a length where an angle is needed, a dimension with
    /// two names, formulas that find no rest because what they read changes with them, and what `Formulas::values` and
    /// `solve` refuse. After an error the sketch is unchanged.
    pub fn solve_by(&mut self, names: &[(String, usize)], formulas: &Formulas) -> Result<(State, Values)> {
        self.check(names, formulas)?;
        // Driven dimensions that a formula asks for: their values are looked for.
        let needed = formulas.needed()?;
        let asked: Vec<usize> = names
            .iter()
            .filter(|(name, id)| !self.dimensions[*id].driving && needed.contains(name))
            .map(|&(_, id)| id)
            .collect();
        let mut at = asked.iter().map(|&id| self.reading(id)).collect::<Result<Vec<f64>>>()?;
        let mut solved = self.solve_reading(names, formulas, &asked, &at)?;
        // The rule of Broyden, A class of methods for solving nonlinear simultaneous equations, 1965: `turn` maps what
        // is missed to a step, and learns from each step. It begins as the plain rule to read, compute and read again.
        let mut turn: Vec<Vec<f64>> =
            (0..at.len()).map(|i| (0..at.len()).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
        let missed =
            |solved: &Solved, at: &[f64]| -> Vec<f64> { solved.read.iter().zip(at).map(|(a, b)| a - b).collect() };
        let mut miss = missed(&solved, &at);
        let mut rounds = ROUNDS;
        while miss.iter().any(|miss| !(miss.abs() <= HOLDS)) {
            let mut step: Vec<f64> = turn.iter().map(|row| row.iter().zip(&miss).map(|(a, b)| a * b).sum()).collect();
            let (next, next_solved) = loop {
                if rounds == 0 {
                    return Err(Error::refused("the formulas read dimensions that change with them, and find no rest"));
                }
                rounds -= 1;
                let next: Vec<f64> = at.iter().zip(&step).map(|(a, b)| a + b).collect();
                // On the way a value may be one that the sketch cannot have. Half of the step may do.
                match self.solve_reading(names, formulas, &asked, &next) {
                    Ok(solved) => break (next, solved),
                    Err(error) if rounds == 0 => return Err(error),
                    Err(_) => step.iter_mut().for_each(|step| *step /= 2.0),
                }
            };
            let next_miss = missed(&next_solved, &next);
            let change: Vec<f64> = miss.iter().zip(&next_miss).map(|(a, b)| a - b).collect();
            let turned: Vec<f64> = turn.iter().map(|row| row.iter().zip(&change).map(|(a, b)| a * b).sum()).collect();
            let along: f64 = step.iter().zip(&turned).map(|(a, b)| a * b).sum();
            if along != 0.0 {
                let across: Vec<f64> =
                    (0..step.len()).map(|j| step.iter().zip(&turn).map(|(a, row)| a * row[j]).sum()).collect();
                for ((row, step), turned) in turn.iter_mut().zip(&step).zip(&turned) {
                    for (value, across) in row.iter_mut().zip(&across) {
                        *value += (step - turned) * across / along;
                    }
                }
            }
            (at, solved, miss) = (next, next_solved, next_miss);
        }
        let Solved { sketch, state, mut values, .. } = solved;
        for (name, id) in names {
            if values.iter().all(|(known, _)| known != name) {
                values.push((name.clone(), sketch.quantity(*id, sketch.reading(*id)?)));
            }
        }
        *self = sketch;
        Ok((state, values))
    }

    fn check(&self, names: &[(String, usize)], formulas: &Formulas) -> Result<()> {
        for (i, (name, id)) in names.iter().enumerate() {
            let Some(dimension) = self.dimensions.get(*id) else {
                return Err(Error::broken(format!("{name} names dimension {id}, which does not exist")));
            };
            if names[..i].iter().any(|(other, same)| other == name || same == id) {
                return Err(Error::refused(format!("{name} or its dimension {id} is named twice")));
            }
            if !dimension.driving && formulas.names().contains(&name.as_str()) {
                return Err(Error::refused(format!("{name} only measures, so it cannot have a formula")));
            }
        }
        Ok(())
    }

    /// What a dimension reads now. A driving one that holds reads its value to the last bit.
    fn reading(&self, id: usize) -> Result<f64> {
        let dimension = &self.dimensions[id];
        if dimension.driving {
            return Ok(dimension.value);
        }
        self.measure(&dimension.size).map_err(|why| Error::refused(format!("dimension {id} cannot be read: {why}")))
    }

    fn quantity(&self, id: usize, value: f64) -> Quantity {
        let is_angle = self.dimensions[id].size.is_angle(self);
        Quantity { value, unit: if is_angle { Unit::ANGLE } else { Unit::LENGTH } }
    }

    /// Solves a copy of the sketch as if the driven dimensions `asked` read these values.
    fn solve_reading(
        &self,
        names: &[(String, usize)],
        formulas: &Formulas,
        asked: &[usize],
        at: &[f64],
    ) -> Result<Solved> {
        let mut known = Vec::new();
        let ruled = formulas.names();
        for (name, id) in names {
            if let Some(place) = asked.iter().position(|one| one == id) {
                known.push((name.clone(), self.quantity(*id, at[place])));
            } else if self.dimensions[*id].driving && !ruled.contains(&name.as_str()) {
                known.push((name.clone(), self.quantity(*id, self.dimensions[*id].value)));
            }
        }
        let values = formulas.values(&known)?;
        let mut sketch = self.clone();
        for (name, id) in names {
            let Some((_, value)) = values.iter().find(|(known, _)| known == name) else { continue };
            let is_angle = self.dimensions[*id].size.is_angle(self);
            let value = if is_angle { value.angle() } else { value.length() };
            let value = value.map_err(|error| Error { text: format!("{name}: {}", error.text), ..error })?;
            if value < 0.0 {
                return Err(Error::refused(format!("{name} would be {value}, and a dimension is never negative")));
            }
            sketch.dimensions[*id].value = value;
        }
        let state = sketch.solve().map_err(|trouble| {
            let text = sketch.explain(&trouble);
            Error { text, ..Error::from(trouble) }
        })?;
        let read = asked.iter().map(|&id| sketch.reading(id)).collect::<Result<Vec<f64>>>()?;
        Ok(Solved { sketch, state, values, read })
    }
}
