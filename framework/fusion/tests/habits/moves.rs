// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that are moved, scaled and removed.

use super::*;
use design::{By, Wearer};

pub(super) fn moved(root: &Component, entities: &ObjectCollection, matrix: &Matrix3D) -> Result<MoveFeature> {
    let moves = root.features()?.move_features()?;
    let input = moves.create_input2(entities)?;
    input.define_as_free_move(matrix)?;
    moves.add(&input)
}

pub(super) fn shift(x: f64, y: f64, z: f64) -> Result<Matrix3D> {
    let matrix = Matrix3D::create()?;
    matrix.set_translation(&Vector3D::create(x, y, z)?)?;
    Ok(matrix)
}

/// The bounding box in centimetres, rounded to 1e-9.
fn corners(body: &BRepBody) -> Result<[[f64; 3]; 2]> {
    let span = body.bounding_box()?;
    let rounded = |place: [f64; 3]| place.map(|value| (value * 1e9).round() / 1e9 + 0.0);
    Ok([rounded(xyz(&span.min_point()?)?), rounded(xyz(&span.max_point()?)?)])
}

#[test]
fn a_moved_body_is_the_same_body() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let other = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    plate.set_name("lid")?;
    let side = plate.faces()?.item(0)?;
    let made = moved(&root, &all_of(&[plate.clone()])?, &shift(1.0, 2.0, 3.0)?)?;
    // The matrix is in centimetres.
    assert_eq!(corners(&plate)?, [[1.0, 2.0, 3.0], [5.0, 3.0, 4.0]]);
    assert_eq!(corners(&other)?, [[0.0; 3], [1.0; 3]]);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("lid", 4.0), ("Body2", 1.0)]));
    assert_eq!(bodies(&made.bodies()?)?, named(&[("lid", 4.0)]));
    assert_eq!(made.name()?, "Move1");
    assert!(is_healthy(&made)? && plate.is_valid()? && !side.is_valid()?);
    let moves = root.features()?.move_features()?;
    assert!(moves.count()? == 1 && moves.item(0)? == made);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// `design` keeps the looks of faces by their number.
#[test]
fn a_moved_face_keeps_its_look() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let Item::Body(id) = *plate.item() else { panic!("a body") };
    let faces = |plate: &BRepBody| -> Result<Vec<[f64; 3]>> {
        plate.faces()?.all()?.iter().map(|face| xyz(&face.centroid()?)).collect()
    };
    let before = faces(&plate)?;
    let top = before.iter().position(|centre| centre[2] == 1.0).expect("the plate has a top") as u32;
    let look = |app: &App, face: u32| {
        app.read(|session| Ok(session.dress(By::Model, Wearer::Face(id, face))?.and_then(|dress| dress.look.clone())))
    };
    app.change(|session| session.set_look(By::Model, Wearer::Face(id, top), Some("red")))?;
    let made = moved(&root, &all_of(&[plate.clone()])?, &shift(0.0, 0.0, 3.0)?)?;
    assert_eq!(faces(&plate)?[top as usize][2], 4.0);
    assert_eq!((look(&app, top)?.as_deref(), look(&app, (top + 1) % 6)?), (Some("red"), None));
    assert!(made.delete_me()?);
    assert_eq!((faces(&plate)?, look(&app, top)?.as_deref()), (before, Some("red")));
    Ok(())
}

/// A quarter turn about Z, through the older way to give the matrix.
#[test]
fn a_move_turns_bodies_about_a_line() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let matrix = Matrix3D::create()?;
    let axis = Vector3D::create(0.0, 0.0, 1.0)?;
    matrix.set_to_rotation(90f64.to_radians(), &axis, &Point3D::create(4.0, 0.0, 0.0)?)?;
    let moves = root.features()?.move_features()?;
    // A body that is named twice is moved once.
    moves.add(&moves.create_input(&all_of(&[plate.clone(), plate.clone()])?, &matrix)?)?;
    assert_eq!(corners(&plate)?, [[3.0, -4.0, 0.0], [4.0, 0.0, 1.0]]);
    // What comes later finds the body in its new place.
    block(&root, [3.0, -1.0, 4.0, 0.0], 1.0, CutFeatureOperation, None)?;
    assert_eq!(corners(&plate)?, [[3.0, -4.0, 0.0], [4.0, -1.0, 1.0]]);
    Ok(())
}

#[test]
fn what_a_move_refuses() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let refused = |entities: &ObjectCollection, matrix: &Matrix3D| moved(&root, entities, matrix).unwrap_err();
    let step = shift(1.0, 0.0, 0.0)?;
    assert_eq!(refused(&ObjectCollection::create()?, &step).text, "the feature Move has no bodies");
    assert_eq!(refused(&all_of(&[plate.faces()?.item(0)?])?, &step).fault, Fault::Missing);
    let case = root.occurrences()?.add_new_component(&step)?;
    body(&case.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let seen = case.b_rep_bodies()?.item(0)?;
    assert_eq!(refused(&all_of(&[plate.clone(), seen])?, &step).fault, Fault::Missing);
    // Assumed: nobody has given Fusion such a matrix yet.
    let larger = Matrix3D::create()?;
    larger.set_with_array(&[2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0])?;
    assert_eq!(refused(&all_of(&[plate.clone()])?, &larger).text, "a move cannot scale, bend or mirror");
    let moves = root.features()?.move_features()?;
    let open = moves.create_input2(&all_of(&[plate.clone()])?)?;
    assert_eq!(moves.add(&open).unwrap_err().text, "the move is not defined");
    // Nothing has moved, and nothing of it stays in the history.
    assert_eq!((corners(&plate)?, moves.count()?), ([[0.0; 3], [4.0, 1.0, 1.0]], 0));
    Ok(())
}

#[test]
fn a_scale_grows_from_its_point() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [1.0, 1.0, 3.0, 2.0], 1.0)?;
    let scales = root.features()?.scale_features()?;
    let factor = ValueInput::create_by_real(2.0)?;
    let input = scales.create_input(&all_of(&[plate.clone()])?, &Point3D::create(1.0, 1.0, 0.0)?, &factor)?;
    let made = scales.add(&input)?;
    assert_eq!(corners(&plate)?, [[1.0, 1.0, 0.0], [5.0, 3.0, 2.0]]);
    assert_eq!((made.name()?, bodies(&made.bodies()?)?), ("Scale1".into(), named(&[("Body1", 16.0)])));
    Ok(())
}

#[test]
fn a_removed_body_is_gone_but_its_history_stays() -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let pin = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let features = root.features()?;
    let made = features.remove_features()?.add(&pin)?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 4.0)]));
    assert_eq!((made.name()?, features.count()?), ("Remove1".into(), 3));
    assert!(plate.is_valid()? && !pin.is_valid()?);
    // The logs of Fusion count such a step among those that show what they are.
    let timeline = root.parent_design()?.timeline()?;
    assert_eq!(timeline.item(timeline.count()? - 1)?.entity()?, made.base().clone());
    Ok(())
}
