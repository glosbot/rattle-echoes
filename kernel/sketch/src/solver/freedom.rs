// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What can still move in a sketch, and what is said more than once.

use std::f64::consts::PI;

use super::rows::Basis;
use super::sketch::{CurveId, Entity, PointId, Sketch};
use super::system::System;
use super::track::View;
use super::{State, Trouble, parts};

/// A direction counts as free when more than this of it is left, from 0 to 1.
const FREE: f64 = 1e-9;
/// An equation follows from the others when less than this part of it says something new.
const FOLLOWS: f64 = 1e-7;
/// An equation of which less than this part says something new holds a sketch only loosely: where it holds, it may well
/// follow from the others, and a slight error in it moves the sketch far.
const LOOSELY: f64 = 1e-3;

/// One thing that can still move in a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Movement {
    /// This point can go in every direction.
    Anywhere(PointId),
    /// This point can only go to and fro in one direction, given by its angle from the x axis, from 0 to less than pi.
    /// It is the direction in which it begins: on a circle it turns on the way.
    Along(PointId, f64),
    /// A radius, the direction of an ellipse or the direction of an end of a spline can change in this curve.
    Size(CurveId),
}

/// The equations that depend on each other, with the numbers in them and what they leave free.
struct Part {
    equations: Vec<usize>,
    slots: Vec<usize>,
    basis: Basis,
}

fn examined(system: &System, numbers: &[f64], tolerance: f64) -> Vec<Part> {
    let space = system.space();
    let view = View::new(&system.known, &space, numbers);
    let mut column = vec![usize::MAX; numbers.len()];
    let part = |(equations, slots): (Vec<usize>, Vec<usize>)| {
        for (i, &slot) in slots.iter().enumerate() {
            column[slot] = i;
        }
        let rows: Vec<Vec<(usize, f64)>> = equations
            .iter()
            .map(|&i| {
                let slopes = system.equations[i].miss(&view).1;
                slopes.iter().map(|&(slot, slope)| (column[slot], slope)).collect()
            })
            .collect();
        let basis = Basis::new(&rows, slots.len(), tolerance);
        Part { equations, slots, basis }
    };
    parts(system, numbers).into_iter().map(part).collect()
}

pub fn state(system: &System, numbers: &[f64]) -> State {
    let mut loose = system.free.clone();
    let mut state = State { free: loose.iter().filter(|&&free| free).count(), ..State::default() };
    for Part { equations, slots, basis } in examined(system, numbers, FOLLOWS) {
        for (&slot, free) in slots.iter().zip(basis.freedom()) {
            loose[slot] = free > FREE;
        }
        state.free -= basis.kept.len();
        let mut kept = vec![false; equations.len()];
        for &row in &basis.kept {
            kept[row] = true;
        }
        for (row, &equation) in equations.iter().enumerate() {
            if !kept[row] {
                state.repeated.extend(system.equations[equation].link);
                state.involved.extend(system.equations[equation].link);
                for maker in basis.makers(row) {
                    state.involved.extend(system.equations[equations[maker]].link);
                }
            }
        }
    }
    for list in [&mut state.repeated, &mut state.involved] {
        list.sort_unstable();
        list.dedup();
    }
    let is_loose = |point: PointId| loose[2 * point] || loose[2 * point + 1];
    let points = (0..system.sketch.points.len()).filter(|&point| is_loose(point));
    state.loose.extend(points.map(Entity::Point));
    for (id, curve) in system.sketch.curves.iter().enumerate() {
        let sizes = &loose[system.sizes[id]..system.sizes[id + 1]];
        if sizes.contains(&true) || curve.shape.points().into_iter().any(is_loose) {
            state.loose.push(Entity::Curve(id));
        }
    }
    state
}

impl Sketch {
    /// How many directions the equations hold firmly in the sketch as it is.
    pub(crate) fn firmly_held(&self) -> Result<usize, Trouble> {
        let mut system = System::new(self)?;
        system.write()?;
        Ok(examined(&system, &system.start, LOOSELY).iter().map(|part| part.basis.kept.len()).sum())
    }

    /// What can still move in the sketch as it is, first the points and then the sizes of the curves; nothing when it is
    /// fully defined. Constraints that do not hold yet count as if they did.
    pub fn movements(&self) -> Result<Vec<Movement>, Trouble> {
        let mut system = System::new(self)?;
        system.write()?;
        let numbers = system.start.clone();
        // How freely the x, the y and both together move: the part of the plane of a point that no equation holds.
        let mut squares: Vec<[f64; 3]> = (0..self.points.len())
            .map(|point| [2 * point, 2 * point + 1].map(|slot| f64::from(u8::from(system.free[slot]))))
            .map(|[x, y]| [x, y, 0.0])
            .collect();
        let mut loose = system.free.clone();
        for Part { slots, basis, .. } in examined(&system, &numbers, FOLLOWS) {
            for (i, (&slot, free)) in slots.iter().zip(basis.freedom()).enumerate() {
                loose[slot] = free > FREE;
                if slot < 2 * self.points.len() {
                    squares[slot / 2][slot % 2] = free;
                    if slot % 2 == 0 && slots.get(i + 1) == Some(&(slot + 1)) {
                        squares[slot / 2][2] = basis.shared_freedom(i, i + 1);
                    }
                }
            }
        }
        let mut movements = Vec::new();
        for (point, &[x, y, both]) in squares.iter().enumerate() {
            // The two principal values of this symmetric matrix, and the direction of the larger one.
            let (middle, reach) = ((x + y) / 2.0, ((x - y) / 2.0).hypot(both));
            if middle - reach > FREE {
                movements.push(Movement::Anywhere(point));
            } else if middle + reach > FREE {
                let angle = (2.0 * both).atan2(x - y) / 2.0;
                let angle = if angle < 0.0 { angle + PI } else { angle };
                // Almost along the x axis from below is along the x axis.
                movements.push(Movement::Along(point, if PI - angle < 1e-9 { 0.0 } else { angle }));
            }
        }
        let sizes = |&id: &CurveId| loose[system.sizes[id]..system.sizes[id + 1]].contains(&true);
        movements.extend((0..self.curves.len()).filter(sizes).map(Movement::Size));
        Ok(movements)
    }
}
