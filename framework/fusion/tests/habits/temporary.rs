// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies without a component, and the base features that take them in.

use super::combines::combine;
use super::*;
use std::f64::consts::PI;

/// As the designs do it: a detached copy goes back into the design through a base feature.
#[test]
fn a_copy_goes_through_a_base_feature() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [1.0, 0.0, 5.0, 1.0], 1.0)?;
    plate.set_name("lid")?;
    let copy = TemporaryBRepManager::get(&app)?.copy(&plate)?;
    assert_eq!((copy.name()?, copy.is_solid()?, copy.lumps()?.count()?), (String::new(), true, 1));
    assert_eq!((root.b_rep_bodies()?.count()?, root.features()?.count()?), (1, 1));

    let base = root.features()?.base_features()?.add()?;
    assert!(base.start_edit()?);
    let added = root.b_rep_bodies()?.add(&copy, Some(&base))?;
    assert!(base.finish_edit()?);
    assert_eq!((base.name()?, base.object_type()?), ("BaseFeature1".into(), "adsk::fusion::BaseFeature".into()));
    assert_eq!(bodies(&base.bodies()?)?, named(&[("Body2", 4.0)]));
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("lid", 4.0), ("Body2", 4.0)]));
    assert_eq!(added.parent_component()?, Some(root.clone()));

    // From here on they are three.
    block(&root, [1.0, 0.0, 2.0, 1.0], 1.0, CutFeatureOperation, Some(&[plate]))?;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("lid", 3.0), ("Body2", 4.0)]));
    assert_eq!(copy.volume()?.round(), 4.0);
    let steps = root.features()?.base_features()?;
    let second = steps.add()?;
    second.set_name("second")?;
    // The cut stands between them.
    assert_eq!((steps.count()?, steps.item(0)? == base, steps.item(1)? == second), (2, true, true));
    assert!(base.delete_me()?);
    assert_eq!((steps.count()?, steps.item(0)?.name()?, steps.item(1).is_err()), (1, "second".into(), true));
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("lid", 3.0)]));
    assert!(copy.is_valid()? && !added.is_valid()?);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// The text and the numbers are from logs of Fusion, see the README.
#[test]
fn the_answer_of_add_is_no_tool_after_finish_edit() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let maker = TemporaryBRepManager::get(&app)?;
    let base = root.features()?.base_features()?.add()?;
    base.start_edit()?;
    let mut added = Vec::new();
    for x in [1.0, 3.0] {
        let pin =
            maker.create_cylinder_or_cone(&Point3D::create(x, 0.5, 1.0)?, 0.2, &Point3D::create(x, 0.5, 2.0)?, 0.2)?;
        added.push(root.b_rep_bodies()?.add(&pin, Some(&base))?);
    }
    base.finish_edit()?;
    let (before, timeline) = (bodies(&root.b_rep_bodies()?)?, root.parent_design()?.timeline()?);
    let steps = timeline.count()?;
    for _ in 0..2 {
        let error = combine(&root, &plate, &added, JoinFeatureOperation, false).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);
        assert_eq!(
            error.text,
            "Combine1 / Compute Failed // ALL_TOOL_BODY_REFERENCE_LOST - All tool bodies are lost, try editing this \
             feature to reselect tool bodies."
        );
    }
    assert_eq!((bodies(&root.b_rep_bodies()?)?, timeline.count()?), (before, steps));

    // The bodies are well: they take a name and answer, and as they are read again they can be joined.
    added[0].set_name("pin")?;
    assert!(added[0].is_solid()? && added[0].is_valid()?);
    assert_eq!(base.bodies()?.item(0)?.name()?, "pin");
    let again = [base.bodies()?.item(0)?, root.b_rep_bodies()?.item(2)?];
    assert_eq!(combine(&root, &plate, &again, JoinFeatureOperation, false)?.name()?, "Combine1");
    assert_eq!(root.b_rep_bodies()?.count()?, 1);
    assert_eq!(timeline.count()?, steps + 1);
    Ok(())
}

/// What Fusion does with such a body in any other place nobody has seen.
#[test]
fn other_features_say_that_a_lost_body_is_missing() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let pin = body(&root, [1.0, 0.0, 2.0, 1.0], 2.0)?;
    let base = root.features()?.base_features()?.add()?;
    let lost = root.b_rep_bodies()?.add(&TemporaryBRepManager::get(&app)?.copy(&pin)?, Some(&base))?;
    base.finish_edit()?;
    let moves = root.features()?.move_features()?;
    let way = moves.create_input(&all_of(std::slice::from_ref(&lost))?, &Matrix3D::create()?)?;
    let errors = [
        combine(&root, &plate, &[pin.clone(), lost.clone()], JoinFeatureOperation, false).unwrap_err(),
        combine(&root, &lost, &[plate], JoinFeatureOperation, false).unwrap_err(),
        block(&root, [1.0, 0.0, 2.0, 1.0], 1.0, CutFeatureOperation, Some(&[lost])).unwrap_err(),
        moves.add(&way).unwrap_err(),
    ];
    for error in errors {
        assert_eq!(error.fault, Fault::Missing);
        assert!(error.text.contains("the answer of BRepBodies.add after finishEdit"), "{}", error.text);
    }
    Ok(())
}

#[test]
fn a_copy_stands_where_its_body_is_seen() -> Result<()> {
    let (app, root) = empty()?;
    let matrix = Matrix3D::create()?;
    matrix.set_translation(&Vector3D::create(3.0, 0.0, 0.0)?)?;
    let case = root.occurrences()?.add_new_component(&matrix)?;
    let own = body(&case.component()?, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    let maker = TemporaryBRepManager::get(&app)?;
    for (source, x) in [(own, 0.0), (case.b_rep_bodies()?.item(0)?, 3.0)] {
        assert_eq!(xyz(&maker.copy(&source)?.bounding_box()?.min_point()?)?, [x, 0.0, 0.0]);
    }
    Ok(())
}

/// The first text is that of the Python runtime.
#[test]
fn a_temporary_body_has_no_place_in_the_design() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let copy = TemporaryBRepManager::get(&app)?.copy(&plate)?;
    let refused = root.b_rep_bodies()?.add(&copy, None).unwrap_err();
    assert_eq!(refused.text, "a parametric design needs a base feature to add a temporary body");
    let case = root.occurrences()?.add_new_component(&Matrix3D::create()?)?.component()?;
    let elsewhere = case.features()?.base_features()?.add()?;
    assert_eq!(root.b_rep_bodies()?.add(&copy, Some(&elsewhere)).unwrap_err().fault, Fault::Refused);
    assert_eq!(copy.parent_component()?, None);
    assert_eq!(copy.entity_token().unwrap_err().fault, Fault::Refused);
    assert!(!copy.is_visible()?);

    let cut = block(&root, [1.0, 0.0, 2.0, 1.0], 1.0, CutFeatureOperation, Some(std::slice::from_ref(&copy)));
    assert_eq!(cut.unwrap_err().fault, Fault::Refused);
    let combines = root.features()?.combine_features()?;
    for (target, tool) in [(&plate, &copy), (&copy, &plate)] {
        let input = combines.create_input(target, &all_of(std::slice::from_ref(tool))?)?;
        assert_eq!(combines.add(&input).unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(root.features()?.copy_paste_bodies()?.add(&copy).unwrap_err().fault, Fault::Refused);
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 4.0)]));
    Ok(())
}

#[test]
fn only_a_whole_body_is_copied() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let maker = TemporaryBRepManager::get(&app)?;
    assert_eq!(maker.copy(&plate.faces()?.item(0)?).unwrap_err().fault, Fault::Missing);
    assert_eq!(maker.copy(&root).unwrap_err().fault, Fault::Argument);
    Ok(())
}

/// Volumes and areas by the formulas of a cylinder and a cone, boxes by hand.
#[test]
fn cylinders_and_cones() -> Result<()> {
    let (app, _) = empty()?;
    let maker = TemporaryBRepManager::get(&app)?;
    let at = |x, y, z| Point3D::create(x, y, z);
    let cylinder = maker.create_cylinder_or_cone(&at(1.0, 2.0, 3.0)?, 0.5, &at(5.0, 2.0, 3.0)?, 0.5)?;
    let cone = maker.create_cylinder_or_cone(&at(0.0, 0.0, 3.0)?, 1.0, &at(0.0, 0.0, 0.0)?, 0.0)?;
    let ring = maker.create_cylinder_or_cone(&at(0.0, 0.0, 0.0)?, 2.0, &at(0.0, 0.0, 3.0)?, 1.0)?;
    for (body, volume, low, high, faces) in [
        (&cylinder, PI, [1.0, 1.5, 2.5], [5.0, 2.5, 3.5], 3),
        (&cone, PI, [-1.0, -1.0, 0.0], [1.0, 1.0, 3.0], 2),
        (&ring, 7.0 * PI, [-2.0, -2.0, 0.0], [2.0, 2.0, 3.0], 3),
    ] {
        assert!((body.volume()? / volume - 1.0).abs() < 1e-9, "{} instead of {volume}", body.volume()?);
        let span = body.bounding_box()?;
        for (own, right) in [(xyz(&span.min_point()?)?, low), (xyz(&span.max_point()?)?, high)] {
            // The box goes around the facets, which lie up to 0.002 mm inside a round surface.
            assert!(own.iter().zip(right).all(|(a, b)| (a - b).abs() <= 2.1e-4), "{own:?} instead of {right:?}");
        }
        assert_eq!((body.name()?, body.is_solid()?, body.faces()?.count()?), (String::new(), true, faces));
    }
    let nothing = maker.create_cylinder_or_cone(&at(0.0, 0.0, 0.0)?, 1.0, &at(0.0, 0.0, 0.0)?, 1.0).unwrap_err();
    let inside_out = maker.create_cylinder_or_cone(&at(0.0, 0.0, 0.0)?, -1.0, &at(0.0, 0.0, 1.0)?, 1.0).unwrap_err();
    assert_eq!((nothing.fault, inside_out.fault), (Fault::Refused, Fault::Refused));
    Ok(())
}

fn close(own: f64, right: f64) {
    assert!((own / right - 1.0).abs() < 1e-9, "{own} instead of {right}");
}

/// A box turned by 30 degrees, and a ball. The corners are worked out by hand.
#[test]
fn boxes_and_balls() -> Result<()> {
    let (app, _) = empty()?;
    let maker = TemporaryBRepManager::get(&app)?;
    let (s, c) = (0.5, 0.75_f64.sqrt());
    let turned = |width: &Vector3D| {
        // The lengths of the directions do not count.
        let length = Vector3D::create(2.0 * c, 2.0 * s, 0.0)?;
        OrientedBoundingBox3D::create(&Point3D::create(1.0, 2.0, 3.0)?, &length, width, 4.0, 2.0, 1.0)
    };
    let body = maker.create_box(&turned(&Vector3D::create(-3.0 * s, 3.0 * c, 0.0)?)?)?;
    close(body.volume()?, 8.0);
    let far = [2.0 * c + s, 2.0 * s + c, 0.5];
    let span = body.bounding_box()?;
    for (own, sign) in [(xyz(&span.min_point()?)?, -1.0), (xyz(&span.max_point()?)?, 1.0)] {
        assert!((0..3).all(|i| (own[i] - [1.0, 2.0, 3.0][i] - sign * far[i]).abs() < 1e-9), "{own:?}");
    }
    let slanted = maker.create_box(&turned(&Vector3D::create(0.0, 1.0, 0.0)?)?).unwrap_err();
    assert_eq!(slanted.fault, Fault::Refused);

    let ball = maker.create_sphere(&Point3D::create(1.0, 0.0, 0.0)?, 0.6)?;
    close(ball.volume()?, 4.0 / 3.0 * PI * 0.216);
    close(ball.area()?, 4.0 * PI * 0.36);
    Ok(())
}

/// Volumes by hand: two blocks of 2 x 1 x 1 cm that share half of each. The second one is seen through an occurrence.
#[test]
fn a_temporary_body_is_the_target_and_changes_itself() -> Result<()> {
    use BooleanTypes::*;
    let (app, root) = empty()?;
    let place = Matrix3D::create()?;
    place.set_translation(&Vector3D::create(1.0, 0.0, 0.0)?)?;
    let occurrence = root.occurrences()?.add_new_component(&place)?;
    let native = body(&occurrence.component()?, [0.0, 0.0, 2.0, 1.0], 1.0)?;
    let tool = occurrence.b_rep_bodies()?.item(0)?;
    let first = body(&root, [0.0, 0.0, 2.0, 1.0], 1.0)?;

    let maker = TemporaryBRepManager::get(&app)?;
    for (kind, volume) in [(DifferenceBooleanType, 1.0), (IntersectionBooleanType, 1.0), (UnionBooleanType, 3.0)] {
        let target = maker.copy(&first)?;
        assert!(maker.boolean_operation(&target, &tool, kind)?);
        close(target.volume()?, volume);
        assert_eq!((target.lumps()?.count()?, target.faces()?.count()?), (1, 6));
    }
    // Nobody has touched the bodies of the design, and a body with a history cannot be the target.
    close(first.volume()?, 2.0);
    close(native.volume()?, 2.0);
    let refused = maker.boolean_operation(&first, &tool, UnionBooleanType).unwrap_err();
    assert_eq!(refused.fault, Fault::Refused);
    // Nothing is left, so nothing happens.
    let target = maker.copy(&first)?;
    assert!(!maker.boolean_operation(&target, &first, DifferenceBooleanType)?);
    close(target.volume()?, 2.0);
    Ok(())
}

#[test]
fn a_temporary_body_moves_itself() -> Result<()> {
    let (app, root) = empty()?;
    let block = body(&root, [0.0, 0.0, 2.0, 1.0], 1.0)?;
    let maker = TemporaryBRepManager::get(&app)?;
    let moved = maker.copy(&block)?;
    let turn = Matrix3D::create()?;
    turn.set_to_rotation(PI / 2.0, &Vector3D::create(0.0, 0.0, 1.0)?, &Point3D::create(0.0, 0.0, 0.0)?)?;
    assert!(maker.transform(&moved, &turn)?);
    let span = moved.bounding_box()?;
    let (low, high) = (xyz(&span.min_point()?)?, xyz(&span.max_point()?)?);
    assert!(low.iter().zip([-1.0, 0.0, 0.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{low:?}");
    assert!(high.iter().zip([0.0, 2.0, 1.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{high:?}");
    assert_eq!(maker.transform(&block, &turn).unwrap_err().fault, Fault::Refused);
    Ok(())
}

/// Two tubes that meet at a right angle, with a ball in the corner that touches both all around, as cables are made.
#[test]
fn balls_close_the_corners_of_a_tube() -> Result<()> {
    let (app, _) = empty()?;
    let maker = TemporaryBRepManager::get(&app)?;
    let at = |x, y| Point3D::create(x, y, 0.0);
    let tube = maker.create_cylinder_or_cone(&at(0.0, 0.0)?, 0.1, &at(1.0, 0.0)?, 0.1)?;
    let union = |tool: &BRepBody| maker.boolean_operation(&tube, tool, BooleanTypes::UnionBooleanType);
    assert!(union(&maker.create_sphere(&at(1.0, 0.0)?, 0.1)?)?);
    // The half of the ball that looks out of the end.
    close(tube.volume()?, PI * 0.01 + 2.0 / 3.0 * PI * 0.001);
    assert!(union(&maker.create_cylinder_or_cone(&at(1.0, 0.0)?, 0.1, &at(1.0, 1.0)?, 0.1)?)?);
    assert_eq!((tube.lumps()?.count()?, tube.is_solid()?), (1, true));
    // Two tubes of 1 cm that end in the corner share a quarter of the space where two crossing tubes meet (16 r^3 / 3
    // for whole ones), and a quarter of the ball is outside of both. Where round surfaces cross, `body` promises a
    // volume to a millionth part.
    let volume = 2.0 * PI * 0.01 - 4.0 / 3.0 * 0.001 + PI / 3.0 * 0.001;
    assert!((tube.volume()? / volume - 1.0).abs() < 1e-6, "{} instead of {volume}", tube.volume()?);
    Ok(())
}

/// The sides of two rods of one size through each other touch in two points. As one body both have exact borders. For what
/// they have in common the kernel does not find them at some angles, such as almost, but not quite, a right one. The report
/// says it.
#[test]
fn a_border_that_only_the_triangles_know_is_told() -> Result<()> {
    let (sin, cos) = 89.9f64.to_radians().sin_cos();
    let maker_and_rods = || -> Result<_> {
        let (app, _) = empty()?;
        let maker = TemporaryBRepManager::get(&app)?;
        // The points where they touch lie at (0.36, 0.48, 0.8), at which no facet of a rod begins
        let rod = |x: f64, y: f64, z: f64, from: f64, to: f64| {
            let at = |t: f64| Point3D::create(t * x, t * y, t * z);
            maker.create_cylinder_or_cone(&at(from)?, 1.0, &at(to)?, 1.0)
        };
        let one = rod(0.8, -0.6, 0.0, -2.2, 2.2)?;
        let two = rod(0.8 * cos + 0.48 * sin, -0.6 * cos + 0.64 * sin, -0.6 * sin, -2.3, 2.1)?;
        Ok((app, maker, one, two))
    };
    let common = 16.0 / (3.0 * sin);
    let (app, maker, one, two) = maker_and_rods()?;
    let both = one.volume()? + two.volume()?;
    assert!(maker.boolean_operation(&one, &two, BooleanTypes::UnionBooleanType)?);
    assert!((one.volume()? / (both - common) - 1.0).abs() < 1e-6, "{}, not {}", one.volume()?, both - common);
    assert_eq!(app.report()?.assumed, [""; 0]);

    let (app, maker, one, two) = maker_and_rods()?;
    assert!(maker.boolean_operation(&one, &two, BooleanTypes::IntersectionBooleanType)?);
    let said = "a border between faces that hardly cross, or lie on each other, runs as their triangles cross";
    assert_eq!(app.report()?.assumed, [said]);
    Ok(())
}

/// Ellipses of 2 x 1 cm, 2 cm high. The longer radius may be the one that Fusion calls the minor one.
#[test]
fn cylinders_over_an_ellipse() -> Result<()> {
    let (app, _) = empty()?;
    let maker = TemporaryBRepManager::get(&app)?;
    let (from, to) = (Point3D::create(0.0, 0.0, 0.0)?, Point3D::create(0.0, 0.0, 2.0)?);
    let along = Vector3D::create(3.0, 0.0, 0.0)?;
    for (major, minor) in [(2.0, 1.0), (1.0, 2.0), (1.0, 1.0)] {
        let body = maker.create_elliptical_cylinder_or_cone(&from, major, minor, &to, major, &along)?;
        assert!((body.volume()? / (2.0 * PI * major * minor) - 1.0).abs() < 1e-6, "{}", body.volume()?);
        let far = xyz(&body.bounding_box()?.max_point()?)?;
        assert!(far.iter().zip([major, minor, 2.0]).all(|(a, b)| (a - b).abs() < 2.1e-4), "{far:?}");
        assert_eq!(body.faces()?.count()?, 3);
    }
    let along_itself =
        maker.create_elliptical_cylinder_or_cone(&from, 2.0, 1.0, &to, 2.0, &Vector3D::create(0.0, 0.0, 1.0)?);
    assert_eq!(along_itself.unwrap_err().fault, Fault::Refused);
    // A cone keeps the shape of its ellipse: at the top it is 1 x 0.5 cm.
    let cone = maker.create_elliptical_cylinder_or_cone(&from, 2.0, 1.0, &to, 1.0, &along)?;
    assert!((cone.volume()? / (PI * 7.0 / 3.0) - 1.0).abs() < 1e-6, "{}", cone.volume()?);
    assert_eq!(cone.faces()?.count()?, 3);
    Ok(())
}
