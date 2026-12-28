// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Copies of bodies and features around an axis and in rows.

use super::*;
use fusion::PatternDistanceType::*;

/// Around the z-axis of the component.
pub(super) fn around(
    root: &Component,
    entities: &ObjectCollection,
    count: f64,
    angle: &str,
) -> Result<CircularPatternFeature> {
    let patterns = root.features()?.circular_pattern_features()?;
    let input = patterns.create_input(entities, &root.z_construction_axis()?)?;
    input.set_quantity(&ValueInput::create_by_real(count)?)?;
    input.set_total_angle(&ValueInput::create_by_string(angle)?)?;
    patterns.add(&input)
}

/// Left, front, right and back of a body in centimetres, rounded to 1e-9.
fn ground(body: &BRepBody) -> Result<[f64; 4]> {
    let span = body.bounding_box()?;
    let ([left, front, _], [right, back, _]) = (xyz(&span.min_point()?)?, xyz(&span.max_point()?)?);
    Ok([left, front, right, back].map(|value| (value * 1e9).round() / 1e9 + 0.0))
}

/// A full turn is shared evenly, a smaller one has a copy at its end.
#[test]
fn bodies_around_an_axis() -> Result<()> {
    let (app, root) = empty()?;
    let post = body(&root, [2.0, 0.0, 4.0, 1.0], 1.0)?;
    let made = around(&root, &all_of(&[post.clone()])?, 4.0, "360 deg")?;
    assert_eq!((made.name()?, made.bodies()?.count()?, made.faces()?.count()?), ("CircularPattern1".into(), 3, 18));
    let copies = named(&[("Body2", 2.0), ("Body3", 2.0), ("Body4", 2.0)]);
    assert_eq!(bodies(&made.bodies()?)?, copies);
    let places = made.bodies()?.all()?.iter().map(ground).collect::<Result<Vec<_>>>()?;
    assert_eq!(places, [[-1.0, 2.0, 0.0, 4.0], [-4.0, -1.0, -2.0, 0.0], [0.0, -4.0, 1.0, -2.0]]);
    assert_eq!(ground(&post)?, [2.0, 0.0, 4.0, 1.0]);

    // The other way round.
    let made = around(&root, &all_of(&[post])?, 3.0, "-180 deg")?;
    let places = made.bodies()?.all()?.iter().map(ground).collect::<Result<Vec<_>>>()?;
    assert_eq!(places, [[0.0, -4.0, 1.0, -2.0], [-4.0, -1.0, -2.0, 0.0]]);
    assert!(is_healthy(&made)?);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// A copy of a feature does with the same bodies what the feature did with them.
#[test]
fn features_around_an_axis() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [-5.0, -5.0, 5.0, 5.0], 1.0)?;
    let other = body(&root, [-5.0, -5.0, 5.0, 5.0], 1.0)?;
    let hole = block(&root, [2.0, 2.0, 3.0, 3.0], 1.0, CutFeatureOperation, Some(&[plate.clone()]))?;
    let made = around(&root, &all_of(&[hole])?, 4.0, "360 deg")?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 96.0), ("Body2", 100.0)]));
    assert_eq!((made.bodies()?.count()?, made.bodies()?.item(0)?), (1, plate.clone()));
    // Four walls of three holes.
    assert_eq!((made.faces()?.count()?, plate.faces()?.count()?), (12, 22));

    // Several features, one after the other: a peg on each plate, and a body of its own.
    let peg = block(&root, [4.0, 0.0, 6.0, 1.0], 1.0, JoinFeatureOperation, Some(&[other]))?;
    let free = block(&root, [8.0, 0.0, 9.0, 1.0], 1.0, NewBodyFeatureOperation, None)?;
    let made = around(&root, &all_of(&[peg.base().clone(), free.base().clone()])?, 2.0, "2 * 180 deg")?;
    let expected = named(&[("Body1", 96.0), ("Body2", 102.0), ("Body3", 1.0), ("Body4", 1.0)]);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, expected);
    assert_eq!(bodies(&made.bodies()?)?, named(&[("Body2", 102.0), ("Body4", 1.0)]));

    // Undone, all of it is gone.
    assert!(made.delete_me()?);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 96.0), ("Body2", 101.0), ("Body3", 1.0)]));
    Ok(())
}

/// The health is assumed from the feature that is repeated.
#[test]
fn a_pattern_that_changes_nothing_says_so() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [2.0, 2.0, 5.0, 5.0], 1.0)?;
    let hole = block(&root, [3.0, 3.0, 4.0, 4.0], 1.0, CutFeatureOperation, Some(&[plate]))?;
    let made = around(&root, &all_of(&[hole])?, 2.0, "360 deg")?;
    assert!(!is_healthy(&made)?);
    assert_eq!(made.error_or_warning_message()?, "No target body!");
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 8.0)]));
    Ok(())
}

#[test]
fn what_no_pattern_can_repeat() -> Result<()> {
    let (_, root) = empty()?;
    let first = block(&root, [2.0, 0.0, 4.0, 1.0], 1.0, NewBodyFeatureOperation, None)?;
    let post = first.bodies()?.item(0)?;
    let fault = |entities: &[Base], count: f64| -> Result<Fault> {
        Ok(around(&root, &all_of(entities)?, count, "360 deg").expect_err("this is an error").fault)
    };
    let (step, body) = (first.base().clone(), post.base().clone());
    assert_eq!(fault(&[step, body.clone()], 2.0)?, Fault::Refused);
    assert_eq!(fault(&[], 2.0)?, Fault::Refused);
    assert_eq!(fault(&[body.clone()], 2.5)?, Fault::Refused);
    assert_eq!(fault(&[body], 0.0)?, Fault::Refused);
    assert_eq!(fault(&[post.faces()?.item(0)?.base().clone()], 2.0)?, Fault::Missing);
    assert_eq!((root.b_rep_bodies()?.count()?, root.features()?.count()?), (1, 1));
    Ok(())
}

/// Around the middle an odd number lies the same on both sides. Where Fusion puts the one more of an even number is not
/// known; a full turn has no middle.
#[test]
fn around_an_axis_on_both_sides() -> Result<()> {
    let (_, root) = empty()?;
    let post = body(&root, [2.0, 0.0, 4.0, 1.0], 1.0)?;
    let made = |count: f64, angle: &str| -> Result<CircularPatternFeature> {
        let patterns = root.features()?.circular_pattern_features()?;
        let input = patterns.create_input(&all_of(&[post.clone()])?, &root.z_construction_axis()?)?;
        input.set_quantity(&ValueInput::create_by_real(count)?)?;
        input.set_total_angle(&ValueInput::create_by_string(angle)?)?;
        input.set_is_symmetric(true)?;
        patterns.add(&input)
    };
    assert_eq!(made(2.0, "180 deg").expect_err("this is an error").fault, Fault::Missing);
    let places = made(3.0, "180 deg")?.bodies()?.all()?.iter().map(ground).collect::<Result<Vec<_>>>()?;
    assert_eq!(places, [[0.0, -4.0, 1.0, -2.0], [-1.0, 2.0, 0.0, 4.0]]);
    assert_eq!(made(2.0, "360 deg")?.bodies()?.count()?, 1);
    Ok(())
}

/// In rows along the x-axis: as many as this, this many centimetres from one to the next.
fn in_rows(
    root: &Component,
    entities: &ObjectCollection,
    count: f64,
    step: f64,
) -> Result<(RectangularPatternFeatures, RectangularPatternFeatureInput)> {
    let patterns = root.features()?.rectangular_pattern_features()?;
    let (count, step) = (ValueInput::create_by_real(count)?, ValueInput::create_by_real(step)?);
    let along = root.x_construction_axis()?;
    let input = patterns.create_input(entities, &along, &count, &step, SpacingPatternDistanceType)?;
    Ok((patterns, input))
}

/// Left and front of the bodies of a feature in centimetres, rounded to 1e-9.
fn corners(made: &RectangularPatternFeature) -> Result<Vec<[f64; 2]>> {
    made.bodies()?.all()?.iter().map(|body| ground(body).map(|[left, front, ..]| [left, front])).collect()
}

/// The feet of a bin: the bodies of the feature are the copies alone. That the copies along the second direction follow
/// each other is assumed.
#[test]
fn bodies_in_rows() -> Result<()> {
    let (app, root) = empty()?;
    let post = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let (patterns, input) = in_rows(&root, &all_of(&[post.clone()])?, 2.0, 4.0)?;
    let real = |value| ValueInput::create_by_real(value);
    input.set_direction_two_entity(&root.y_construction_axis()?)?;
    input.set_quantity_two(&real(3.0)?)?;
    input.set_distance_two(&real(5.0)?)?;
    let made = patterns.add(&input)?;
    assert_eq!((made.name()?, made.faces()?.count()?), ("RectangularPattern1".into(), 30));
    assert_eq!(corners(&made)?, [[0.0, 5.0], [0.0, 10.0], [4.0, 0.0], [4.0, 5.0], [4.0, 10.0]]);
    assert_eq!((ground(&post)?, root.b_rep_bodies()?.count()?), ([0.0, 0.0, 1.0, 1.0], 6));

    // One row, against the axis, and one that has the original in the middle.
    let (_, input) = in_rows(&root, &all_of(&[post.clone()])?, 3.0, -2.0)?;
    assert_eq!(corners(&patterns.add(&input)?)?, [[-2.0, 0.0], [-4.0, 0.0]]);
    let (_, input) = in_rows(&root, &all_of(&[post.clone()])?, 3.0, 2.0)?;
    input.set_is_symmetric_in_direction_one(true)?;
    assert_eq!(corners(&patterns.add(&input)?)?, [[-2.0, 0.0], [2.0, 0.0]]);

    // The distance from the first to the last.
    let (_, input) = in_rows(&root, &all_of(&[post])?, 3.0, 8.0)?;
    input.set_pattern_distance_type(ExtentPatternDistanceType)?;
    assert_eq!(corners(&patterns.add(&input)?)?, [[4.0, 0.0], [8.0, 0.0]]);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// A hole that is repeated goes through the same plate, and one place alone is no fault: a bin of one unit asks for it.
#[test]
fn features_in_rows() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 10.0, 10.0], 1.0)?;
    let hole = block(&root, [1.0, 1.0, 2.0, 2.0], 1.0, CutFeatureOperation, Some(&[plate.clone()]))?;
    let (patterns, input) = in_rows(&root, &all_of(&[hole])?, 4.0, 2.0)?;
    let made = patterns.add(&input)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 96.0)]));
    assert_eq!((made.bodies()?.count()?, made.faces()?.count()?, plate.faces()?.count()?), (1, 12, 22));

    let (_, input) = in_rows(&root, &all_of(&[plate])?, 1.0, 2.0)?;
    let made = patterns.add(&input)?;
    assert_eq!((made.bodies()?.count()?, root.b_rep_bodies()?.count()?), (0, 1));
    Ok(())
}

#[test]
fn rows_that_nobody_knows() -> Result<()> {
    let (_, root) = empty()?;
    let post = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let all = all_of(&[post.clone()])?;
    let fault = |count: f64, step: f64, change: &dyn Fn(&RectangularPatternFeatureInput) -> Result<()>| {
        let (patterns, input) = in_rows(&root, &all, count, step)?;
        change(&input)?;
        Ok::<_, Error>(patterns.add(&input).expect_err("this is an error").fault)
    };
    let as_it_is = |_: &RectangularPatternFeatureInput| Ok(());
    assert_eq!(fault(0.0, 2.0, &as_it_is)?, Fault::Refused);
    assert_eq!(fault(1.5, 2.0, &as_it_is)?, Fault::Refused);
    assert_eq!(fault(2.0, 0.0, &as_it_is)?, Fault::Refused);
    // A second direction without its quantity, one along an edge, an even number around the middle.
    let second = root.y_construction_axis()?;
    assert_eq!(fault(2.0, 2.0, &|input| input.set_direction_two_entity(&second))?, Fault::Missing);
    let edge = post.edges()?.item(0)?;
    assert_eq!(fault(2.0, 2.0, &|input| input.set_direction_one_entity(&edge))?, Fault::Missing);
    assert_eq!(fault(2.0, 2.0, &|input| input.set_is_symmetric_in_direction_one(true))?, Fault::Missing);
    assert_eq!(root.b_rep_bodies()?.count()?, 1);
    Ok(())
}
