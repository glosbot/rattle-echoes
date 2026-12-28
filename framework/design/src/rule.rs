// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What holds the curves of a sketch together. The sketch is solved whenever its constraints or dimensions change, and
//! whenever a parameter changes that a dimension uses.

use crate::{Input, ParameterId, Session, SketchId, SketchNode, Unit};
use num::{Error, Matrix, Result, Vec3};
use sketch::solver::{self, Constraint, Dimension, Entity, Links, Size, State};
use sketch::{CurveKind, Drawing};

/// How far, in millimetres, the solver may move a corner that has just been rounded: more than its rounding errors,
/// less than anything that a rule asks for.
const STILL: f64 = 1e-7;

/// The constraints and dimensions of a sketch. They speak of the points and curves of its drawing by their numbers.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// What was fixed by hand. The origin, and a curve that comes from a body, are fixed without being named here.
    pub fixed: Vec<Entity>,
    /// In the order in which they were added. Nothing is left in the place of one that was deleted, so that the others
    /// keep their numbers.
    pub constraints: Vec<Option<Constraint>>,
    /// In the order in which they were added, also with nothing in the place of one that was deleted.
    /// `Session::add_dimension` adds one.
    pub dimensions: Vec<Option<SketchDimension>>,
}

/// A size in a sketch, with a parameter that has its value.
#[derive(Clone, Debug)]
pub struct SketchDimension {
    /// What it measures. `Size::OffsetOf` counts in `Rules::constraints`, with the empty places.
    pub size: Size,
    /// A driving dimension holds the sketch, a driven one only tells what came out.
    pub driving: bool,
    /// Its value, in millimetres or radians.
    pub parameter: ParameterId,
    /// The value with which the sketch was solved last. A driven dimension does not use it.
    solved: f64,
}

/// The sketches that a change has touched, as they were before it.
type Before = Vec<(SketchId, SketchNode)>;

impl Rules {
    /// The same for the solver, whose list of constraints has no empty places.
    pub fn links(&self) -> Result<Links> {
        let size = |size: Size| match size {
            Size::OffsetOf(number) => match self.constraints.get(..=number) {
                Some([before @ .., Some(_)]) => Ok(Size::OffsetOf(before.iter().flatten().count())),
                _ => Err(Error::refused("a dimension measures an offset that was deleted")),
            },
            other => Ok(other),
        };
        let dimension =
            |own: &SketchDimension| Ok(Dimension { size: size(own.size)?, value: own.solved, driving: own.driving });
        Ok(Links {
            fixed: [Entity::Point(SketchNode::ORIGIN as usize)].into_iter().chain(self.fixed.iter().copied()).collect(),
            constraints: self.constraints.iter().flatten().cloned().collect(),
            dimensions: self.dimensions.iter().flatten().map(dimension).collect::<Result<_>>()?,
        })
    }

    /// Everything that is fixed or held or measured by a rule.
    fn named(&self) -> Result<Vec<Entity>> {
        let Links { fixed: mut named, constraints, dimensions } = self.links()?;
        named.extend(constraints.iter().flat_map(Constraint::entities));
        named.extend(dimensions.iter().flat_map(|own| own.size.entities()));
        Ok(named)
    }

    /// One of the dimensions. Refused when it was deleted.
    pub fn dimension(&self, number: u32) -> Result<&SketchDimension> {
        match self.dimensions.get(number as usize) {
            Some(Some(own)) => Ok(own),
            Some(None) => Err(Error::refused("the dimension is no longer valid")),
            None => Err(Error::argument("there is no such dimension")),
        }
    }

    /// Takes out everything that refers to one of these. Gives the parameters of the dimensions that went.
    fn forget(&mut self, gone: &[Entity]) -> Vec<ParameterId> {
        let is_gone = |own: Vec<Entity>| own.iter().any(|own| gone.contains(own));
        self.fixed.retain(|own| !gone.contains(own));
        for own in &mut self.constraints {
            own.take_if(|own| is_gone(own.entities()));
        }
        let holds = |number: usize| matches!(self.constraints.get(number), Some(Some(_)));
        let goes = |own: &mut SketchDimension| match own.size {
            Size::OffsetOf(number) => !holds(number),
            size => is_gone(size.entities()),
        };
        self.dimensions.iter_mut().filter_map(|own| own.take_if(goes)).map(|own| own.parameter).collect()
    }
}

impl Session {
    /// Changes what holds a sketch together and moves its points until all of it holds. When that is not possible, or
    /// `change` fails, the sketch stays as it was.
    pub fn change_rules(&mut self, id: SketchId, change: impl FnOnce(&mut Rules) -> Result<()>) -> Result<()> {
        let mut rules = self.sketch(id)?.rules.clone();
        change(&mut rules)?;
        self.all_or_nothing(|session, before| {
            session.hold(id, rules, before)?;
            session.follow_parameters(before)
        })
    }

    /// Rounds the corner of two lines, each given with a point near the part that stays, and holds the arc tangent to
    /// both. That Fusion adds these two constraints is assumed. Gives the number of the arc.
    ///
    /// A corner that a rule names stays as a point on both lines, so a dimension from corner to corner keeps its size.
    /// For Fusion this is assumed too, and the report says so: in a design whose shape is known the sizes of a
    /// rectangle stay the same when its corners are rounded. Rules that hold neither way are missing.
    pub fn round_corner(&mut self, id: SketchId, first: (u32, Vec3), second: (u32, Vec3), radius: f64) -> Result<u32> {
        let sketch = self.sketch(id)?;
        let (mut drawing, mut rules) = (sketch.drawing.clone(), sketch.rules.clone());
        let arc = self.kernel.round_corner(&mut drawing, first, second, radius)?;
        let named = rules.named()?;
        let kept = keep_corner(&sketch.drawing, &mut drawing, [first.0, second.0], arc, &named)?;
        for line in [first.0, second.0] {
            rules.constraints.push(Some(Constraint::Tangent(line as usize, arc as usize)));
        }
        let corner_stays = !kept.is_empty();
        rules.constraints.extend(kept.into_iter().map(Some));
        let (mut held, links) = (drawing.clone(), rules.links()?);
        let holds = solver::solve(&mut held, &links);
        let stays = held.points.iter().zip(&drawing.points).all(|(a, b)| (*a - *b).length() <= STILL);
        if holds.is_err() || !stays {
            return Err(Error::missing("rounding a corner whose lines a rule of the sketch holds", "sketch"));
        }
        self.draw(id, |old| *old = drawing)?;
        self.sketch_mut(id)?.rules = rules;
        if corner_stays {
            self.report.assume("the corner of a sketch that a rule names stays as a point when it is rounded");
        }
        Ok(arc)
    }

    /// Deletes a curve of a sketch with the points that hang on nothing else, or a single point. The constraints and
    /// dimensions of what goes are deleted with it, and the parameters of these dimensions. Nothing moves, and what is
    /// left keeps its numbers. That Fusion does the same is assumed, most of all for a constraint of several curves,
    /// which goes with the first of them.
    ///
    /// Refused: the origin, a point that a curve hangs on, what was deleted before. Missing: a dimension that the
    /// formula of another parameter uses. After an error the sketch is as it was.
    pub fn erase(&mut self, id: SketchId, what: Entity) -> Result<()> {
        let sketch = self.sketch(id)?;
        let (mut drawing, mut rules) = (sketch.drawing.clone(), sketch.rules.clone());
        let gone = drawing.erase(what, &[SketchNode::ORIGIN])?;
        let parameters = rules.forget(&gone);
        if let Some(user) = self.take_parameters(&parameters) {
            return Err(Error::missing(&format!("deleting a dimension that the parameter {user} uses"), "sketch"));
        }
        self.draw(id, |old| *old = drawing)?;
        self.sketch_mut(id)?.rules = rules;
        Ok(())
    }

    /// Moves curves and points of a sketch together, as [`Drawing::shift`] does it. Also refused: what is fixed, such
    /// as the origin. Also missing: a move after which a rule of the sketch would pull something elsewhere. After an
    /// error the sketch is as it was.
    pub fn shift_drawn(&mut self, id: SketchId, what: &[Entity], by: &Matrix) -> Result<()> {
        let sketch = self.sketch(id)?;
        let (mut drawing, links) = (sketch.drawing.clone(), sketch.rules.links()?);
        let moved = drawing.shift(what, by)?;
        if links.fixed.iter().any(|own| moved.contains(own) || what.contains(own)) {
            return Err(Error::refused("what is fixed in a sketch cannot be moved"));
        }
        let mut held = drawing.clone();
        let holds = solver::solve(&mut held, &links);
        let stays = held.points.iter().zip(&drawing.points).all(|(a, b)| (*a - *b).length() <= STILL);
        if holds.is_err() || !stays {
            return Err(Error::missing("moving curves that a rule of the sketch holds", "sketch"));
        }
        self.draw(id, |old| *old = drawing)
    }

    /// How well a sketch is defined.
    pub fn sketch_state(&self, id: SketchId) -> Result<State> {
        let sketch = self.sketch(id)?;
        solver::solve(&mut sketch.drawing.clone(), &sketch.rules.links()?)
    }

    /// Adds a dimension with the size that it finds, so nothing moves, and with a parameter `d1`, `d2`, ... Gives its
    /// number in `Rules::dimensions`.
    pub fn add_dimension(&mut self, id: SketchId, size: Size, driving: bool) -> Result<u32> {
        let solved = self.size_now(id, size)?;
        let unit = if matches!(size, Size::Angle { .. }) { Unit::DEG } else { self.length_unit };
        let parameter = self.add_dimension_parameter(id, solved, unit)?;
        let dimensions = &mut self.sketch_mut(id)?.rules.dimensions;
        dimensions.push(Some(SketchDimension { size, driving, parameter, solved }));
        Ok(dimensions.len() as u32 - 1)
    }

    /// Lets a dimension hold the sketch, or only measure it. It takes the size that it finds, so nothing moves; a
    /// formula of its parameter is given up.
    pub fn set_driving(&mut self, id: SketchId, number: u32, driving: bool) -> Result<()> {
        let own = self.sketch(id)?.rules.dimension(number)?;
        let (size, parameter) = (own.size, own.parameter);
        let solved = self.size_now(id, size)?;
        let own = SketchDimension { size, driving, parameter, solved };
        self.sketch_mut(id)?.rules.dimensions[number as usize] = Some(own);
        self.put_input(parameter, Input::Value(solved))
    }

    /// The size of a driven dimension as the sketch is now, or nothing for any other parameter.
    pub(crate) fn driven_size(&self, id: ParameterId) -> Option<Result<f64>> {
        let sketch = self.parameter(id).ok()?.sketch?;
        let dimensions = &self.sketch(sketch).ok()?.rules.dimensions;
        let own = dimensions.iter().flatten().find(|own| own.parameter == id && !own.driving)?;
        Some(self.size_now(sketch, own.size))
    }

    fn size_now(&self, id: SketchId, size: Size) -> Result<f64> {
        let sketch = self.sketch(id)?;
        // The solver takes the size as one of its own dimensions does.
        let one = SketchDimension { size, driving: false, parameter: ParameterId(0), solved: 0.0 };
        let links = Rules { dimensions: vec![Some(one)], ..sketch.rules.clone() }.links()?;
        solver::Sketch::of(&sketch.drawing, &links)?.measure(&links.dimensions[0].size).map_err(Error::refused)
    }

    /// Gives a parameter another value or formula, and moves the sketches that use it.
    pub(crate) fn change_input(&mut self, id: ParameterId, input: Input) -> Result<()> {
        let old = self.parameter(id)?.input.clone();
        self.put_input(id, input)?;
        let done = self.solve_changed();
        if done.is_err() {
            self.put_input(id, old)?;
        }
        done
    }

    /// Solves the sketches whose parameters have changed, or none when one of them cannot hold.
    pub(crate) fn solve_changed(&mut self) -> Result<()> {
        self.all_or_nothing(Session::follow_parameters)
    }

    /// Solves the sketches in which a driving dimension has another value than before. A sketch can move a driven
    /// dimension that is in the formula of another one, so this goes on until nothing changes.
    fn follow_parameters(&mut self, before: &mut Before) -> Result<()> {
        for _ in 0..=self.sketches.len() {
            let mut same = true;
            for id in (0..self.sketches.len() as u32).map(SketchId) {
                if !self.sketches[id.0 as usize].alive {
                    continue;
                }
                let mut changed = Vec::new();
                for (number, own) in self.sketch(id)?.rules.dimensions.iter().enumerate() {
                    let Some(own) = own.as_ref().filter(|own| own.driving) else {
                        continue;
                    };
                    let value = self.parameter_value(own.parameter)?;
                    if value < 0.0 {
                        return Err(Error::missing("a dimension below zero", "design"));
                    }
                    if value != own.solved {
                        changed.push((number, value));
                    }
                }
                if !changed.is_empty() {
                    let mut rules = self.sketch(id)?.rules.clone();
                    for (number, value) in changed {
                        rules.dimensions[number].iter_mut().for_each(|own| own.solved = value);
                    }
                    self.hold(id, rules, before)?;
                    same = false;
                }
            }
            if same {
                return Ok(());
            }
        }
        Err(Error::refused("a dimension depends on itself: what it moves is measured in its formula"))
    }

    /// Solves a sketch with these rules and keeps both.
    fn hold(&mut self, id: SketchId, rules: Rules, before: &mut Before) -> Result<()> {
        let mut drawing: Drawing = self.sketch(id)?.drawing.clone();
        solver::solve(&mut drawing, &rules.links()?)?;
        if before.iter().all(|(old, _)| *old != id) {
            before.push((id, self.sketch(id)?.clone()));
        }
        // A drawing that stays as it is keeps its areas.
        if self.sketch(id)?.drawing != drawing {
            self.draw(id, |old| *old = drawing)?;
        }
        self.sketch_mut(id)?.rules = rules;
        Ok(())
    }

    fn all_or_nothing(&mut self, change: impl FnOnce(&mut Session, &mut Before) -> Result<()>) -> Result<()> {
        let mut before = Before::new();
        let done = change(self, &mut before);
        if done.is_err() {
            before.into_iter().for_each(|(id, node)| self.sketches[id.0 as usize] = node);
        }
        done
    }
}

/// Puts the ends that two lines had before their corner was rounded back in the corner, if a rule names them, and gives
/// the lines ends of their own at the arc. The answer holds each such end on its line.
fn keep_corner(
    before: &Drawing,
    after: &mut Drawing,
    lines: [u32; 2],
    arc: u32,
    named: &[Entity],
) -> Result<Vec<Constraint>> {
    let mut ends = Vec::new();
    for line in lines {
        ends.push(
            trimmed_end(before, after, line).ok_or_else(|| Error::broken("rounding a corner left a line whole"))?,
        );
    }
    let place = |point: u32| before.points[point as usize];
    let mut kept = Vec::new();
    for (line, end) in lines.into_iter().zip(ends.iter().copied()) {
        if !named.contains(&Entity::Point(end as usize)) {
            continue;
        }
        if (place(ends[0]) - place(ends[1])).length() > STILL {
            return Err(Error::missing(
                "rounding a corner that a rule holds and that the lines do not reach",
                "sketch",
            ));
        }
        let trimmed = after.points[end as usize];
        if trimmed != place(end) {
            let own = after.point(trimmed);
            for curve in [lines[0], lines[1], arc] {
                put_end(&mut after.curves[curve as usize].kind, end, own);
            }
            after.points[end as usize] = place(end);
        }
        kept.push(Constraint::Coincident(end as usize, Entity::Curve(line as usize)));
    }
    Ok(kept)
}

/// The point on which the shortened end of a line hung.
fn trimmed_end(before: &Drawing, after: &Drawing, line: u32) -> Option<u32> {
    let [old, new] = [before, after].map(|drawing| match drawing.curves[line as usize].kind {
        CurveKind::Line { start, end } => Some([start, end]),
        _ => None,
    });
    let moved = |(a, b): &(u32, u32)| a != b || before.points[*a as usize] != after.points[*b as usize];
    old?.into_iter().zip(new?).find(moved).map(|(end, _)| end)
}

/// Lets a line or an arc that begins or ends in a point do so in another one.
fn put_end(kind: &mut CurveKind, old: u32, new: u32) {
    if let CurveKind::Line { start, end } | CurveKind::Arc { start, end, .. } = kind {
        [start, end].into_iter().filter(|point| **point == old).for_each(|point| *point = new);
    }
}
