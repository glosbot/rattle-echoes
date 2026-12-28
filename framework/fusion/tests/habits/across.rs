// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Features that change bodies of another component. The edges, the target of a combine or the named bodies say where
//! the change goes; the step stands in the component whose list of features was asked.

use super::edges::{chamfer, corner, fillet, rounded, upright};
use super::places::turned_part;
use super::*;
use design::Report;

/// 3 cm wide, 2 cm deep and 2 cm high. In the root, `turned_part` lets it stand from (7, 1) to (9, 4).
pub(super) const PLATE: [f64; 4] = [1.0, 1.0, 4.0, 3.0];

fn holds(body: &BRepBody, x: f64, y: f64) -> Result<bool> {
    let point = Point3D::create(x, y, 1.0)?;
    Ok(body.point_containment(&point)? == PointContainment::PointInsidePointContainment)
}

/// The words of the steps in the lists of features of a component.
fn steps(component: &Component) -> Result<Vec<String>> {
    component.features()?.all()?.iter().map(|step| step.name()).collect()
}

#[test]
fn a_cut_into_a_named_body() -> Result<()> {
    let (app, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let (plate, second) = (body(&part, PLATE, 2.0)?, body(&part, PLATE, 2.0)?);
    // From y = 2 to 3 of the root, open to the side where x is 7: there y is 3 in the part.
    let cut = block(&root, [6.0, 2.0, 8.0, 3.0], 2.0, CutFeatureOperation, Some(&[plate.clone()]))?;
    assert_eq!(bodies(&part.b_rep_bodies()?)?, named(&[("Body1", 10.0), ("Body2", 12.0)]));
    assert_eq!((holds(&plate, 2.5, 2.5)?, holds(&plate, 2.5, 1.5)?), (false, true));
    assert_eq!((holds(&plate, 1.5, 2.5)?, holds(&plate, 3.5, 2.5)?), (true, true));
    assert!(is_healthy(&cut)?);
    assert_eq!((cut.faces()?.count()?, bodies(&cut.bodies()?)?), (3, named(&[("Body1", 10.0)])));
    assert_eq!((steps(&root)?, steps(&part)?), (vec!["Extrude1".into()], vec!["Extrude1".into(), "Extrude2".into()]));

    // Out of its reach.
    let missed = block(&root, [1.0, 1.0, 4.0, 3.0], 2.0, CutFeatureOperation, Some(&[plate.clone()]))?;
    assert_eq!(missed.error_or_warning_message()?, "No target body!");
    assert!(missed.delete_me()? && cut.delete_me()?);
    assert_eq!((rounded(plate.volume()?), rounded(second.volume()?)), (12.0, 12.0));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// The root has no body, so only the named one says how far that is.
#[test]
fn a_cut_through_everything_reaches_the_named_body() -> Result<()> {
    let (_, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let tall = body(&part, PLATE, 30.0)?;
    let extrudes = root.features()?.extrude_features()?;
    let window = sketch(&root, &[[7.5, 2.0, 8.5, 3.0]])?.profiles()?.item(0)?;
    let input = extrudes.create_input(&window, CutFeatureOperation)?;
    input.set_all_extent(ExtentDirections::PositiveExtentDirection)?;
    input.set_participant_bodies(&[tall.clone()])?;
    extrudes.add(&input)?;
    assert_eq!(rounded(tall.volume()?), 150.0);
    Ok(())
}

/// What a build says about a body that it changed without a name.
fn reached(word: &str, names: &str) -> Report {
    let rule = format!("{word} without named bodies reaches {names} in another component");
    Report { assumed: vec![rule], ..Default::default() }
}

/// Assumed: Fusion's definitions say that all bodies take part which the feature intersects, and name no component.
#[test]
fn a_cut_without_names_reaches_what_is_seen_in_other_components() -> Result<()> {
    let (app, root) = empty()?;
    let occurrence = turned_part(&root)?;
    let part = occurrence.component()?;
    let (plate, second, hidden) = (body(&part, PLATE, 2.0)?, body(&part, PLATE, 2.0)?, body(&part, PLATE, 2.0)?);
    hidden.set_is_light_bulb_on(false)?;
    let base = body(&root, [3.0, 1.0, 9.0, 4.0], 2.0)?;
    let volumes =
        || [&base, &plate, &second, &hidden].iter().map(|b| Ok(rounded(b.volume()?))).collect::<Result<Vec<_>>>();

    // Beside the part, only the root has something in the way.
    block(&root, [3.0, 1.0, 4.0, 4.0], 2.0, CutFeatureOperation, None)?;
    assert_eq!((volumes()?, app.report()?), (vec![30.0, 12.0, 12.0, 12.0], Default::default()));

    // From y = 2 to 3 of the root, open to the side where x is 7: there y is 3 in the part.
    let cut = block(&root, [6.0, 2.0, 8.0, 3.0], 2.0, CutFeatureOperation, None)?;
    assert_eq!(volumes()?, [26.0, 10.0, 10.0, 12.0]);
    assert_eq!((holds(&plate, 2.5, 2.5)?, holds(&plate, 2.5, 1.5)?), (false, true));
    assert_eq!((cut.bodies()?.count()?, app.report()?), (3, reached("a cut", "'Body1', 'Body2'")));
    assert!(cut.delete_me()?);
    assert_eq!(volumes()?, [30.0, 12.0, 12.0, 12.0]);

    // A named body is the only one again, and nothing is seen of an occurrence that is switched off.
    block(&root, [6.0, 2.0, 8.0, 3.0], 2.0, CutFeatureOperation, Some(&[base.clone()]))?;
    occurrence.set_is_light_bulb_on(false)?;
    block(&root, [8.0, 2.0, 9.0, 3.0], 2.0, CutFeatureOperation, None)?;
    assert_eq!(volumes()?, [24.0, 12.0, 12.0, 12.0]);
    Ok(())
}

/// The root has no body, so only the one in the part says how far that is. From inside the part it works as well.
#[test]
fn a_cut_through_everything_reaches_other_components() -> Result<()> {
    let (app, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let tall = body(&part, PLATE, 30.0)?;
    let through = |from: &Component, window: [f64; 4]| {
        let extrudes = from.features()?.extrude_features()?;
        let input = extrudes.create_input(&sketch(from, &[window])?.profiles()?.item(0)?, CutFeatureOperation)?;
        input.set_all_extent(ExtentDirections::PositiveExtentDirection)?;
        extrudes.add(&input)
    };
    through(&root, [7.5, 2.0, 8.5, 3.0])?;
    assert_eq!((rounded(tall.volume()?), app.report()?), (150.0, reached("a cut", "'Body1'")));

    let post = body(&root, [0.0, 0.0, 2.0, 2.0], 40.0)?;
    // x = 0 to 1 and y = 0 to 2 of the root.
    through(&part, [0.0, 9.0, 2.0, 10.0])?;
    assert_eq!((rounded(post.volume()?), rounded(tall.volume()?)), (80.0, 150.0));
    Ok(())
}

/// All occurrences show the same body. It is cut through the one that is in the way; two in the way would each cut it
/// elsewhere.
#[test]
fn a_cut_without_names_in_a_body_that_is_seen_twice() -> Result<()> {
    let (app, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let plate = body(&part, PLATE, 2.0)?;
    app.change(|session| {
        let component = session.occurrence(session.component(session.root())?.occurrences[0])?.component;
        session.add_occurrence(session.root(), component, num::Matrix::IDENTITY)
    })?;
    block(&root, [6.0, 2.0, 8.0, 3.0], 2.0, CutFeatureOperation, None)?;
    assert_eq!((rounded(plate.volume()?), app.report()?), (10.0, reached("a cut", "'Body1'")));
    let error = block(&root, [2.0, 1.0, 9.0, 1.5], 2.0, CutFeatureOperation, None).unwrap_err();
    assert_eq!(error.fault, Fault::Missing);
    assert!(error.text.contains("a cut that reaches Body1 of another component in several places"), "{error}");

    // A cut that is made inside the part has two places as well.
    let base = body(&root, [0.0, 0.0, 1.0, 1.0], 2.0)?;
    block(&part, [3.0, 1.0, 4.0, 1.5], 2.0, CutFeatureOperation, None)?;
    assert_eq!((rounded(plate.volume()?), rounded(base.volume()?)), (9.0, 2.0));
    let error = block(&part, [0.0, 0.0, 1.0, 1.0], 2.0, CutFeatureOperation, None).unwrap_err();
    assert_eq!((error.fault, rounded(base.volume()?)), (Fault::Missing, 2.0));
    Ok(())
}

/// What it does not meet in other components takes no part, while its own component keeps nothing else.
#[test]
fn an_intersection_without_names_reaches_other_components() -> Result<()> {
    let (app, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let (plate, far) = (body(&part, PLATE, 2.0)?, body(&part, [20.0, 1.0, 21.0, 2.0], 2.0)?);
    block(&root, [7.0, 1.0, 9.0, 2.0], 2.0, IntersectFeatureOperation, None)?;
    assert_eq!((rounded(plate.volume()?), rounded(far.volume()?)), (4.0, 2.0));
    assert_eq!(app.report()?, reached("an intersection", "'Body1'"));
    Ok(())
}

/// A join takes what its own component has.
#[test]
fn a_join_without_names_stays_in_its_component() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&turned_part(&root)?.component()?, PLATE, 2.0)?;
    block(&root, [6.0, 2.0, 8.0, 3.0], 2.0, JoinFeatureOperation, None)?;
    assert_eq!((plate.volume()?, root.b_rep_bodies()?.count()?), (12.0, 1));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

#[test]
fn a_join_with_named_bodies_of_two_components() -> Result<()> {
    let (_, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let (plate, base) = (body(&part, PLATE, 2.0)?, body(&root, [3.0, 1.0, 5.0, 4.0], 2.0)?);
    // From one to the other. The first one that is named stays, and it stays in its component.
    let bar = [5.0, 2.0, 7.0, 3.0];
    let join = block(&root, bar, 2.0, JoinFeatureOperation, Some(&[plate.clone(), base.clone()]))?;
    assert_eq!((bodies(&part.b_rep_bodies()?)?, root.b_rep_bodies()?.count()?), (named(&[("Body1", 28.0)]), 0));
    assert!(plate.is_valid()? && !base.is_valid()?);
    // x = 4 and y = 2.5 of the root.
    assert!(holds(&plate, 2.5, 6.0)? && holds(&plate, 2.5, 4.0)? && !holds(&plate, 1.5, 4.0)?);
    assert_eq!(join.bodies()?.count()?, 1);

    // What touches none of them is a new body of the component with the feature.
    block(&root, [20.0, 0.0, 21.0, 1.0], 1.0, JoinFeatureOperation, Some(&[plate]))?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body2", 1.0)]));
    Ok(())
}

#[test]
fn an_intersection_with_a_named_body() -> Result<()> {
    let (_, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let plate = body(&part, PLATE, 2.0)?;
    let windows = sketch(&root, &[[7.0, 1.0, 9.0, 2.0], [8.0, 3.0, 9.0, 4.0]])?;
    let areas = all_of(&windows.profiles()?.all()?)?;
    extrude(&root, &areas, 2.0, IntersectFeatureOperation, Some(&[plate.clone()]))?;
    assert_eq!(bodies(&part.b_rep_bodies()?)?, named(&[("Body1", 4.0), ("Body1 (1)", 2.0)]));
    assert!(holds(&plate, 1.5, 2.5)? && !holds(&plate, 3.5, 1.5)?);
    Ok(())
}

/// Each occurrence shows the same body, so it has the slot in both. The place of the named one counts.
#[test]
fn the_occurrence_of_a_named_body_says_where_it_stands() -> Result<()> {
    let (app, root) = empty()?;
    let turned = turned_part(&root)?;
    let part = turned.component()?;
    let plate = body(&part, PLATE, 2.0)?;
    app.change(|session| {
        let component = session.occurrence(session.component(session.root())?.occurrences[0])?.component;
        session.add_occurrence(session.root(), component, num::Matrix::IDENTITY)
    })?;
    let turned = plate.create_for_assembly_context(&turned)?;
    let straight = plate.create_for_assembly_context(&root.occurrences()?.item(1)?)?;

    let slot = [2.0, 0.0, 3.0, 5.0];
    block(&root, slot, 2.0, CutFeatureOperation, Some(&[straight.clone()]))?;
    assert_eq!(bodies(&part.b_rep_bodies()?)?, named(&[("Body1", 4.0), ("Body1 (1)", 4.0)]));
    let text = |bodies: &[BRepBody]| block(&root, slot, 2.0, CutFeatureOperation, Some(bodies)).unwrap_err().text;
    assert!(text(&[plate]).contains("has several places"));
    assert!(text(&[straight, turned]).contains("a feature that reaches one body in two places"));
    Ok(())
}

/// The corners of a box and of its lid, rounded with the features of the lid.
#[test]
fn a_fillet_and_a_chamfer_at_edges_of_another_component() -> Result<()> {
    let (_, root) = empty()?;
    let (part, lid) = (turned_part(&root)?.component()?, root.occurrences()?.add_new_component(&Matrix3D::create()?)?);
    let (plate, lid) = (body(&part, PLATE, 2.0)?, lid.component()?);
    let round = fillet(&lid, &[upright(&plate, 1.0, 1.0)?], 0.5, true)?;
    assert_eq!(rounded(plate.volume()?), rounded(12.0 - 2.0 * corner(0.5)));
    assert_eq!((round.faces()?.count()?, bodies(&round.bodies()?)?.len()), (1, 1));
    let flat = chamfer(&lid, &[upright(&plate, 4.0, 3.0)?], 0.4, 0.4)?;
    assert_eq!(rounded(plate.volume()?), rounded(12.0 - 2.0 * corner(0.5) - 0.16));
    assert_eq!(flat.faces()?.count()?, 1);
    assert_eq!((steps(&lid)?.len(), steps(&part)?.len()), (2, 1));
    assert_eq!((lid.b_rep_bodies()?.count()?, part.b_rep_bodies()?.count()?), (0, 1));
    Ok(())
}

#[test]
fn a_combine_with_a_target_of_another_component() -> Result<()> {
    let (_, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let (plate, tool) = (body(&part, PLATE, 2.0)?, body(&root, [6.0, 2.0, 8.0, 3.0], 2.0)?);
    let combines = root.features()?.combine_features()?;
    let input = combines.create_input(&plate, &all_of(&[tool.clone()])?)?;
    input.set_operation(CutFeatureOperation)?;
    let cut = combines.add(&input)?;
    assert_eq!(bodies(&part.b_rep_bodies()?)?, named(&[("Body1", 10.0)]));
    assert_eq!((holds(&plate, 2.5, 2.5)?, holds(&plate, 2.5, 1.5)?, tool.is_valid()?), (false, true, false));
    assert_eq!(cut.faces()?.count()?, 3);
    Ok(())
}
