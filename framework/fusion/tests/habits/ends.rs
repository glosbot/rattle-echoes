// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The faces of an extrusion by their place: its start, its end and its sides.

use super::across::PLATE;
use super::edges::{chamfer, fillet, upright};
use super::places::turned_part;
use super::*;

/// The height of a level face and its area.
type Level = (f64, f64);

fn levels(faces: Option<BRepFaces>) -> Result<Option<Vec<Level>>> {
    let level = |face: &BRepFace| {
        let (low, high) = (xyz(&face.bounding_box()?.min_point()?)?[2], xyz(&face.bounding_box()?.max_point()?)?[2]);
        assert!((high - low).abs() < 1e-9, "a face from {low} to {high} is not level");
        Ok((edges::rounded(low), edges::rounded(face.area()?)))
    };
    faces.map(|faces| faces.all()?.iter().map(level).collect()).transpose()
}

/// Start, end and the number of sides.
type Ends = (Option<Vec<Level>>, Option<Vec<Level>>, usize);

fn ends(feature: &ExtrudeFeature) -> Result<Ends> {
    Ok((levels(feature.start_faces()?)?, levels(feature.end_faces()?)?, feature.side_faces()?.count()?))
}

fn one(height: f64, area: f64) -> Option<Vec<Level>> {
    Some(vec![(height, area)])
}

/// The start lies at the sketch, wherever the extrusion goes from there.
#[test]
fn the_ends_of_an_extrusion_to_one_side() -> Result<()> {
    let (_, root) = empty()?;
    let up = block(&root, [0.0, 0.0, 4.0, 4.0], 1.0, NewBodyFeatureOperation, None)?;
    assert_eq!(ends(&up)?, (one(0.0, 16.0), one(1.0, 16.0), 4));
    let down = block(&root, [6.0, 0.0, 8.0, 4.0], -2.0, NewBodyFeatureOperation, None)?;
    assert_eq!(ends(&down)?, (one(0.0, 8.0), one(-2.0, 8.0), 4));

    let extrudes = root.features()?.extrude_features()?;
    let profile = sketch(&root, &[[10.0, 0.0, 11.0, 1.0]])?.profiles()?.item(0)?;
    let input = extrudes.create_input(&profile, NewBodyFeatureOperation)?;
    let start = OffsetStartDefinition::create(&ValueInput::create_by_real(3.0)?)?;
    input.set_start_extent(&start)?;
    let distance = DistanceExtentDefinition::create(&ValueInput::create_by_real(0.5)?)?;
    input.set_one_side_extent(&distance, ExtentDirections::NegativeExtentDirection, None)?;
    assert_eq!(ends(&extrudes.add(&input)?)?, (one(3.0, 1.0), one(2.5, 1.0), 4));
    Ok(())
}

/// What a cut leaves of them: the floor of a pocket is its end, and at its mouth there is nothing. Through a plate there
/// are only sides.
#[test]
fn the_ends_of_a_cut() -> Result<()> {
    let (_, root) = empty()?;
    body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
    let pocket = block(&root, [1.0, 1.0, 2.0, 3.0], 0.4, CutFeatureOperation, None)?;
    assert_eq!(ends(&pocket)?, (None, one(0.4, 2.0), 4));
    let window = block(&root, [2.5, 1.0, 3.5, 2.0], 1.0, CutFeatureOperation, None)?;
    assert_eq!(ends(&window)?, (None, None, 4));
    Ok(())
}

/// The end is asked for after a fillet and a chamfer have changed it.
#[test]
fn the_end_as_later_features_left_it() -> Result<()> {
    let (_, root) = empty()?;
    let made = block(&root, [0.0, 0.0, 4.0, 4.0], 1.0, NewBodyFeatureOperation, None)?;
    let plate = made.bodies()?.item(0)?;
    fillet(&root, &[upright(&plate, 0.0, 0.0)?], 1.0, true)?;
    let round = edges::rounded(16.0 - edges::corner(1.0));
    assert_eq!(ends(&made)?, (one(0.0, round), one(1.0, round), 4));
    let end = made.end_faces()?.expect("an end").item(0)?;
    chamfer(&root, &end.edges()?.all()?, 0.25, 0.25)?;
    let [start, end] = [made.start_faces()?, made.end_faces()?].map(levels);
    let small = edges::rounded(3.5 * 3.5 - edges::corner(0.75));
    assert_eq!((start?, end?), (one(0.0, round), one(1.0, small)));
    Ok(())
}

/// As Fusion's definitions have it, a symmetric extrusion starts on the side to which the normal of the sketch points.
/// They do not say which end is which when the two sides have lengths of their own.
#[test]
fn the_ends_of_an_extrusion_to_both_sides() -> Result<()> {
    let (_, root) = empty()?;
    let extrudes = root.features()?.extrude_features()?;
    let profile = sketch(&root, &[[0.0, 0.0, 1.0, 1.0]])?.profiles()?.item(0)?;
    let input = extrudes.create_input(&profile, NewBodyFeatureOperation)?;
    let real = |value| ValueInput::create_by_real(value);
    input.set_distance_extent(true, &real(2.0)?)?;
    assert_eq!(ends(&extrudes.add(&input)?)?, (one(2.0, 1.0), one(-2.0, 1.0), 4));
    input.set_symmetric_extent(&real(3.0)?, true, None)?;
    assert_eq!(ends(&extrudes.add(&input)?)?, (one(1.5, 1.0), one(-1.5, 1.0), 4));

    let far = [1.0, 2.0].map(|value| DistanceExtentDefinition::create(&real(value)?));
    let [Ok(first), Ok(second)] = far else { panic!("no distances") };
    input.set_two_sides_extent(&first, &second, None, None)?;
    let two = extrudes.add(&input)?;
    for faces in [two.start_faces(), two.end_faces()] {
        assert_eq!(faces.unwrap_err().fault, Fault::Missing);
    }
    assert_eq!((two.side_faces()?.count()?, two.faces()?.count()?), (4, 6));
    Ok(())
}

/// A surface body is open at both ends.
#[test]
fn a_surface_has_only_sides() -> Result<()> {
    let (_, root) = empty()?;
    let extrudes = root.features()?.extrude_features()?;
    let profile = sketch(&root, &[[0.0, 0.0, 1.0, 1.0]])?.profiles()?.item(0)?;
    let input = extrudes.create_input(&profile, NewBodyFeatureOperation)?;
    input.set_is_solid(false)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(2.0)?)?;
    assert_eq!(ends(&extrudes.add(&input)?)?, (None, None, 4));
    Ok(())
}

/// The faces belong to the body that was cut, and its coordinates count.
#[test]
fn the_end_of_a_cut_in_another_component() -> Result<()> {
    let (_, root) = empty()?;
    let part = turned_part(&root)?.component()?;
    let plate = body(&part, PLATE, 2.0)?;
    let pocket = block(&root, [7.5, 2.0, 8.5, 3.0], 0.5, CutFeatureOperation, Some(&[plate]))?;
    assert_eq!(ends(&pocket)?, (None, one(0.5, 1.0), 4));
    let floor = pocket.end_faces()?.expect("a floor").item(0)?.bounding_box()?;
    assert_eq!([xyz(&floor.min_point()?)?, xyz(&floor.max_point()?)?], [[2.0, 1.5, 0.5], [3.0, 2.5, 0.5]]);
    Ok(())
}
