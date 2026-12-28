// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What stands in Fusion's browser and beside it: names, light bulbs, attributes, parameters, the timeline.

use super::moves::{moved, shift};
use super::*;

fn is_near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} is not {b}");
}

#[test]
fn a_hidden_sketch_still_has_areas() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = sketch(&root, &[[0.0, 0.0, 1.0, 1.0]])?;
    assert_eq!((sketch.is_visible()?, sketch.is_compute_deferred()?), (true, false));
    sketch.set_is_visible(false)?;
    sketch.set_is_compute_deferred(true)?;
    assert_eq!((sketch.is_visible()?, sketch.is_compute_deferred()?), (false, true));
    assert_eq!(sketch.profiles()?.count()?, 1);
    Ok(())
}

/// The bulb of a body is its own; it is seen when the folder and the occurrences around it are switched on as well.
#[test]
fn light_bulbs() -> Result<()> {
    let (_, root) = empty()?;
    let case = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let block = body(&case.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let seen = case.b_rep_bodies()?.item(0)?;
    case.set_is_light_bulb_on(false)?;
    assert_eq!((seen.is_light_bulb_on()?, seen.is_visible()?, block.is_visible()?), (true, false, true));
    case.set_is_light_bulb_on(true)?;
    block.set_is_light_bulb_on(false)?;
    assert_eq!((seen.is_light_bulb_on()?, seen.is_visible()?), (false, false));
    Ok(())
}

#[test]
fn attributes() -> Result<()> {
    let (_, root) = empty()?;
    let attributes = root.attributes()?;
    let first = attributes.add("notes", "owner", "one")?.expect("a text is kept");
    // A second one of the same name replaces the text.
    attributes.add("notes", "owner", "two")?;
    assert_eq!((attributes.count()?, first.value()?), (1, "two".to_string()));
    first.set_value("three")?;
    let found = attributes.item_by_name("notes", "owner")?.expect("it is there");
    assert_eq!((found.group_name()?, found.name()?, found.value()?), ("notes".into(), "owner".into(), "three".into()));
    assert_eq!(attributes.item_by_name("notes", "nobody")?, None);
    assert_eq!(attributes.add("notes", "nothing", "")?, None);
    assert_eq!(attributes.count()?, 1);
    Ok(())
}

/// A program can mark every step that it has made.
#[test]
fn every_step_has_attributes() -> Result<()> {
    let (_, root) = empty()?;
    let case = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let inside = case.component()?;
    let sketch = sketch(&inside, &[[0.0, 0.0, 1.0, 1.0]])?;
    let block = extrude(&inside, &sketch.profiles()?.item(0)?, 1.0, NewBodyFeatureOperation, None)?;
    let input = inside.construction_planes()?.create_input(None)?;
    input.set_by_offset(&inside.x_y_construction_plane()?, &ValueInput::create_by_real(1.0)?)?;
    let plane = inside.construction_planes()?.add(&input)?;
    let all = [case.attributes()?, sketch.attributes()?, block.attributes()?, plane.attributes()?];
    for (at, attributes) in all.iter().enumerate() {
        attributes.add("notes", "step", &at.to_string())?;
    }
    for (at, attributes) in all.iter().enumerate() {
        let found = attributes.item_by_name("notes", "step")?.expect("it was written");
        assert_eq!((attributes.count()?, found.value()?), (1, at.to_string()));
    }
    Ok(())
}

#[test]
fn a_joint_has_attributes() -> Result<()> {
    let (_, root) = empty()?;
    let part = || -> Result<Occurrence> {
        let part = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
        body(&part.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?;
        Ok(part)
    };
    let joints = root.as_built_joints()?;
    let joint = joints.add(&joints.create_input(&part()?, &part()?, None)?)?;
    joint.attributes()?.add("notes", "owner", "case")?;
    let found = joints.item(0)?.attributes()?.item_by_name("notes", "owner")?.expect("it was written");
    assert_eq!((found.value()?, joint.attributes()?.count()?), ("case".to_string(), 1));
    Ok(())
}

/// What is written on a face stays there while its body only moves, and is seen through an occurrence as well. After any
/// other change nobody follows the faces, so an empty answer would be a guess.
#[test]
fn a_face_has_attributes() -> Result<()> {
    let (_, root) = empty()?;
    let case = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let inside = case.component()?;
    let cube = body(&inside, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let written = |face: &BRepFace| -> Result<Option<String>> {
        face.attributes()?.item_by_name("notes", "side")?.map(|found| found.value()).transpose()
    };
    let face = cube.faces()?.item(2)?;
    let note = face.attributes()?.add("notes", "side", "left")?.expect("a text is kept");
    assert_eq!((written(&face)?, written(&cube.faces()?.item(1)?)?), (Some("left".into()), None));
    assert_eq!((cube.attributes()?.count()?, cube.faces()?.item(1)?.attributes()?.count()?), (0, 0));
    let seen = case.b_rep_bodies()?.item(0)?.faces()?.item(2)?;
    assert_eq!(
        (written(&seen)?, seen.native_object()?, face.native_object()?),
        (Some("left".into()), Some(face), None)
    );

    moved(&inside, &all_of(&[cube.clone()])?, &shift(3.0, 0.0, 0.0)?)?;
    assert_eq!((written(&cube.faces()?.item(2)?)?, written(&cube.faces()?.item(1)?)?), (Some("left".into()), None));
    assert!(!note.is_valid()? && note.value().is_err());
    let cube = cube.move_to_component(&root)?;
    assert_eq!((written(&cube.faces()?.item(2)?)?, written(&cube.faces()?.item(1)?)?), (Some("left".into()), None));

    block(&root, [3.0, 0.0, 3.5, 0.5], 1.0, CutFeatureOperation, None)?;
    let changed = cube.faces()?.item(0)?;
    assert_eq!(written(&changed).unwrap_err().fault, Fault::Missing);
    assert_eq!(changed.attributes()?.count().unwrap_err().fault, Fault::Missing);
    changed.attributes()?.add("notes", "side", "new")?;
    assert_eq!(written(&changed)?, Some("new".into()));
    Ok(())
}

/// `fusionUnitsManager` is the same one as `unitsManager`, and `defaultLengthUnits` follows what is set there.
#[test]
fn the_units_of_a_design() -> Result<()> {
    let (_, root) = empty()?;
    let design = root.parent_design()?;
    let units = design.fusion_units_manager()?;
    assert_eq!(
        (units.distance_display_units()?, units.object_type()?),
        (DistanceUnits::MillimeterDistanceUnits, "adsk::fusion::FusionUnitsManager".into())
    );
    units.set_distance_display_units(DistanceUnits::InchDistanceUnits)?;
    assert_eq!(
        (design.units_manager()?.default_length_units()?, units.default_length_units()?),
        ("in".into(), "in".into())
    );
    Ok(())
}

#[test]
fn parameters_follow_each_other() -> Result<()> {
    let (_, root) = empty()?;
    let parameters = root.parent_design()?.user_parameters()?;
    let rim = parameters.add("rim", &ValueInput::create_by_string("1.2 mm")?, "mm", "the rim")?;
    let opening = parameters.add("opening", &ValueInput::create_by_string("142.0 mm - 2 * rim")?, "mm", "")?;
    is_near(opening.value()?, 13.96);
    rim.set_expression("2 mm")?;
    is_near(opening.value()?, 13.8);
    assert_eq!((opening.expression()?, rim.comment()?), ("142.0 mm - 2 * rim".into(), "the rim".into()));
    let block = {
        let profile = sketch(&root, &[[0.0, 0.0, 1.0, 1.0]])?.profiles()?.item(0)?;
        let input = root.features()?.extrude_features()?.create_input(&profile, NewBodyFeatureOperation)?;
        input.set_distance_extent(false, &ValueInput::create_by_string("rim")?)?;
        root.features()?.extrude_features()?.add(&input)?.bodies()?.item(0)?
    };
    is_near(block.volume()?, 0.2);
    assert!(parameters.item_by_name("nobody")?.is_none());
    Ok(())
}

/// Lengths come in centimetres and angles in radians, whatever unit the words have. Without `units` a number is meant in
/// the unit of the design, and that is the only case in which the report hears of it.
#[test]
fn what_a_formula_is_worth() -> Result<()> {
    let (app, root) = empty()?;
    let design = root.parent_design()?;
    design.user_parameters()?.add("wall", &ValueInput::create_by_string("2 mm")?, "mm", "")?;
    let units = design.units_manager()?;
    is_near(units.evaluate_expression("3 * wall + 1 in", Some("mm"))?, 0.6 + 2.54);
    is_near(units.evaluate_expression("wall + 4", Some("mm"))?, 0.6);
    is_near(units.evaluate_expression("wall + 4", Some("in"))?, 0.2 + 4.0 * 2.54);
    is_near(units.evaluate_expression("90", Some("deg"))?, std::f64::consts::FRAC_PI_2);
    assert!(units.evaluate_expression("wall + roof", Some("mm")).is_err());
    assert!(units.evaluate_expression("wall", Some("a unit that is none")).is_err());
    for (unit, four) in [("mm", 0.4), ("in", 4.0 * 2.54)] {
        app.change(|session| {
            session.length_unit = design::Unit::named(unit)?;
            session.unit_from = design::UnitFrom::Nobody;
            Ok(())
        })?;
        let before = app.report()?.assumed.len();
        is_near(units.evaluate_expression("wall + 1 in", None)?, 0.2 + 2.54);
        assert_eq!(app.report()?.assumed.len(), before);
        is_near(units.evaluate_expression("wall + 4", None)?, 0.2 + four);
        assert_eq!(app.report()?.assumed.len(), before + 1);
    }
    Ok(())
}

/// How a program empties a design that it wants to build again.
#[test]
fn a_design_is_emptied_and_built_again() -> Result<()> {
    let (app, root) = empty()?;
    let design = root.parent_design()?;
    let timeline = design.timeline()?;
    root.attributes()?.add("owner", "token", "mine")?;
    let build = || -> Result<BRepBody> {
        let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
        block(&root, [0.0, 0.0, 1.0, 1.0], 1.0, CutFeatureOperation, None)?;
        let case = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
        body(&case.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?;
        Ok(plate)
    };
    let left = || -> Result<[usize; 4]> {
        assert_eq!(root.canvases()?.count()?, 0);
        let (occurrences, sketches) = (root.occurrences()?.count()?, root.sketches()?.count()?);
        Ok([occurrences, root.b_rep_bodies()?.count()?, sketches, timeline.count()?])
    };
    let plate = build()?;
    assert_eq!((left()?, timeline.marker_position()?), ([1, 1, 2, 7], 7));

    assert!(timeline.move_to_beginning()?);
    assert_eq!((left()?, timeline.marker_position()?), ([0, 0, 0, 7], 0));
    assert!(timeline.delete_all_after_marker()?);
    assert_eq!((left()?, timeline.marker_position()?), ([0; 4], 0));
    assert!(!plate.is_valid()?);
    let token = root.attributes()?.item_by_name("owner", "token")?.expect("the root keeps what is written on it");
    assert_eq!(token.value()?, "mine");

    let plate = build()?;
    assert_eq!((left()?, plate.volume()?), ([1, 1, 2, 7], 3.0));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// The kind of a new document is left open: it calls itself a part and takes components.
#[test]
fn a_new_document_takes_components() -> Result<()> {
    let (app, root) = empty()?;
    let design = root.parent_design()?;
    assert_eq!(design.design_intent()?, DesignIntentTypes::PartDesignIntentType);
    root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    // It is too late to become a part now, but not to become an assembly.
    let error = design.set_design_intent(DesignIntentTypes::PartDesignIntentType).unwrap_err();
    assert_eq!((error.fault, root.occurrences()?.count()?), (Fault::Refused, 1));
    design.set_design_intent(DesignIntentTypes::AssemblyDesignIntentType)?;
    assert_eq!(design.design_intent()?, DesignIntentTypes::AssemblyDesignIntentType);
    assert!(app.report()?.assumed.is_empty());
    Ok(())
}

/// Whoever asks for a part gets what Fusion does with one. The words are from its logs.
#[test]
fn a_part_holds_one_component() -> Result<()> {
    let (_, root) = empty()?;
    let design = root.parent_design()?;
    design.set_design_intent(DesignIntentTypes::PartDesignIntentType)?;
    let error = root.occurrences()?.add_new_component(&Matrix3D::create()?).unwrap_err();
    let words = "3 : Failed to create component: Part Design documents can only contain one component, please add this \
                 Part to an Assembly to add multiple components.";
    assert_eq!((error.fault, error.text.as_str(), root.occurrences()?.count()?), (Fault::Refused, words, 0));

    // It still has bodies, sketches and steps. With a body in it, it becomes a hybrid instead of an assembly.
    body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    design.set_design_intent(DesignIntentTypes::AssemblyDesignIntentType)?;
    assert_eq!(design.design_intent()?, DesignIntentTypes::HybridDesignIntentType);
    root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    Ok(())
}

/// How a program keeps the place of a part that it has moved.
#[test]
fn a_snapshot_keeps_a_moved_occurrence() -> Result<()> {
    let (app, root) = empty()?;
    let design = root.parent_design()?;
    let (timeline, snapshots) = (design.timeline()?, design.snapshots()?);
    let part = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    body(&part.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    assert!(!snapshots.has_pending_snapshot()?);
    assert_eq!(snapshots.add().unwrap_err().fault, Fault::Refused);

    let count = timeline.count()?;
    let place = Matrix3D::create()?;
    place.set_translation(&Vector3D::create(2.5, 0.0, 0.0)?)?;
    part.set_transform2(&place)?;
    assert!(snapshots.has_pending_snapshot()?);
    assert!(snapshots.add()?.is_valid()?);
    assert_eq!((snapshots.has_pending_snapshot()?, timeline.count()?), (false, count + 1));
    app.change(|session| session.move_marker(count as usize))?;
    assert_eq!(part.transform2()?.translation()?.x()?, 0.0);
    app.change(|session| session.move_marker(count as usize + 1))?;
    assert_eq!(part.transform2()?.translation()?.x()?, 2.5);
    Ok(())
}

/// Seen in Fusion with parts that were moved one after the other, each when it was done: the first ones were back at
/// their old place in the end.
#[test]
fn the_next_feature_undoes_a_move_that_no_snapshot_keeps() -> Result<()> {
    let (app, root) = empty()?;
    let design = root.parent_design()?;
    let moved = |part: &Occurrence| part.transform2()?.translation()?.x();
    let place = Matrix3D::create()?;
    place.set_translation(&Vector3D::create(2.5, 0.0, 0.0)?)?;
    let [first, second] = [(), ()].map(|()| root.occurrences()?.add_new_component(&Matrix3D::create()?));
    let (first, second) = (first?, second?);
    first.set_transform2(&place)?;
    body(&second.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    second.set_transform2(&place)?;
    assert_eq!((moved(&first)?, moved(&second)?), (0.0, 2.5));
    let told = app.report()?.assumed;
    assert!(told.iter().any(|line| line.contains("without a snapshot")), "{told:?}");

    design.snapshots()?.add()?;
    first.set_transform2(&place)?;
    design.compute_all()?;
    assert_eq!((moved(&first)?, moved(&second)?), (0.0, 2.5));
    Ok(())
}

/// Nothing here makes a body of triangles, so there are none.
#[test]
fn there_are_no_mesh_bodies() -> Result<()> {
    let (_, root) = empty()?;
    body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let meshes = root.mesh_bodies()?;
    assert_eq!(meshes.count()?, 0);
    assert!(meshes.at(0)?.is_none() && meshes.item(0).is_err());
    Ok(())
}

/// A step still works in a direct design, but its result is only seen on the bodies.
#[test]
fn a_direct_design_has_no_history() -> Result<()> {
    let (_, root) = empty()?;
    let design = root.parent_design()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    design.set_design_type(DesignTypes::DirectDesignType)?;
    assert_eq!(design.design_type()?, DesignTypes::DirectDesignType);
    assert_eq!((design.timeline()?.count()?, root.features()?.extrude_features()?.count()?), (0, 0));
    assert_eq!((plate.volume()?, root.sketches()?.count()?), (4.0, 1));

    let step = block(&root, [0.0, 0.0, 1.0, 1.0], 1.0, CutFeatureOperation, None)?;
    assert_eq!((plate.volume()?, step.is_valid()?), (3.0, false));
    let other = root.features()?.extrude_features()?;
    let input =
        other.create_input(&sketch(&root, &[[3.0, 0.0, 6.0, 1.0]])?.profiles()?.item(0)?, NewBodyFeatureOperation)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(1.0)?)?;
    other.add(&input)?;
    let combines = root.features()?.combine_features()?;
    let input = combines.create_input(&plate, &all_of(&[root.b_rep_bodies()?.item(1)?])?)?;
    input.set_operation(JoinFeatureOperation)?;
    combines.add(&input)?;
    assert_eq!((root.b_rep_bodies()?.count()?, plate.volume()?, design.timeline()?.count()?), (1, 5.0, 0));

    block(&root, [8.0, 0.0, 9.0, 1.0], 1.0, NewBodyFeatureOperation, None)?;
    let far = root.b_rep_bodies()?.item(1)?;
    combines.add(&combines.create_input(&plate, &all_of(&[far.clone()])?)?)?;
    assert_eq!((root.b_rep_bodies()?.count()?, plate.volume()?, far.volume()?), (2, 5.0, 1.0));
    Ok(())
}

/// Two sketches, two features: groups, names and what a token finds.
#[test]
fn the_timeline() -> Result<()> {
    let (_, root) = empty()?;
    let design = root.parent_design()?;
    let timeline = design.timeline()?;
    let first = block(&root, [0.0, 0.0, 1.0, 1.0], 1.0, NewBodyFeatureOperation, None)?;
    block(&root, [2.0, 0.0, 3.0, 1.0], 1.0, NewBodyFeatureOperation, None)?;
    assert_eq!((timeline.count()?, timeline.marker_position()?), (4, 4));
    let step = timeline.item(1)?;
    assert_eq!((step.name()?, step.index()?), ("Extrude1".to_string(), 1));
    assert_eq!(step.entity()?, first.base().clone());
    step.set_name("Plate")?;
    assert_eq!(first.name()?, "Plate");

    let groups = timeline.timeline_groups()?;
    let group = groups.add(0, 1)?;
    group.set_name("Case")?;
    group.set_is_collapsed(true)?;
    assert_eq!((group.count()?, group.is_collapsed()?, groups.count()?), (2, true, 1));
    let around = step.parent_group()?.expect("the step is in the group");
    assert_eq!((around.name()?, timeline.item(2)?.parent_group()?), ("Case".to_string(), None));
    assert_eq!(groups.add(-1, 1).unwrap_err().fault, Fault::Refused);

    let block = first.bodies()?.item(0)?;
    assert_eq!(design.find_entity_by_token(&block.entity_token()?)?, vec![block.base().clone()]);
    Ok(())
}
