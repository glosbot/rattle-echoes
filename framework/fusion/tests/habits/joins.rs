// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a join leaves behind, and new bodies.

use super::*;

#[test]
fn a_join_keeps_the_body_that_it_touches() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
    plate.set_name("plate")?;
    // It shares only a wall with the plate.
    let joined = block(&root, [4.0, 1.0, 6.0, 2.0], 1.0, JoinFeatureOperation, None)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("plate", 18.0)]));
    assert_eq!((joined.bodies()?.item(0)?, plate.faces()?.count()?), (plate, 10));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// Assumed.
#[test]
fn a_join_that_touches_nothing_leaves_two_bodies() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
    let joined = block(&root, [5.0, 1.0, 6.0, 2.0], 1.0, JoinFeatureOperation, Some(&[plate.clone()]))?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 16.0), ("Body2", 1.0)]));
    assert_eq!(bodies(&joined.bodies()?)?, named(&[("Body2", 1.0)]));
    assert!(is_healthy(&joined)?);

    // Two edges that lie on each other are no contact either.
    block(&root, [4.0, 4.0, 5.0, 5.0], 1.0, JoinFeatureOperation, Some(&[plate]))?;
    assert_eq!(root.b_rep_bodies()?.count()?, 3);
    Ok(())
}

fn join(root: &Component, target: &BRepBody, tools: &[&BRepBody]) -> Result<CombineFeature> {
    let combines = root.features()?.combine_features()?;
    let tools: Vec<BRepBody> = tools.iter().map(|tool| (*tool).clone()).collect();
    let input = combines.create_input(target, &all_of(&tools)?)?;
    input.set_operation(JoinFeatureOperation)?;
    combines.add(&input)
}

/// The names were seen in Fusion. That the second piece is still the body that was the tool, with its token, is assumed: a
/// model that asks the tool afterwards may do something else there. So the build says it, with the names.
#[test]
fn a_tool_that_touches_nothing_stays_the_same_body() -> Result<()> {
    let (app, root) = empty()?;
    let (plate, pin) = (body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?, body(&root, [5.0, 1.0, 6.0, 2.0], 1.0)?);
    plate.set_name("plate")?;
    pin.set_name("pin")?;
    let token = pin.entity_token()?;
    let combine = join(&root, &plate, &[&pin])?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("plate", 16.0), ("plate (1)", 1.0)]));
    assert_eq!(bodies(&combine.bodies()?)?, named(&[("plate", 16.0), ("plate (1)", 1.0)]));
    assert_eq!((pin.is_valid()?, pin.name()?, pin.entity_token()?), (true, "plate (1)".to_string(), token));
    let said = "after a join of 'plate' that leaves 2 bodies apart 'pin' stays valid as 'plate (1)'";
    assert_eq!(app.report()?.assumed, [said]);
    // Without the step everything is as it was, but for the name, which belongs to no step.
    combine.delete_me()?;
    let left: Vec<f64> = bodies(&root.b_rep_bodies()?)?.into_iter().map(|(_, volume)| volume).collect();
    assert_eq!(left, [16.0, 1.0]);
    Ok(())
}

/// Two tools that touch each other become one body, which is the first of them. The largest piece belongs to the target
/// also when it was a tool: then nothing is left that the tool could be.
#[test]
fn a_join_without_contact_keeps_one_tool_for_each_piece() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
    let (left, right) = (body(&root, [5.0, 0.0, 6.0, 1.0], 1.0)?, body(&root, [6.0, 0.0, 7.0, 1.0], 1.0)?);
    let far = body(&root, [9.0, 0.0, 10.0, 1.0], 1.0)?;
    for (body, name) in [(&plate, "plate"), (&left, "left"), (&right, "right"), (&far, "far")] {
        body.set_name(name)?;
    }
    join(&root, &plate, &[&right, &left, &far])?;
    let after = named(&[("plate", 16.0), ("plate (1)", 2.0), ("plate (2)", 1.0)]);
    let mut there = bodies(&root.b_rep_bodies()?)?;
    there.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(there, after);
    assert_eq!([&left, &right, &far].map(|body| body.is_valid().unwrap()), [false, true, true]);
    assert_eq!(app.report()?.assumed.len(), 1);

    let (_, root) = empty()?;
    let (small, large) = (body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?, body(&root, [2.0, 0.0, 6.0, 4.0], 1.0)?);
    small.set_name("small")?;
    join(&root, &small, &[&large])?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("small", 16.0), ("small (1)", 1.0)]));
    assert!(small.is_valid()? && !large.is_valid()?);
    Ok(())
}

/// The first body lives on, with its name; the names of the others are gone. Fusion was
/// seen to give such a body a new name, but not when.
#[test]
fn a_join_that_links_bodies_makes_them_one() -> Result<()> {
    let (_, root) = empty()?;
    let first = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let (second, far) = (body(&root, [2.0, 0.0, 4.0, 1.0], 1.0)?, body(&root, [8.0, 0.0, 9.0, 1.0], 1.0)?);
    for (body, name) in [(&first, "left"), (&second, "right"), (&far, "far")] {
        body.set_name(name)?;
    }
    block(&root, [1.0, 0.0, 2.0, 1.0], 1.0, JoinFeatureOperation, None)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("left", 4.0), ("far", 1.0)]));
    assert!(first.is_valid()? && !second.is_valid()?);
    Ok(())
}

/// Some tools touch the body, one touches only another tool, and one touches nothing.
#[test]
fn a_join_with_several_tools() -> Result<()> {
    let (_, root) = empty()?;
    body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let tools = [[0.0, 1.0, 1.0, 2.0], [2.0, 1.0, 3.0, 2.0], [3.0, 1.5, 4.0, 1.8], [8.0, 0.0, 9.0, 1.0]];
    let profiles = all_of(&sketch(&root, &tools)?.profiles()?.all()?)?;
    let joined = extrude(&root, &profiles, 1.0, JoinFeatureOperation, None)?;
    let expected = named(&[("Body1", 6.3), ("Body2", 1.0)]);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, expected);
    assert_eq!(bodies(&joined.bodies()?)?, expected);
    Ok(())
}

#[test]
fn walls_in_line_become_one_face() -> Result<()> {
    let (_, root) = empty()?;
    let profiles = all_of(&sketch(&root, &[[0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 4.0, 1.0]])?.profiles()?.all()?)?;
    let made = extrude(&root, &profiles, 2.0, NewBodyFeatureOperation, None)?;
    assert_eq!(made.bodies()?.item(0)?.faces()?.count()?, 6);
    Ok(())
}

/// Areas that share a border give one body, others give one each.
#[test]
fn new_bodies_from_several_areas() -> Result<()> {
    let (_, root) = empty()?;
    let areas = [[0.0, 0.0, 1.0, 1.0], [5.0, 0.0, 7.0, 1.0], [1.0, 0.0, 4.0, 1.0]];
    let profiles = all_of(&sketch(&root, &areas)?.profiles()?.all()?)?;
    let made = extrude(&root, &profiles, 2.0, NewBodyFeatureOperation, None)?;
    assert_eq!(bodies(&made.bodies()?)?, named(&[("Body1", 8.0), ("Body2", 4.0)]));
    // Bodies in the same place are left alone.
    assert_eq!(body(&root, areas[1], 2.0)?.name()?, "Body3");
    assert_eq!(root.b_rep_bodies()?.count()?, 3);
    Ok(())
}
