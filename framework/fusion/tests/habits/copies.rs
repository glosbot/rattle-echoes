// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that are copied.

use super::*;

#[test]
fn a_copy_is_a_new_body_in_the_same_place() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [1.0, 0.0, 5.0, 1.0], 1.0)?;
    plate.set_name("lid")?;
    let paste = root.features()?.copy_paste_bodies()?;
    let made = paste.add(&plate)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("lid", 4.0), ("Body2", 4.0)]));
    assert_eq!(bodies(&made.bodies()?)?, named(&[("Body2", 4.0)]));
    assert_eq!(made.name()?, "CopyPasteBodies1");
    let copy = made.bodies()?.item(0)?;
    assert_eq!(xyz(&copy.bounding_box()?.min_point()?)?, [1.0, 0.0, 0.0]);
    // From here on they are two.
    block(&root, [1.0, 0.0, 2.0, 1.0], 1.0, CutFeatureOperation, Some(std::slice::from_ref(&copy)))?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("lid", 4.0), ("Body2", 3.0)]));

    paste.add(&all_of(&[plate, copy])?)?;
    assert_eq!(root.b_rep_bodies()?.count()?, 4);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

#[test]
fn a_copy_from_another_component_stays_where_it_was() -> Result<()> {
    let (_, root) = empty()?;
    let matrix = Matrix3D::create()?;
    matrix.set_translation(&Vector3D::create(3.0, 0.0, 0.0)?)?;
    let case = root.occurrences()?.add_new_component(&matrix)?;
    let inner = body(&case.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let seen = case.b_rep_bodies()?.item(0)?;
    for source in [inner, seen] {
        let copy = root.features()?.copy_paste_bodies()?.add(&source)?.bodies()?.item(0)?;
        assert_eq!(xyz(&copy.bounding_box()?.min_point()?)?, [3.0, 0.0, 0.0]);
    }
    Ok(())
}

#[test]
fn only_bodies_are_copied() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let paste = root.features()?.copy_paste_bodies()?;
    assert_eq!(paste.add(&plate.faces()?.item(0)?).unwrap_err().fault, Fault::Argument);
    assert_eq!((root.b_rep_bodies()?.count()?, root.features()?.count()?), (1, 1));
    Ok(())
}

/// Models move the halves of a layer each into an occurrence of its own, and then ask the old references for their names.
#[test]
fn a_body_that_moves_to_another_component() -> Result<()> {
    let (_, root) = empty()?;
    let matrix = Matrix3D::create()?;
    matrix.set_translation(&Vector3D::create(3.0, 0.0, 0.0)?)?;
    let layer = root.occurrences()?.add_new_component(&matrix)?;
    let (left, right) =
        (body(&layer.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?, body(&layer.component()?, [1.0, 0.0, 3.0, 1.0], 1.0)?);
    left.set_name("left")?;
    left.set_is_light_bulb_on(false)?;
    left.attributes()?.add("part", "side", "a")?;
    let own = layer.component()?.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let moved = left.move_to_component(&own)?;

    assert_eq!(bodies(&layer.component()?.b_rep_bodies()?)?, named(&[("Body2", 2.0)]));
    assert_eq!(bodies(&own.component()?.b_rep_bodies()?)?, named(&[("left", 1.0)]));
    assert_eq!((left.is_valid()?, left.name()?, moved.is_valid()?), (false, "left".to_string(), true));
    assert!(left.volume().is_err());
    assert!(!moved.is_light_bulb_on()?);
    assert_eq!(
        moved.attributes()?.item_by_name("part", "side")?.map(|a| a.value()).transpose()?,
        Some("a".to_string())
    );

    // Out of the layer, which stands 3 cm further right, into the design itself: it stays where it is seen.
    let seen = right.create_for_assembly_context(&layer)?;
    let out = seen.move_to_component(&root)?;
    assert_eq!(xyz(&out.bounding_box()?.min_point()?)?, [4.0, 0.0, 0.0]);
    assert_eq!(layer.component()?.b_rep_bodies()?.count()?, 0);
    assert_eq!(out.move_to_component(&root).unwrap_err().fault, Fault::Refused);
    Ok(())
}
