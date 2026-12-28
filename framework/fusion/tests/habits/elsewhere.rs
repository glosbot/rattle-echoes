// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Features from profiles and faces of other components. `Case` is turned by a quarter and `Lid` is not, and they stand in
//! different places: what lies at (x, y) in the case lies at (10 - y, x) in the design, and that at (10 - y, x - 5) in
//! the lid.

use super::*;
use std::f64::consts::PI;

struct Pair {
    app: App,
    root: Component,
    case: Occurrence,
    lid: Occurrence,
}

fn pair() -> Result<Pair> {
    let (app, root) = empty()?;
    let (turned, beside) = (Matrix3D::create()?, Matrix3D::create()?);
    turned.set_with_array(&[0.0, -1.0, 0.0, 10.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0])?;
    beside.set_translation(&Vector3D::create(0.0, 5.0, 0.0)?)?;
    let place = |name: &str, matrix: &Matrix3D| -> Result<Occurrence> {
        let occurrence = root.occurrences()?.add_new_component(matrix)?;
        occurrence.component()?.set_name(name)?;
        Ok(occurrence)
    };
    let (case, lid) = (place("Case", &turned)?, place("Lid", &beside)?);
    Ok(Pair { app, root, case, lid })
}

/// The only body of a feature: that it is healthy, and its lowest and highest corner in the component of the feature.
fn is_box(feature: &impl Object, low: [f64; 3], high: [f64; 3]) -> Result<BRepBody> {
    let feature = Feature::of(feature.base());
    assert!(is_healthy(&feature)?);
    assert_eq!(feature.bodies()?.count()?, 1);
    let body = feature.bodies()?.item(0)?;
    let found = [xyz(&body.bounding_box()?.min_point()?)?, xyz(&body.bounding_box()?.max_point()?)?];
    let near = found.iter().flatten().zip([low, high].iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(near, "{found:?} is not {low:?} to {high:?}");
    Ok(body)
}

fn is_volume(body: &BRepBody, wanted: f64) -> Result<()> {
    let volume = body.volume()?;
    assert!((volume - wanted).abs() < 1e-9 * wanted, "{volume} is not {wanted}");
    Ok(())
}

fn at(x: f64, y: f64) -> Result<Point3D> {
    Point3D::create(x, y, 0.0)
}

fn circle(component: &Component, x: f64, radius: f64) -> Result<Sketch> {
    let sketch = sketch(component, &[])?;
    sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&at(x, 0.0)?, radius)?;
    Ok(sketch)
}

#[test]
fn a_profile_of_another_component() -> Result<()> {
    let Pair { app, root, case, lid } = pair()?;
    let (case, lid_inside) = (case.component()?, lid.component()?);
    let profile = sketch(&case, &[[0.0, 0.0, 2.0, 1.0]])?.profiles()?.item(0)?;
    let own = extrude(&lid_inside, &profile, 3.0, NewBodyFeatureOperation, None)?;
    is_volume(&is_box(&own, [9.0, -5.0, 0.0], [10.0, -3.0, 3.0])?, 6.0)?;
    let seen = lid.b_rep_bodies()?.item(0)?.bounding_box()?;
    assert_eq!(xyz(&seen.min_point()?)?, [9.0, 0.0, 0.0]);
    let whole = extrude(&root, &profile, 3.0, NewBodyFeatureOperation, None)?;
    is_box(&whole, [9.0, 0.0, 0.0], [10.0, 2.0, 3.0])?;

    // The feature and its body belong to the component that was asked for the feature.
    let made = |part: &Component| -> Result<[usize; 2]> {
        Ok([part.features()?.extrude_features()?.count()?, part.b_rep_bodies()?.count()?])
    };
    assert_eq!([made(&case)?, made(&lid_inside)?, made(&root)?], [[0, 0], [1, 1], [1, 1]]);
    assert_eq!(app.report()?, Default::default());

    let plate = body(&root, [8.0, -1.0, 11.0, 3.0], 1.0)?;
    extrude(&root, &profile, 1.0, CutFeatureOperation, Some(&[plate.clone()]))?;
    is_volume(&plate, 10.0)
}

/// A component that stands twice needs the occurrence that is meant.
#[test]
fn a_profile_seen_through_an_occurrence() -> Result<()> {
    let Pair { app, root, case, lid } = pair()?;
    let inside = case.component()?;
    let profile = sketch(&inside, &[[0.0, 0.0, 2.0, 1.0]])?.profiles()?.item(0)?;
    app.change(|session| {
        let named =
            |name: &str| session.all_components().into_iter().find(|id| session.components[id.0 as usize].name == name);
        let (lid, case) = (named("Lid").unwrap(), named("Case").unwrap());
        session.add_occurrence(lid, case, num::Matrix::IDENTITY)
    })?;
    let second = lid.component()?.occurrences()?.item(0)?;
    let second = second.create_for_assembly_context(&lid)?.expect("it stands in the lid");
    let error = extrude(&root, &profile, 3.0, NewBodyFeatureOperation, None).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    let seen = |occurrence: &Occurrence| -> Result<Profile> {
        Ok(Profile::of(&profile.seen_through(occurrence.b_rep_bodies()?.through())))
    };
    is_box(&extrude(&root, &seen(&case)?, 3.0, NewBodyFeatureOperation, None)?, [9.0, 0.0, 0.0], [10.0, 2.0, 3.0])?;
    is_box(&extrude(&root, &seen(&second)?, 3.0, NewBodyFeatureOperation, None)?, [0.0, 5.0, 0.0], [2.0, 6.0, 3.0])?;
    Ok(())
}

#[test]
fn a_face_seen_through_an_occurrence() -> Result<()> {
    let Pair { root, case, lid, .. } = pair()?;
    body(&case.component()?, [0.0, 0.0, 2.0, 1.0], 3.0)?;
    let block = case.b_rep_bodies()?.item(0)?;
    // The side at x 2 of the case. In the design it looks along y.
    let is_far = |face: &BRepFace| Ok::<_, Error>(xyz(&face.point_on_face()?)?[1] > 2.0 - 1e-9);
    let faces = block.faces()?.all()?.into_iter().map(|face| Ok((is_far(&face)?, face))).collect::<Result<Vec<_>>>()?;
    let [(_, side)] = &faces.iter().filter(|(far, _)| *far).collect::<Vec<_>>()[..] else { panic!("one side") };
    let longer = extrude(&root, side, 0.5, NewBodyFeatureOperation, None)?;
    is_volume(&is_box(&longer, [9.0, 2.0, 0.0], [10.0, 2.5, 3.0])?, 1.5)?;
    let longer = extrude(&lid.component()?, side, 0.5, NewBodyFeatureOperation, None)?;
    is_box(&longer, [9.0, -3.0, 0.0], [10.0, -2.5, 3.0])?;
    Ok(())
}

/// Half a ring around the y axis of the case. It rises along the normal of its sketch, wherever the feature belongs.
#[test]
fn a_revolved_profile_of_another_component() -> Result<()> {
    let Pair { root, case, lid, .. } = pair()?;
    let case = case.component()?;
    let profile = sketch(&case, &[[1.0, 0.0, 2.0, 1.0]])?.profiles()?.item(0)?;
    for (component, y) in [(&root, 0.0), (&lid.component()?, -5.0)] {
        let revolves = component.features()?.revolve_features()?;
        let input = revolves.create_input(&profile, &case.y_construction_axis()?, NewBodyFeatureOperation)?;
        input.set_angle_extent(false, &ValueInput::create_by_string("180 deg")?)?;
        let half = is_box(&revolves.add(&input)?, [9.0, y - 2.0, 0.0], [10.0, y + 2.0, 2.0])?;
        is_volume(&half, 1.5 * PI)?;
    }
    Ok(())
}

/// The circle belongs to the case and the path to the lid.
#[test]
fn a_sweep_and_a_loft_between_components() -> Result<()> {
    let Pair { root, case, lid, .. } = pair()?;
    let (case, lid) = (case.component()?, lid.component()?);
    let small = circle(&case, 5.0, 0.5)?.profiles()?.item(0)?;
    let upright = lid.sketches()?.add(&lid.x_z_construction_plane()?, None)?;
    let lines = upright.sketch_curves()?.sketch_lines()?;
    let first = lines.add_by_two_points(&at(10.0, 0.0)?, &at(10.0, -3.0)?)?;
    lines.add_by_two_points(&first.end_sketch_point()?, &at(10.0, -5.0)?)?;
    let path = Path::create(&first, ChainedCurveOptions::connectedChainedCurves)?;
    for (component, y) in [(&root, 5.0), (&lid, 0.0), (&case, 0.0)] {
        let sweeps = component.features()?.sweep_features()?;
        let sweep = sweeps.add(&sweeps.create_input(&small, &path, NewBodyFeatureOperation)?)?;
        let [x, y] = if component == &case { [5.0, 0.0] } else { [10.0, y] };
        is_volume(&is_box(&sweep, [x - 0.5, y - 0.5, 0.0], [x + 0.5, y + 0.5, 5.0])?, 1.25 * PI)?;
    }

    let planes = lid.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_offset(&lid.x_y_construction_plane()?, &ValueInput::create_by_real(2.0)?)?;
    let above = lid.sketches()?.add(&planes.add(&input)?, None)?;
    let large = above.sketch_curves()?.sketch_circles()?.add_by_center_radius(&at(10.0, 0.0)?, 1.0)?;
    let lofts = root.features()?.loft_features()?;
    let input = lofts.create_input(NewBodyFeatureOperation)?;
    input.loft_sections()?.add(&small)?;
    input.loft_sections()?.add(&Path::create(&large, ChainedCurveOptions::noChainedCurves)?)?;
    let cone = is_box(&lofts.add(&input)?, [9.0, 4.0, 0.0], [11.0, 6.0, 2.0])?;
    is_volume(&cone, 3.5 / 3.0 * PI)
}

#[test]
fn an_open_profile_of_another_component() -> Result<()> {
    let Pair { root, case, .. } = pair()?;
    let lines = sketch(&case.component()?, &[])?.sketch_curves()?.sketch_lines()?;
    let line = lines.add_by_two_points(&at(0.0, 1.0)?, &at(2.0, 1.0)?)?;
    let seen = SketchLine::of(&line.seen_through(case.b_rep_bodies()?.through()));
    let extrudes = root.features()?.extrude_features()?;
    for line in [line, seen] {
        let input = extrudes.create_input(&root.create_open_profile(&line, false)?, NewBodyFeatureOperation)?;
        input.set_is_solid(false)?;
        input.set_distance_extent(false, &ValueInput::create_by_real(3.0)?)?;
        let wall = is_box(&extrudes.add(&input)?, [9.0, 0.0, 0.0], [9.0, 2.0, 3.0])?;
        assert!(!wall.is_solid()?);
    }
    Ok(())
}

/// Nobody has seen what Fusion makes of a component that stands mirrored, so nothing is made.
#[test]
fn a_profile_of_a_mirrored_component() -> Result<()> {
    let Pair { app, root, case, .. } = pair()?;
    let profile = sketch(&case.component()?, &[[0.0, 0.0, 2.0, 1.0]])?.profiles()?.item(0)?;
    let mirror = num::Matrix { x: -num::Vec3::X, ..num::Matrix::IDENTITY };
    let bodies = case.b_rep_bodies()?;
    app.change(|session| session.set_path_matrix(bodies.through(), mirror))?;
    let error = extrude(&root, &profile, 3.0, NewBodyFeatureOperation, None).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    assert_eq!(root.features()?.extrude_features()?.count()?, 0);
    Ok(())
}
