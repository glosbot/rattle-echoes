// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Measures that hold a sketch, driven by named parameters of the document (`constraint_ops.py`).
//!
//! A sketch then says "this distance is `rp_if_seat_z`" and not a number, and who edits the parameter in Fusion moves
//! every sketch that quotes it, in all components.
//!
//! The original also has a function for each rule of Fusion, which here is a call of `rules.constraints`, and measures
//! without a parameter, which no design uses. A value from an expression is `cad::text`.

use crate::calls::*;
use crate::{Result, Stop};
use std::f64::consts::PI;

/// Two coordinates of the corners of a section are the same when they differ by less, in millimetres.
const SAME: f64 = 1e-7;
/// The number of a measure stands this far to the right of its middle and above it, in centimetres.
const TEXT_GAP: f64 = 0.3;

/// The rules and measures of one sketch.
#[derive(Clone, Debug)]
pub struct Rules {
    sketch: Sketch,
    /// For rules without a number: parallel, coincident and so on.
    pub constraints: GeometricConstraints,
    dimensions: SketchDimensions,
}

impl Rules {
    /// `ConstraintOps(sketch)`
    #[track_caller]
    pub fn new(sketch: &Sketch) -> Result<Rules> {
        Ok(Rules {
            sketch: sketch.clone(),
            constraints: sketch.geometric_constraints()?,
            dimensions: sketch.sketch_dimensions()?,
        })
    }

    /// `dimension_length(line, expression)`
    #[track_caller]
    pub fn drive_length(&self, line: &SketchLine, expression: &str) -> Result<()> {
        let from = line.start_sketch_point()?.geometry()?;
        let to = line.end_sketch_point()?.geometry()?;
        let text = point(0.5 * (from.x()? + to.x()?) + TEXT_GAP, 0.5 * (from.y()? + to.y()?) + TEXT_GAP, 0.0);
        let (from, to) = (line.start_sketch_point()?, line.end_sketch_point()?);
        let along = DimensionOrientations::AlignedDimensionOrientation;
        let length = self.dimensions.add_distance_dimension(&from, &to, along, &text)?;
        drive(&length, expression)
    }

    /// `dimension_radius_expr(circle, expression)`
    #[track_caller]
    pub fn drive_radius(&self, circle: &SketchCircle, expression: &str) -> Result<()> {
        let middle = circle.center_sketch_point()?.geometry()?;
        let text = point(middle.x()? + TEXT_GAP, middle.y()? + TEXT_GAP, 0.0);
        let radius = self.dimensions.add_radial_dimension(circle, &text)?;
        drive(&radius, expression)
    }

    /// `dimension_from_origin(point, orientation, expression)`: how far the point lies from the sketch's 0,0 along one
    /// axis of the sketch.
    #[track_caller]
    fn drive_place(&self, corner: &SketchPoint, is_along_u: bool, expression: &str) -> Result<()> {
        let along = match is_along_u {
            true => DimensionOrientations::HorizontalDimensionOrientation,
            false => DimensionOrientations::VerticalDimensionOrientation,
        };
        let place = corner.geometry()?;
        let text = point(place.x()? * 0.5 + TEXT_GAP, place.y()? * 0.5 + TEXT_GAP, 0.0);
        let origin = self.sketch.origin_point()?;
        let distance = self.dimensions.add_distance_dimension(&origin, corner, along, &text)?;
        drive(&distance, expression)
    }
}

/// `set_dimension_expression(dimension, expression)`: the measure is made with the size that is there, and only then
/// gets its expression. So nothing moves when the two agree.
#[track_caller]
fn drive(dimension: &SketchDimension, expression: &str) -> Result<()> {
    let Some(parameter) = dimension.driving_parameter()? else {
        return Err(Stop::runtime(format!(
            "set_dimension_expression: dimension '{}' has no parameter (is the design parametric?)",
            dimension.object_type()?
        )));
    };
    parameter.set_expression(expression)?;
    if !dimension.is_driving()? {
        return Err(Stop::runtime(format!(
            "set_dimension_expression: '{expression}' is a driven (reference) dimension - it cannot drive the sketch"
        )));
    }
    Ok(())
}

/// A parameter with a name that the document gets.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedValue {
    /// Expressions quote it.
    pub name: String,
    /// It may quote parameters that stand before it.
    pub expression: String,
    /// `mm` or another length, `deg` or `rad`, or nothing for a plain number.
    pub unit: String,
    /// Shown beside it in Fusion.
    pub comment: String,
}

/// `write_user_parameters(design, rows)`: makes them in this order, or changes those that are there already. Gives what
/// Fusion works out for each, in its unit.
///
/// Every build writes them again. An expression that somebody edited in Fusion is lost then.
#[track_caller]
pub fn write_parameters(design: &Design, values: &[NamedValue]) -> Result<Vec<f64>> {
    let mut results = Vec::new();
    for value in values {
        let parameter = write_parameter(design, value)?;
        // Fusion itself counts in centimetres and radians.
        results.push(match value.unit.as_str() {
            "deg" | "degree" => parameter.value()? * (180.0 / PI),
            "rad" | "" => parameter.value()?,
            length => design.units_manager()?.convert(parameter.value()?, "cm", length)?,
        });
    }
    Ok(results)
}

/// `ensure_user_parameter(design, name, expression, unit, comment)`
#[track_caller]
fn write_parameter(design: &Design, value: &NamedValue) -> Result<UserParameter> {
    let NamedValue { name, expression, unit, comment } = value;
    if design.design_type()? != DesignTypes::ParametricDesignType {
        return Err(Stop::runtime(
            "ensure_user_parameter: the design is in DIRECT modelling mode; user parameters and driving dimensions \
             need parametric mode",
        ));
    }
    let parameters = design.user_parameters()?;
    if let Some(known) = parameters.item_by_name(name)? {
        if known.expression()? != *expression {
            known.set_expression(expression)?;
        }
        if !comment.is_empty() && known.comment()? != *comment {
            known.set_comment(comment)?;
        }
        return Ok(known);
    }
    parameters.try_add(name, &text(expression)?, unit, comment)?.ok_or_else(|| {
        Stop::runtime(format!("ensure_user_parameter: Fusion refused parameter '{name}' = '{expression}' ({unit})"))
    })
}

/// What holds one coordinate of a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold<'a> {
    /// The corner lies on the axis of the revolution.
    Axis,
    /// The number that it has now. For coordinates on which nothing else depends.
    AsDrawn,
    /// This expression.
    By(&'a str),
}

/// How a section is held.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldSection {
    /// The axis of the sketch along which the radius runs, `u` or `v`.
    pub radius_axis: &'static str,
    /// What holds each run of corners, for example `R[5]=rp_if_rim_r_inner`. The number is that of the first corner.
    pub driven_by: Vec<String>,
}

/// `constrain_revolved_section(sketch, segments, points, expressions, who)`: holds a closed outline that will be
/// revolved, until nothing of it can move.
///
/// `corners` have the radius and the height in millimetres. Each line starts at the corner with its number and ends at
/// the next. Lines along an axis get a rule, and each run of corners with the same radius or height gets one measure
/// from the origin. All corners of such a run must be held by the same.
///
/// Along which axis of the sketch the radius runs is measured. On the planes XZ and YZ a guess is often wrong.
#[track_caller]
pub fn hold_section(
    sketch: &Sketch,
    lines: &[SketchLine],
    corners: &[(f64, f64)],
    holds: &[(Hold, Hold)],
    who: &str,
) -> Result<HeldSection> {
    let count = corners.len();
    if lines.len() != count || holds.len() != count {
        return Err(Stop::value(format!(
            "{who}: {count} points, {} segments, {} expression rows - they must describe the same loop",
            lines.len(),
            holds.len()
        )));
    }
    let rules = Rules::new(sketch)?;
    let mut points = Vec::new();
    for line in lines {
        points.push(line.start_sketch_point()?);
    }
    let radius = Side::new("R", corners.iter().zip(holds).map(|(corner, hold)| (corner.0, hold.0)));
    let height = Side::new("Z", corners.iter().zip(holds).map(|(corner, hold)| (corner.1, hold.1)));
    let radius_is_u = radius_is_u(&points, &radius, &height, who)?;
    level(&rules, lines, &radius, &height, radius_is_u, who)?;

    let mut driven_by = Vec::new();
    for (side, is_u) in [(radius, radius_is_u), (height, !radius_is_u)] {
        for run in runs(&side.same) {
            let (number, hold) = side.held(&run, who)?;
            let first = run[0];
            let expression = match hold {
                Hold::Axis => {
                    // Fusion takes no measure of zero. As in the original this is right for a radius only.
                    let origin = sketch.origin_point()?;
                    if radius_is_u {
                        rules.constraints.add_vertical_points(&origin, &points[first])?;
                    } else {
                        rules.constraints.add_horizontal_points(&origin, &points[first])?;
                    }
                    driven_by.push(format!("{}[{first}]=axis", side.name));
                    continue;
                }
                Hold::AsDrawn => format!("{number:.6} mm"),
                Hold::By(expression) => expression.to_string(),
            };
            rules.drive_place(&points[first], is_u, &expression)?;
            driven_by.push(format!("{}[{first}]={expression}", side.name));
        }
    }
    if !sketch.is_fully_constrained()? {
        return Err(Stop::value(format!(
            "{who}: sketch '{}' is NOT fully constrained after {} constraints - an under-constrained section can drift \
             when a parameter is edited",
            sketch.name()?,
            driven_by.len()
        )));
    }
    Ok(HeldSection { radius_axis: if radius_is_u { "u" } else { "v" }, driven_by })
}

/// The radii or the heights of all corners.
struct Side<'a> {
    name: &'static str,
    corners: Vec<(f64, Hold<'a>)>,
    /// For each corner whether the next one, after the last the first, has the same coordinate.
    same: Vec<bool>,
}

impl<'a> Side<'a> {
    fn new(name: &'static str, corners: impl Iterator<Item = (f64, Hold<'a>)>) -> Side<'a> {
        let corners: Vec<(f64, Hold)> = corners.collect();
        let next = corners.iter().cycle().skip(1);
        let same = corners.iter().zip(next).map(|(corner, next)| (corner.0 - next.0).abs() < SAME).collect();
        Side { name, corners, same }
    }

    /// The coordinate of a run and what holds it.
    #[track_caller]
    fn held(&self, run: &[usize], who: &str) -> Result<(f64, Hold<'a>)> {
        let first = self.corners[run[0]];
        if run.iter().all(|i| self.corners[*i].1 == first.1) {
            return Ok(first);
        }
        Err(Stop::value(format!(
            "{who}: section points {run:?} share a {} but were given different expressions {}",
            self.name,
            list(run.iter().map(|i| self.corners[*i].1))
        )))
    }
}

/// Whether the radius runs along the first axis of the sketch: the first line with one height tells it.
#[track_caller]
fn radius_is_u(points: &[SketchPoint], radius: &Side, height: &Side, who: &str) -> Result<bool> {
    let Some(i) = (0..points.len()).find(|i| height.same[*i] && !radius.same[*i]) else {
        return Err(Stop::value(format!(
            "{who}: the section has no constant-Z run - the sketch's axis mapping cannot be measured"
        )));
    };
    let (from, to) = (points[i].geometry()?, points[(i + 1) % points.len()].geometry()?);
    Ok((to.x()? - from.x()?).abs() > (to.y()? - from.y()?).abs())
}

/// Gives every line along an axis its rule.
#[track_caller]
fn level(
    rules: &Rules,
    lines: &[SketchLine],
    radius: &Side,
    height: &Side,
    radius_is_u: bool,
    who: &str,
) -> Result<()> {
    for (i, line) in lines.iter().enumerate() {
        let runs_along_u = match (radius.same[i], height.same[i]) {
            (true, true) => return Err(Stop::value(format!("{who}: section segment {i} is degenerate"))),
            (false, true) => radius_is_u,
            (true, false) => !radius_is_u,
            (false, false) => continue,
        };
        if runs_along_u {
            rules.constraints.add_horizontal(line)?;
        } else {
            rules.constraints.add_vertical(line)?;
        }
    }
    Ok(())
}

/// The runs of corners that are joined to the next one, each with its smallest number first. The run over the end of
/// the loop belongs to the first corner.
fn runs(joined: &[bool]) -> Vec<Vec<usize>> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for i in 0..joined.len() {
        match runs.last_mut() {
            Some(run) if joined[i - 1] => run.push(i),
            _ => runs.push(vec![i]),
        }
    }
    if runs.len() > 1
        && joined.last() == Some(&true)
        && let Some(end) = runs.pop()
    {
        runs[0].extend(end);
    }
    runs
}

/// As Python shows a sorted list of different expressions.
fn list<'a>(holds: impl Iterator<Item = Hold<'a>>) -> String {
    let mut names: Vec<(&str, String)> = holds
        .map(|hold| match hold {
            Hold::Axis => ("AXIS", "'AXIS'".to_string()),
            Hold::AsDrawn => ("None", "None".to_string()),
            Hold::By(expression) => (expression, format!("'{expression}'")),
        })
        .collect();
    names.sort();
    names.dedup();
    format!("[{}]", names.into_iter().map(|(_, shown)| shown).collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_may_go_over_the_end_of_the_loop() {
        assert_eq!(runs(&[true, false, false, true]), [vec![0, 1, 3], vec![2]]);
        assert_eq!(runs(&[false, true, false]), [vec![0], vec![1, 2]]);
        assert_eq!(runs(&[true, true, true]), [vec![0, 1, 2]]);
    }

    #[test]
    fn neighbours_are_compared_around_the_loop() {
        let side = Side::new("R", [1.0, 1.0 + 1e-9, 2.0, 1.0].map(|radius| (radius, Hold::AsDrawn)).into_iter());
        assert_eq!(side.same, [true, false, false, true]);
    }

    #[test]
    fn expressions_are_listed_as_python_does() {
        let holds = [Hold::By("rp_if_rim_z"), Hold::AsDrawn, Hold::Axis, Hold::AsDrawn].into_iter();
        assert_eq!(list(holds), "['AXIS', None, 'rp_if_rim_z']");
    }
}
