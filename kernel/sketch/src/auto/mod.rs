// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finds the rules that a drawn sketch nearly keeps already, and then the sizes that hold the rest.

mod look;
mod round;
mod rules;
mod sizes;
mod trial;

use self::trial::Trial;
use crate::Drawing;
use crate::solver::{Constraint, Dimension, Entity, Links, Movement, Sketch, State};
use num::{Error, Fault, Result};

/// The search begins again without a rule that leads elsewhere. In each round so many rules may hold something to a place
/// on a spline or an ellipse that no point marks: the solver has to search for such a place each time anew, and many of them
/// together have many solutions.
const ROUNDS: [usize; 6] = [6, 3, 0, 0, 0, 0];

/// How far a proposal may change what was drawn. Both limits hold together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// No point moves farther than this from where it was drawn, and no radius changes by more, in millimetres.
    pub place: f64,
    /// No direction counts as another one that differs from it by more than this, in radians.
    pub angle: f64,
}

impl Default for Limits {
    /// 0.1 mm and 5 degrees: for a sketch that was drawn with care, or read from a file with few digits.
    fn default() -> Limits {
        Limits { place: 0.1, angle: 5_f64.to_radians() }
    }
}

/// Something that a proposal adds to a sketch.
#[derive(Clone, Debug, PartialEq)]
pub enum Rule {
    /// What has to hold.
    Constraint(Constraint),
    /// Which size something gets.
    Dimension(Dimension),
}

/// One rule or size, and why it was chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// What to add to the sketch.
    pub rule: Rule,
    /// The reason in plain words, with what was measured before it held.
    pub why: String,
}

/// Rules and sizes that together hold a sketch in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    /// In the order in which they were chosen: rules first, then sizes. Each was tried together with all before it.
    pub steps: Vec<Step>,
    /// How well the sketch is defined with all of them: nothing is free, and nothing new is said twice.
    pub state: State,
    /// The sketch with all steps, solved. Its lists begin with what the sketch had before.
    pub sketch: Sketch,
    /// How far the point or radius that moved most is from where it was drawn, in millimetres.
    pub moved: f64,
}

impl Proposal {
    /// Adds the rules and sizes to the lists of a drawing, whose points and curves have the numbers of the sketch.
    pub fn add_to(&self, links: &mut Links) {
        for step in &self.steps {
            match &step.rule {
                Rule::Constraint(constraint) => links.constraints.push(constraint.clone()),
                Rule::Dimension(dimension) => links.dimensions.push(*dimension),
            }
        }
    }
}

/// Rules that a sketch nearly keeps already, and then sizes with round numbers, until nothing in it is free. The sketch
/// itself is not changed; `Proposal::sketch` is the solved one.
///
/// These rules are looked for, in this order: points on points and circles with one centre, points in the middle of a
/// curve or on it, points mirrored at a line, horizontal and vertical lines, lines in one line, curves that touch, parallel
/// and perpendicular lines, equal radii and lengths, points at one height or one behind the other. Then come sizes:
/// angles that are multiples of 5 degrees, diameters and radii, lengths, distances between parallel lines, distances along
/// x and y from what is held already, and other lengths and angles. A length at a slant comes early only when it is nearly a
/// multiple of 0.5 mm. A sketch in which nothing is fixed gets a place for one of its points.
///
/// What lies apart by no more than the limit comes first. Then the search looks as far as the drawing has turned out to
/// be off, at most twice the limit: what lies there by chance would otherwise take the place of a rule that was meant.
///
/// Each rule is tried with all that were chosen before it. It is left out when it says something twice, or nearly so,
/// when it makes a curve vanish, and when it moves a point farther than the limit from where it was drawn. A size gets
/// the roundest number that keeps within the limit: in steps of 10, 5, 1, 0.5, 0.1 mm and so on, angles in steps of 15,
/// 5, 1, 0.5, 0.1 degrees and so on.
///
/// At most six rules hold a point to a spline or an ellipse, or make a curve touch one, where no common point is: the
/// solver searches for such places anew each time.
///
/// `Limit` when the rules that were found, solved at once, lead to another sketch than one by one: that is rare, and
/// happens among splines that run across each other.
///
/// What the sketch has already stays, also what it says twice. Refused when that contradicts itself, and when the limits
/// are not above 0 or the angle is more than 30 degrees. `Missing` when a given direction at the end of a spline stays
/// free: no size holds it. Make the spline touch a line there, or leave its direction open.
pub fn propose(sketch: &Sketch, limits: &Limits) -> Result<Proposal> {
    let is_good = limits.place > 0.0 && limits.place.is_finite() && limits.angle > 0.0;
    if !(is_good && limits.angle <= 30_f64.to_radians()) {
        return Err(Error::argument("the limits of a proposal are above 0, and the angle is 30 degrees at most"));
    }
    // A rule that leads elsewhere when all are solved at once is left out, and the search begins again
    let mut barred: Vec<Rule> = Vec::new();
    for contacts in ROUNDS {
        let mut trial = Trial::new(sketch, *limits, barred, contacts)?;
        rules::find(&mut trial)?;
        sizes::find(&mut trial)?;
        if !trial.is_done() {
            trial.be_lenient();
            sizes::find(&mut trial)?;
        }
        if trial.state.free > 0 {
            return Err(open(&trial.now)?);
        }
        if let Some(found) = trial.finished()? {
            return Ok(found);
        }
        barred = trial.with_the_one_astray()?;
    }
    Err(Error::limit("solved at once, the rules that were found lead to another sketch than one by one"))
}

/// The same for a drawing and what holds it together already. Erased points count for nothing.
pub fn propose_for(drawing: &Drawing, links: &Links, limits: &Limits) -> Result<Proposal> {
    let mut sketch = Sketch::of(drawing, links)?;
    for &point in &drawing.gone {
        if let Some(point) = sketch.points.get_mut(point as usize) {
            point.outside = true;
        }
    }
    propose(&sketch, limits)
}

/// What stayed free, as an error.
fn open(sketch: &Sketch) -> Result<Error> {
    let what = sketch.movements()?.into_iter().next().map(|movement| match movement {
        Movement::Size(curve) => format!("the direction at an end of spline {curve} stays free: no size holds it"),
        Movement::Anywhere(point) | Movement::Along(point, _) => {
            format!("nothing was found that holds {:?}", Entity::Point(point))
        }
    });
    let text = what.unwrap_or_else(|| "nothing was found that holds the sketch".into());
    Ok(Error { fault: Fault::Missing, text, case: None })
}
