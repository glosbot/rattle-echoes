// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a cut and an intersection leave behind.

use super::*;

const PLATE: [f64; 4] = [0.0, 0.0, 10.0, 2.0];

#[test]
fn pieces_get_numbers_and_the_largest_keeps_name_and_references() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, PLATE, 1.0)?;
    plate.set_name("plate")?;
    // A number that is taken is passed over.
    let other = body(&root, [20.0, 0.0, 21.0, 1.0], 1.0)?;
    other.set_name("plate (1)")?;

    // The pieces are 2, 5 and 1 cm long.
    let slots = sketch(&root, &[[2.0, -1.0, 3.0, 3.0], [8.0, -1.0, 9.0, 3.0]])?;
    let cut = extrude(&root, &all_of(&slots.profiles()?.all()?)?, 1.0, CutFeatureOperation, Some(&[plate.clone()]))?;

    let left = named(&[("plate", 10.0), ("plate (2)", 4.0), ("plate (3)", 2.0)]);
    assert_eq!(bodies(&cut.bodies()?)?, left);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, [&left[..1], &named(&[("plate (1)", 1.0)]), &left[1..]].concat());
    assert!(plate.is_valid()? && (plate.volume()? - 10.0).abs() < 1e-9);
    assert!(is_healthy(&cut)?);

    // Pieces have not used up a number of the names that new bodies get.
    assert_eq!(body(&root, [30.0, 0.0, 31.0, 1.0], 1.0)?.name()?, "Body3");
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

#[test]
fn faces_become_stale_with_the_shape_but_the_body_does_not() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, PLATE, 1.0)?;
    let face = plate.faces()?.item(0)?;
    block(&root, [4.0, 0.5, 5.0, 1.5], 1.0, CutFeatureOperation, None)?;
    assert!(plate.is_valid()? && !face.is_valid()?);
    assert_eq!(face.area().unwrap_err().text, "the BRepFace is no longer valid: its body was changed");
    Ok(())
}

#[test]
fn a_cut_that_leaves_nothing_removes_the_body() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, PLATE, 1.0)?;
    let cut = block(&root, [-1.0, -1.0, 11.0, 3.0], 2.0, CutFeatureOperation, Some(&[plate.clone()]))?;
    assert_eq!((root.b_rep_bodies()?.count()?, cut.bodies()?.count()?), (0, 0));
    assert!(!plate.is_valid()? && is_healthy(&cut)?);
    assert_eq!(plate.name().unwrap_err().text, "the body is no longer valid");
    Ok(())
}

/// Only a cut that names its bodies is unhealthy when it misses them. Neither raises an error.
#[test]
fn a_cut_that_misses() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, PLATE, 1.0)?;
    let beside = [0.0, 2.0, 10.0, 3.0];
    let unnamed = block(&root, beside, 1.0, CutFeatureOperation, None)?;
    assert!(is_healthy(&unnamed)?);
    assert_eq!((unnamed.faces()?.count()?, unnamed.bodies()?.count()?), (0, 0));

    let input = Some(&[plate.clone()][..]);
    let missed = block(&root, beside, 1.0, CutFeatureOperation, input)?;
    assert_eq!(missed.health_state()?, FeatureHealthStates::ErrorFeatureHealthState);
    assert_eq!(missed.error_or_warning_message()?, "No target body!");
    assert_eq!(missed.faces()?.count()?, 0);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 20.0)]));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

#[test]
fn a_cut_changes_the_named_bodies_only() -> Result<()> {
    let (_, root) = empty()?;
    let (first, second) = (body(&root, PLATE, 1.0)?, body(&root, PLATE, 2.0)?);
    let slot = [1.0, -1.0, 2.0, 3.0];
    block(&root, slot, 3.0, CutFeatureOperation, Some(&[second.clone(), second.clone()]))?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 20.0), ("Body2", 32.0), ("Body2 (1)", 4.0)]));
    // Without names it takes every visible one.
    block(&root, slot, 3.0, CutFeatureOperation, None)?;
    assert!((first.volume()? - 16.0).abs() < 1e-9);
    Ok(())
}

/// `across.rs` has those of other components.
#[test]
fn a_cut_without_names_takes_visible_bodies() -> Result<()> {
    let (app, root) = empty()?;
    let hidden = body(&root, PLATE, 1.0)?;
    hidden.set_is_light_bulb_on(false)?;
    let seen = body(&root, PLATE, 1.0)?;
    let slot = [4.0, 0.5, 5.0, 1.5];
    block(&root, slot, 1.0, CutFeatureOperation, None)?;
    assert_eq!((hidden.volume()?.round(), seen.volume()?.round()), (20.0, 19.0));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

#[test]
fn a_dead_participant_is_refused_and_nothing_happens() -> Result<()> {
    let (_, root) = empty()?;
    let (gone, plate) = (body(&root, [20.0, 0.0, 21.0, 1.0], 1.0)?, body(&root, PLATE, 1.0)?);
    block(&root, [20.0, 0.0, 21.0, 1.0], 1.0, CutFeatureOperation, Some(&[gone.clone()]))?;
    let slot = [4.0, 0.0, 5.0, 2.0];
    let error = block(&root, slot, 1.0, CutFeatureOperation, Some(&[plate.clone(), gone])).unwrap_err();
    assert_eq!(error.text, "InternalValidationError : a participant body is no longer valid");
    assert_eq!((error.fault, plate.volume()?.round()), (Fault::Refused, 20.0));
    // The feature that failed has not used up a name.
    assert_eq!(block(&root, slot, 1.0, CutFeatureOperation, None)?.name()?, "Extrude4");
    Ok(())
}

#[test]
fn an_intersection_keeps_what_both_have_and_removes_what_it_misses() -> Result<()> {
    let (_, root) = empty()?;
    let (first, second) = (body(&root, PLATE, 1.0)?, body(&root, [20.0, 0.0, 21.0, 1.0], 1.0)?);
    let windows = sketch(&root, &[[1.0, 0.5, 2.0, 1.5], [4.0, 0.5, 7.0, 1.5]])?;
    let profiles = all_of(&windows.profiles()?.all()?)?;
    let common = extrude(&root, &profiles, 1.0, IntersectFeatureOperation, None)?;
    assert_eq!(bodies(&common.bodies()?)?, named(&[("Body1", 3.0), ("Body1 (1)", 1.0)]));
    assert!(first.is_valid()? && !second.is_valid()?);
    Ok(())
}

pub(super) fn split(root: &Component, body: &BRepBody, tool: &impl Object, extended: bool) -> Result<SplitBodyFeature> {
    let splits = root.features()?.split_body_features()?;
    splits.add(&splits.create_input(body, tool, extended)?)
}

/// The lowest and the highest x of a body.
fn reach(body: &BRepBody) -> Result<[f64; 2]> {
    let span = body.bounding_box()?;
    Ok([span.min_point()?.x()?, span.max_point()?.x()?])
}

#[test]
fn a_plane_splits_a_body() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [-3.0, 0.0, 1.0, 1.0], 1.0)?;
    plate.set_name("lid")?;
    let made = split(&root, &plate, &root.y_z_construction_plane()?, true)?;
    // The largest piece stays the body, though it lies behind the plane.
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("lid", 3.0), ("lid (1)", 1.0)]));
    assert_eq!(bodies(&made.bodies()?)?, named(&[("lid", 3.0), ("lid (1)", 1.0)]));
    assert_eq!((made.name()?, reach(&plate)?), ("SplitBody1".into(), [-3.0, 0.0]));
    assert!(plate.is_valid()? && is_healthy(&made)?);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// Assumed: nobody has looked up in Fusion which of two equal halves is the old body.
#[test]
fn of_equal_halves_the_one_in_front_keeps_the_name() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [-2.0, 0.0, 2.0, 1.0], 1.0)?;
    split(&root, &plate, &root.y_z_construction_plane()?, true)?;
    assert_eq!(reach(&plate)?, [0.0, 2.0]);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 2.0), ("Body1 (1)", 2.0)]));
    Ok(())
}

#[test]
fn a_flat_face_splits_like_its_plane() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 3.0)?;
    let low = body(&root, [8.0, 0.0, 9.0, 1.0], 1.0)?;
    let top = low.faces()?.all()?.into_iter().find(|face| {
        let centre = face.centroid().and_then(|centre| centre.z());
        centre.is_ok_and(|z| (z - 1.0).abs() < 1e-9)
    });
    let top = top.expect("a block has a top");
    assert_eq!(split(&root, &plate, &top, false).unwrap_err().fault, Fault::Missing);
    split(&root, &plate, &top, true)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 8.0), ("Body2", 1.0), ("Body1 (1)", 4.0)]));
    Ok(())
}

#[test]
fn a_plane_that_misses_changes_nothing() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [1.0, 0.0, 4.0, 1.0], 1.0)?;
    let side = plate.faces()?.item(0)?;
    let made = split(&root, &plate, &root.y_z_construction_plane()?, true)?;
    assert_eq!(bodies(&made.bodies()?)?, named(&[("Body1", 3.0)]));
    assert!(side.is_valid()? && root.b_rep_bodies()?.count()? == 1);
    assert_eq!(split(&root, &plate, &plate, true).unwrap_err().fault, Fault::Refused);
    Ok(())
}

/// Walls through the corners, open at both ends.
fn wall(root: &Component, corners: &[[f64; 2]], height: f64) -> Result<BRepBody> {
    let lines = sketch(root, &[])?.sketch_curves()?.sketch_lines()?;
    let corner = |[x, y]: [f64; 2]| Point3D::create(x, y, 0.0);
    let drawn = corners.windows(2).map(|ends| lines.add_by_two_points(&corner(ends[0])?, &corner(ends[1])?));
    let run = root.create_open_profile(&all_of(&drawn.collect::<Result<Vec<_>>>()?)?, false)?;
    let extrudes = root.features()?.extrude_features()?;
    let input = extrudes.create_input(&run, NewBodyFeatureOperation)?;
    input.set_is_solid(false)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(height)?)?;
    extrudes.add(&input)?.bodies()?.item(0)
}

#[test]
fn a_surface_body_splits_and_stays() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 10.0, 4.0], 2.0)?;
    plate.set_name("panel")?;
    // A step in the seam: 3 wide in front, 5 wide behind, each 2 deep. It ends in the skin of the plate, below and above.
    let seam = wall(&root, &[[3.0, -1.0], [3.0, 2.0], [5.0, 2.0], [5.0, 5.0]], 2.0)?;
    let made = split(&root, &plate, &seam, true)?;
    let pieces = named(&[("panel", 48.0), ("panel (1)", 32.0)]);
    assert_eq!(bodies(&made.bodies()?)?, pieces);
    assert!(seam.is_valid()? && !seam.is_solid()? && plate.is_valid()? && is_healthy(&made)?);
    assert_eq!(reach(&plate)?, [3.0, 10.0]);
    assert_eq!(root.features()?.count()?, 3);
    seam.delete_me()?;
    // The extrusion that made it goes with it, as logs of Fusion count. The split stays.
    assert_eq!((root.features()?.count()?, made.is_valid()?), (2, true));
    assert_eq!(bodies(&root.b_rep_bodies()?)?, pieces);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

#[test]
fn a_solid_splits_with_its_skin() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 10.0, 1.0], 1.0)?;
    let tool = body(&root, [2.0, -1.0, 3.0, 2.0], 5.0)?;
    split(&root, &plate, &tool, false)?;
    let all = named(&[("Body1", 7.0), ("Body2", 15.0), ("Body1 (1)", 2.0), ("Body1 (2)", 1.0)]);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, all);
    Ok(())
}

#[test]
fn a_surface_body_that_ends_inside() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 10.0, 4.0], 2.0)?;
    let seam = wall(&root, &[[3.0, -1.0], [3.0, 2.0]], 2.0)?;
    assert_eq!(split(&root, &plate, &seam, false).unwrap_err().fault, Fault::Refused);
    assert_eq!(bodies(&root.b_rep_bodies()?)?[0], ("Body1".to_string(), 80.0));
    assert_eq!((app.report()?.refused.len(), app.report()?.assumed.len()), (1, 0));
    let made = split(&root, &plate, &seam, true)?;
    assert_eq!(bodies(&made.bodies()?)?, named(&[("Body1", 56.0), ("Body1 (1)", 24.0)]));
    let ends = "a surface body that ends inside the body it splits goes on in its own shape";
    assert_eq!((app.report()?.refused.len(), app.report()?.assumed), (1, vec![ends.to_string()]));
    Ok(())
}

#[test]
fn a_surface_body_that_misses() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 10.0, 4.0], 2.0)?;
    let seam = wall(&root, &[[3.0, 5.0], [3.0, 6.0]], 2.0)?;
    split(&root, &plate, &seam, false)?;
    assert_eq!(app.report()?, Default::default());
    split(&root, &plate, &seam, true)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?[0], ("Body1".to_string(), 80.0));
    let misses = "a surface body that misses the body it splits divides nothing, also when it may be extended";
    assert_eq!(app.report()?.assumed, [misses]);
    Ok(())
}
