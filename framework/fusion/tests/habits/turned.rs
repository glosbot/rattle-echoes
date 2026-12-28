// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Areas turned around an axis, and extrusions whose sides lean. The volumes come from the usual formulas.

use super::*;
use std::f64::consts::PI;

/// Turns what is drawn on XY around the y axis, to one side or half of the angle to each.
pub(super) fn turn(root: &Component, profile: &impl Object, angle: &str, to_both: bool) -> Result<RevolveFeature> {
    let revolves = root.features()?.revolve_features()?;
    let input = revolves.create_input(profile, &root.y_construction_axis()?, NewBodyFeatureOperation)?;
    input.set_angle_extent(to_both, &ValueInput::create_by_string(angle)?)?;
    revolves.add(&input)
}

/// The lowest and the highest z of its first body, in centimetres.
fn reach(feature: &Feature) -> Result<[f64; 2]> {
    let space = feature.bodies()?.item(0)?.bounding_box()?;
    Ok([space.min_point()?.z()?, space.max_point()?.z()?].map(|z| (z * 1e6).round() / 1e6 + 0.0))
}

fn close(got: f64, wanted: f64) {
    assert!((got - wanted).abs() < 1e-6 * wanted, "{got} instead of {wanted}");
}

#[test]
fn a_full_turn_makes_a_ring() -> Result<()> {
    let (app, root) = empty()?;
    let made = turn(&root, &sketch(&root, &[[1.0, 0.0, 2.0, 3.0]])?.profiles()?.item(0)?, "360 deg", false)?;
    assert_eq!((made.name()?, made.bodies()?.count()?, made.faces()?.count()?), ("Revolve1".into(), 1, 4));
    assert!(is_healthy(&made)?);
    close(made.bodies()?.item(0)?.volume()?, PI * 3.0 * 3.0);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// On both sides of the axis a positive angle leaves the sketch along its normal.
#[test]
fn a_positive_angle_goes_up_from_the_sketch() -> Result<()> {
    for side in [[1.0, 0.0, 2.0, 3.0], [-2.0, 0.0, -1.0, 3.0]] {
        let (_, root) = empty()?;
        let profile = sketch(&root, &[side])?.profiles()?.item(0)?;
        for (angle, wanted) in [("90 deg", [0.0, 2.0]), ("-90 deg", [-2.0, 0.0])] {
            let made = turn(&root, &profile, angle, false)?;
            assert_eq!(reach(&made)?, wanted);
        }
        let both = turn(&root, &profile, "60 deg", true)?;
        assert_eq!(reach(&both)?, [-1.0, 1.0]);
        close(both.bodies()?.item(0)?.volume()?, PI * 3.0 * 3.0 / 6.0);
    }
    Ok(())
}

/// Two areas side by side give one solid, and a line of the sketch does as an axis.
#[test]
fn areas_that_touch_are_one_ring() -> Result<()> {
    let (_, root) = empty()?;
    let drawn = sketch(&root, &[[1.0, 0.0, 2.0, 3.0], [2.0, 0.0, 3.0, 3.0]])?;
    let start = Point3D::create(0.0, -1.0, 0.0)?;
    let axis = drawn.sketch_curves()?.sketch_lines()?.add_by_two_points(&start, &Point3D::create(0.0, 5.0, 0.0)?)?;
    let revolves = root.features()?.revolve_features()?;
    let input = revolves.create_input(&all_of(&drawn.profiles()?.all()?)?, &axis, NewBodyFeatureOperation)?;
    input.set_angle_extent(false, &ValueInput::create_by_real(2.0 * PI)?)?;
    let made = revolves.add(&input)?;
    assert_eq!(made.bodies()?.count()?, 1);
    close(made.bodies()?.item(0)?.volume()?, PI * 8.0 * 3.0);
    Ok(())
}

#[test]
fn a_turned_cut_changes_the_named_body_only() -> Result<()> {
    let (_, root) = empty()?;
    let [first, second] = [[1.0, 0.0, 3.0, 1.0], [1.0, 2.0, 3.0, 3.0]].map(|area| -> Result<BRepBody> {
        turn(&root, &sketch(&root, &[area])?.profiles()?.item(0)?, "360 deg", false)?.bodies()?.item(0)
    });
    let (first, second) = (first?, second?);
    let revolves = root.features()?.revolve_features()?;
    let profile = sketch(&root, &[[2.0, -1.0, 4.0, 4.0]])?.profiles()?.item(0)?;
    let input = revolves.create_input(&profile, &root.y_construction_axis()?, CutFeatureOperation)?;
    input.set_participant_bodies(&[first.clone()])?;
    input.set_angle_extent(false, &ValueInput::create_by_string("360 deg")?)?;
    let made = revolves.add(&input)?;
    assert!(is_healthy(&made)?);
    close(first.volume()?, PI * 3.0);
    close(second.volume()?, PI * 8.0);
    Ok(())
}

#[test]
fn what_cannot_be_turned_is_said() -> Result<()> {
    let (_, root) = empty()?;
    let profile = sketch(&root, &[[1.0, 0.0, 2.0, 3.0]])?.profiles()?.item(0)?;
    let revolves = root.features()?.revolve_features()?;
    let input = revolves.create_input(&profile, &root.y_construction_axis()?, NewBodyFeatureOperation)?;
    assert_eq!(revolves.add(&input).unwrap_err().text, "the revolve has no extent");
    for (angle, axis) in [("0 deg", root.y_construction_axis()?), ("90 deg", root.z_construction_axis()?)] {
        let input = revolves.create_input(&profile, &axis, NewBodyFeatureOperation)?;
        input.set_angle_extent(false, &ValueInput::create_by_string(angle)?)?;
        assert_eq!(revolves.add(&input).unwrap_err().fault, Fault::Refused);
    }
    // To which side Fusion turns a face is not known.
    let face = body(&root, [1.0, 0.0, 2.0, 3.0], 1.0)?.faces()?.item(0)?;
    assert_eq!(turn(&root, &face, "90 deg", false).unwrap_err().fault, Fault::Missing);
    assert_eq!(root.b_rep_bodies()?.count()?, 1);
    Ok(())
}

/// What an extrusion of these areas by 1 cm with this taper gives.
fn lean(areas: &[[f64; 4]], degrees: f64) -> Result<Vec<f64>> {
    let (_, root) = empty()?;
    let extrudes = root.features()?.extrude_features()?;
    let profiles = all_of(&sketch(&root, areas)?.profiles()?.all()?)?;
    let input = extrudes.create_input(&profiles, NewBodyFeatureOperation)?;
    let extent = DistanceExtentDefinition::create(&ValueInput::create_by_real(1.0)?)?;
    let angle = ValueInput::create_by_string(&format!("{degrees} deg"))?;
    input.set_one_side_extent(&extent, ExtentDirections::PositiveExtentDirection, Some(&angle))?;
    extrudes.add(&input)?.bodies()?.all()?.iter().map(|body| body.volume()).collect()
}

/// A rectangle whose sides move out by `out` on the way up, in cubic centimetres.
fn leaning(width: f64, depth: f64, out: f64) -> f64 {
    width * depth + (width + depth) * out + 4.0 / 3.0 * out * out
}

#[test]
fn a_taper_leans_the_sides() -> Result<()> {
    for degrees in [5.0f64, -5.0] {
        let out = degrees.to_radians().tan();
        let one = lean(&[[0.0, 0.0, 1.0, 1.0]], degrees)?;
        assert_eq!(one.len(), 1);
        close(one[0], leaning(1.0, 1.0, out));
        // Of areas that share a side only the outside leans.
        let two = lean(&[[0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 3.0, 1.0]], degrees)?;
        assert_eq!(two.len(), 1);
        close(two[0], leaning(3.0, 1.0, out));
        let apart = lean(&[[0.0, 0.0, 1.0, 1.0], [2.0, 0.0, 4.0, 1.0]], degrees)?;
        assert_eq!(apart.len(), 2);
        close(apart[0] + apart[1], leaning(1.0, 1.0, out) + leaning(2.0, 1.0, out));
    }
    Ok(())
}
