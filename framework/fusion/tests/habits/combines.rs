// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that are joined, cut and intersected with each other.

use super::*;

pub(super) fn combine(
    root: &Component,
    target: &BRepBody,
    tools: &[BRepBody],
    operation: FeatureOperations,
    keep: bool,
) -> Result<CombineFeature> {
    let combines = root.features()?.combine_features()?;
    let input = combines.create_input(target, &all_of(tools)?)?;
    input.set_operation(operation)?;
    input.set_is_keep_tool_bodies(keep)?;
    combines.add(&input)
}

#[test]
fn a_join_takes_the_tools_into_the_target() -> Result<()> {
    let (app, root) = empty()?;
    let small = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    small.set_name("lid")?;
    let large = body(&root, [1.0, 0.0, 4.0, 1.0], 1.0)?;
    let made = combine(&root, &small, &[large.clone()], JoinFeatureOperation, false)?;
    // The target keeps its name, though the tool is larger.
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("lid", 4.0)]));
    assert_eq!(bodies(&made.bodies()?)?, named(&[("lid", 4.0)]));
    assert_eq!(small.faces()?.count()?, 6);
    assert!(small.is_valid()? && !large.is_valid()? && is_healthy(&made)?);
    assert_eq!(made.name()?, "Combine1");
    let design = root.parent_design()?;
    let timeline = design.timeline()?;
    assert!(timeline.item(timeline.count()? - 1)?.entity()? == *made.base());
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

#[test]
fn tools_can_be_kept() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
    let pin = body(&root, [1.0, 1.0, 2.0, 2.0], 3.0)?;
    let made = combine(&root, &plate, &[pin], CutFeatureOperation, true)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 15.0), ("Body2", 3.0)]));
    // The four walls of the hole.
    assert_eq!(made.faces()?.count()?, 4);
    Ok(())
}

#[test]
fn a_cut_through_the_target_leaves_pieces() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 6.0, 1.0], 1.0)?;
    let slot = body(&root, [2.0, -1.0, 3.0, 2.0], 1.0)?;
    // The name of a tool that is used up is free for a piece.
    slot.set_name("Body1 (1)")?;
    let made = combine(&root, &plate, &[slot], CutFeatureOperation, false)?;
    assert_eq!(bodies(&made.bodies()?)?, named(&[("Body1", 3.0), ("Body1 (1)", 2.0)]));
    assert_eq!(root.b_rep_bodies()?.count()?, 2);
    Ok(())
}

#[test]
fn an_intersection_takes_all_tools_together() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let left = body(&root, [0.0, 0.0, 1.5, 1.0], 1.0)?;
    let right = body(&root, [1.5, 0.0, 3.0, 1.0], 1.0)?;
    combine(&root, &plate, &[left, right], IntersectFeatureOperation, false)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 3.0)]));

    let far = body(&root, [9.0, 0.0, 10.0, 1.0], 1.0)?;
    let nothing = combine(&root, &plate, &[far], IntersectFeatureOperation, false)?;
    assert_eq!((nothing.bodies()?.count()?, root.b_rep_bodies()?.count()?), (0, 0));
    Ok(())
}

/// Assumed: nobody has compared these two with Fusion yet.
#[test]
fn bodies_that_do_not_touch() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let far = body(&root, [5.0, 0.0, 7.0, 1.0], 1.0)?;
    let missed = combine(&root, &plate, &[far.clone()], CutFeatureOperation, true)?;
    assert_eq!(bodies(&missed.bodies()?)?, named(&[("Body1", 1.0)]));
    assert!(is_healthy(&missed)?);

    let apart = combine(&root, &plate, &[far], JoinFeatureOperation, false)?;
    assert_eq!(bodies(&apart.bodies()?)?, named(&[("Body1", 2.0), ("Body1 (1)", 1.0)]));
    Ok(())
}

/// Equal pieces are called in the order of the tools, wherever they stand.
#[test]
fn equal_tools_that_do_not_touch() -> Result<()> {
    for places in [[3.1, 7.3, 11.7], [11.7, 3.1, 7.3], [7.3, 11.7, 3.1]] {
        let (_, root) = empty()?;
        let plate = body(&root, [0.0, 0.0, 2.0, 1.0], 1.0)?;
        let pins = places.map(|x| body(&root, [x, 0.1, x + 0.7, 0.9], 0.3));
        let pins = pins.into_iter().collect::<Result<Vec<_>>>()?;
        let made = combine(&root, &plate, &pins, JoinFeatureOperation, false)?;
        let left = |body: &BRepBody| Ok((body.name()?, (body.bounding_box()?.min_point()?.x()? * 1e6).round() / 1e6));
        let found = made.bodies()?.all()?.iter().map(left).collect::<Result<Vec<_>>>()?;
        let names = ["Body1", "Body1 (1)", "Body1 (2)", "Body1 (3)"].map(String::from);
        let expected: Vec<_> = names.into_iter().zip([&[0.0][..], &places].concat()).collect();
        assert_eq!(found, expected);
    }
    Ok(())
}

/// So are the equal parts that a cut leaves inside of rings, and those that a body has in common with its tools.
#[test]
fn equal_parts_inside_of_rings() -> Result<()> {
    for places in [[3.1, 7.3, 11.7], [11.7, 3.1, 7.3], [7.3, 11.7, 3.1]] {
        for (operation, size, rim) in [(CutFeatureOperation, 0.36, 0.2), (IntersectFeatureOperation, 0.64, 0.0)] {
            let (_, root) = empty()?;
            let plate = body(&root, [0.0, 0.0, 20.0, 5.0], 1.0)?;
            let mut rings = Vec::new();
            for x in places {
                let ring = body(&root, [x, 1.0, x + 1.0, 2.0], 1.0)?;
                let inside = [x + 0.2, 1.2, x + 0.8, 1.8];
                block(&root, inside, 1.0, CutFeatureOperation, Some(std::slice::from_ref(&ring)))?;
                rings.push(ring);
            }
            let pieces = combine(&root, &plate, &rings, operation, false)?.bodies()?.all()?;
            let tenths = |x: f64| (x * 10.0).round() as i32;
            let mut found = Vec::new();
            for piece in pieces.iter().filter(|piece| piece.volume().is_ok_and(|own| (own - size).abs() < 1e-9)) {
                found.push(tenths(piece.bounding_box()?.min_point()?.x()?));
            }
            assert_eq!(found, places.map(|x| tenths(x + rim)));
        }
    }
    Ok(())
}

/// The tool stands 2 cm further right than in its own component.
#[test]
fn a_tool_of_another_component() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let place = Matrix3D::create()?;
    place.set_translation(&Vector3D::create(2.0, 0.0, 0.0)?)?;
    let case = root.occurrences()?.add_new_component(&place)?;
    let own = body(&case.component()?, [1.0, 0.0, 9.0, 1.0], 1.0)?;
    let seen = case.b_rep_bodies()?.item(0)?;
    combine(&root, &plate, &[seen], CutFeatureOperation, true)?;
    assert_eq!(plate.bounding_box()?.max_point()?.x()?, 3.0);
    combine(&root, &plate, &[own.clone()], JoinFeatureOperation, false)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 11.0)]));
    assert!(!own.is_valid()?);
    Ok(())
}

#[test]
fn a_tool_that_was_used_up_still_says_its_name_and_its_box() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
    let pin = body(&root, [1.0, 1.0, 2.0, 2.0], 3.0)?;
    pin.set_name("pin")?;
    combine(&root, &plate, &[pin.clone()], CutFeatureOperation, false)?;
    assert_eq!((pin.is_valid()?, pin.name()?), (false, "pin".to_string()));
    let seen = pin.bounding_box()?;
    assert_eq!((xyz(&seen.min_point()?)?, xyz(&seen.max_point()?)?), ([1.0, 1.0, 0.0], [2.0, 2.0, 3.0]));
    let gone = "the body is no longer valid";
    assert_eq!([pin.set_name("other").unwrap_err().text, pin.volume().unwrap_err().text], [gone; 2]);
    assert!(pin.faces().and_then(|faces| faces.count()).is_err());

    // A body that was deleted says nothing.
    let post = body(&root, [6.0, 1.0, 7.0, 2.0], 3.0)?;
    post.delete_me()?;
    assert_eq!([post.name().unwrap_err().text, post.bounding_box().unwrap_err().text], [gone; 2]);
    Ok(())
}

#[test]
fn what_a_combine_refuses() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
    let pin = body(&root, [1.0, 1.0, 2.0, 2.0], 3.0)?;
    let refused = |tools: &[BRepBody], operation| combine(&root, &plate, tools, operation, false).unwrap_err().text;
    assert_eq!(refused(&[], CutFeatureOperation), "a combine needs a target and tools");
    assert_eq!(refused(&[plate.clone()], CutFeatureOperation), "a combine cannot use its target as a tool");
    assert_eq!(refused(&[pin.clone()], NewBodyFeatureOperation), "a combine joins, cuts or intersects");
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 16.0), ("Body2", 3.0)]));
    pin.delete_me()?;
    let gone = "InternalValidationError : a body of the combine is no longer valid";
    assert_eq!(refused(&[pin], CutFeatureOperation), gone);
    // Nothing of it stays in the history, and the pin has taken its extrusion along.
    assert_eq!(root.features()?.count()?, 1);
    Ok(())
}
