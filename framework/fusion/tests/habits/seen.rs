// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A body inside of two occurrences. A way to it may begin in the root, in the part around it, or there may be none.

use super::*;
use design::OccurrenceId;
use num::{Matrix, Vec3};
use std::f64::consts::FRAC_PI_2;

fn moved(x: f64) -> Result<Matrix3D> {
    let matrix = Matrix3D::create()?;
    matrix.set_translation(&Vector3D::create(x, 0.0, 0.0)?)?;
    Ok(matrix)
}

/// Where a body begins, for the one who sees it.
fn low(body: &BRepBody) -> Result<[f64; 3]> {
    corner(&body.bounding_box()?.min_point()?)
}

fn corner(point: &Point3D) -> Result<[f64; 3]> {
    Ok(xyz(point)?.map(|x| (x * 1e9).round() / 1e9 + 0.0))
}

/// What there is of a body, in cubic centimetres.
fn left(body: &BRepBody) -> Result<f64> {
    Ok((body.volume()? * 1e6).round() / 1e6)
}

/// The outer part stands at 5 cm of the root and the inner one at 2 cm of the outer one.
struct Parts {
    outer: Occurrence,
    inner: Occurrence,
}

impl Parts {
    fn new(root: &Component) -> Result<Parts> {
        let outer = root.occurrences()?.add_new_component(&moved(5.0)?)?;
        let inner = outer.component()?.occurrences()?.add_new_component(&moved(2.0)?)?;
        Ok(Parts { outer, inner })
    }

    /// A new block of 3 x 1 x 1 cm that begins where the inner part does: as itself, seen from the outer part and seen
    /// from the root.
    fn block(&self) -> Result<[BRepBody; 3]> {
        let own = body(&self.inner.component()?, [0.0, 0.0, 3.0, 1.0], 1.0)?;
        let from_outer = own.create_for_assembly_context(&self.inner)?;
        let from_root = from_outer.create_for_assembly_context(&self.outer)?;
        Ok([own, from_outer, from_root])
    }

    /// The outer part stands a second time, at 50 cm of the root.
    fn once_more(&self, app: &App) -> Result<()> {
        app.change(|session| {
            let outer = session.occurrence(OccurrenceId(0))?.component;
            let place = Matrix { origin: Vec3::new(500.0, 0.0, 0.0), ..Matrix::IDENTITY };
            session.add_occurrence(session.root(), outer, place).map(|_| ())
        })
    }
}

/// Box, points, faces and a copy without a component all count from where the way begins.
#[test]
fn a_body_answers_from_where_the_way_to_it_begins() -> Result<()> {
    let (app, root) = empty()?;
    let maker = TemporaryBRepManager::get(&app)?;
    let base = root.features()?.base_features()?.add()?;
    for (seen, x) in Parts::new(&root)?.block()?.iter().zip([0.0, 2.0, 7.0]) {
        assert_eq!(low(seen)?, [x, 0.0, 0.0]);
        let inside = |x| seen.point_containment(&Point3D::create(x, 0.5, 0.5)?);
        assert_eq!(inside(x + 0.5)?, PointContainment::PointInsidePointContainment);
        assert_eq!(inside(x - 0.5)?, PointContainment::PointOutsidePointContainment);

        let mut lefts = 0;
        for face in seen.faces()?.all()? {
            let point = face.point_on_face()?;
            let (known, normal) = face.evaluator()?.get_normal_at_point(&point)?;
            assert!(known);
            if normal.x()? < -0.5 {
                lefts += 1;
                assert!((point.x()? - x).abs() < 1e-9);
                assert_eq!(corner(&face.bounding_box()?.max_point()?)?, [x, 1.0, 1.0]);
                assert_eq!(corner(&face.edges()?.item(0)?.bounding_box()?.max_point()?)?[0], x);
            }
        }
        assert_eq!(lefts, 1);

        let copy = maker.copy(seen)?;
        assert_eq!(low(&copy)?, [x, 0.0, 0.0]);
        // In a component it keeps these numbers.
        assert_eq!(low(&root.b_rep_bodies()?.add(&copy, Some(&base))?)?, [x, 0.0, 0.0]);

        let bar = maker.copy(&body(&root, [-1.0, 0.0, x + 1.0, 1.0], 1.0)?)?;
        assert!(maker.boolean_operation(&bar, seen, BooleanTypes::DifferenceBooleanType)?);
        assert_eq!(left(&bar)?, x + 1.0);
    }
    Ok(())
}

/// A quarter of a cylinder with a radius of 1 cm, 3 cm high.
fn quarter(component: &Component) -> Result<BRepBody> {
    let sketch = component.sketches()?.add(&component.x_y_construction_plane()?, None)?;
    let (curves, at) = (sketch.sketch_curves()?, |x| Point3D::create(x, 0.0, 0.0));
    let bottom = curves.sketch_lines()?.add_by_two_points(&at(0.0)?, &at(1.0)?)?;
    let (centre, tip) = (bottom.start_sketch_point()?, bottom.end_sketch_point()?);
    let arc = curves.sketch_arcs()?.add_by_center_start_sweep(&centre, &tip, FRAC_PI_2)?;
    curves.sketch_lines()?.add_by_two_points(&arc.end_sketch_point()?, &centre)?;
    extrude(component, &sketch.profiles()?.item(0)?, 3.0, NewBodyFeatureOperation, None)?.bodies()?.item(0)
}

/// The quarter in a part that is turned by a quarter around z and stands at
/// 5 cm of the root: its corners, edges, surfaces and centres.
#[test]
fn corners_curves_and_surfaces_stand_where_they_are_seen() -> Result<()> {
    let (_, root) = empty()?;
    let place = Matrix3D::create()?;
    place.set_to_rotation(FRAC_PI_2, &Vector3D::create(0.0, 0.0, 1.0)?, &Point3D::create(0.0, 0.0, 0.0)?)?;
    place.set_translation(&Vector3D::create(5.0, 0.0, 0.0)?)?;
    let part = root.occurrences()?.add_new_component(&place)?;
    let own = quarter(&part.component()?)?;
    let seen = own.create_for_assembly_context(&part)?;
    // What stands at x, y in the part stands at 5 - y, x in the root.
    let outwards = |[x, y, z]: [f64; 3]| [5.0 - y, x, z];
    let near = |found: &Point3D, wanted: [f64; 3]| -> Result<()> {
        let found = xyz(found)?;
        assert!(found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-12), "{found:?} is not {wanted:?}");
        Ok(())
    };

    let (mut arcs, mut round) = (0, 0);
    for (edge, own) in seen.edges()?.all()?.iter().zip(own.edges()?.all()?) {
        near(&edge.start_vertex()?.geometry()?, outwards(xyz(&own.start_vertex()?.geometry()?)?))?;
        near(&edge.end_vertex()?.geometry()?, outwards(xyz(&own.end_vertex()?.geometry()?)?))?;
        let (curve, own) = (edge.geometry()?, own.geometry()?);
        assert_eq!(curve.curve_type()?, own.curve_type()?);
        if let (Some(arc), Some(own)) = (Arc3D::cast(&curve), Arc3D::cast(&own)) {
            arcs += 1;
            near(&arc.center()?, outwards(xyz(&own.center()?)?))?;
            near(&arc.start_point()?, outwards(xyz(&own.start_point()?)?))?;
            assert_eq!(arc.radius()?, own.radius()?);
        }
    }
    for (face, own) in seen.faces()?.all()?.iter().zip(own.faces()?.all()?) {
        near(&face.centroid()?, outwards(xyz(&own.centroid()?)?))?;
        let surface = face.geometry()?;
        assert_eq!(surface.surface_type()?, own.geometry()?.surface_type()?);
        if let Some(cylinder) = Cylinder::cast(&surface) {
            round += 1;
            let origin = xyz(&cylinder.origin()?)?;
            assert!((origin[0] - 5.0).abs() < 1e-12 && origin[1].abs() < 1e-12, "{origin:?}");
            assert_eq!(cylinder.radius()?, 1.0);
        }
    }
    assert_eq!((arcs, round), (2, 1));
    Ok(())
}

/// Bars in the root and in the outer part are cut by the block, which begins at 7 cm of the root and at 2 cm of the outer part.
#[test]
fn a_combine_takes_the_tool_from_its_place_in_space() -> Result<()> {
    let (app, root) = empty()?;
    let parts = Parts::new(&root)?;
    let tools = parts.block()?;
    let cut = |target: &BRepBody, tool: &BRepBody| -> Result<CombineFeature> {
        let combines = root.features()?.combine_features()?;
        let input = combines.create_input(target, &all_of(&[tool.clone()])?)?;
        input.set_operation(CutFeatureOperation)?;
        input.set_is_keep_tool_bodies(true)?;
        combines.add(&input)
    };
    let outer = parts.outer.component()?;
    for tool in &tools {
        let bar = body(&root, [0.0, 0.0, 10.0, 1.0], 1.0)?;
        cut(&bar, tool)?;
        assert_eq!(left(&bar)?, 7.0);
        // The target as itself, and seen from the root.
        for seen in [false, true] {
            let bar = body(&outer, [0.0, 0.0, 5.0, 1.0], 1.0)?;
            let target = if seen { bar.create_for_assembly_context(&parts.outer)? } else { bar.clone() };
            cut(&target, tool)?;
            assert_eq!(left(&bar)?, 2.0);
        }
    }

    parts.once_more(&app)?;
    let bar = body(&root, [0.0, 0.0, 10.0, 1.0], 1.0)?;
    for tool in &tools[..2] {
        let error = cut(&bar, tool).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);
        assert!(error.text.contains("has several places"), "{}", error.text);
    }
    cut(&bar, &tools[2])?;
    assert_eq!(left(&bar)?, 7.0);
    Ok(())
}

/// Another part at 1 cm of the root and one at 4 cm of the outer part take the copies too.
#[test]
fn copies_stay_in_their_place_in_space() -> Result<()> {
    let (app, root) = empty()?;
    let parts = Parts::new(&root)?;
    let outer = parts.outer.component()?;
    let beside = root.occurrences()?.add_new_component(&moved(1.0)?)?;
    let within = outer.occurrences()?.add_new_component(&moved(4.0)?)?;
    let within_from_root = within.create_for_assembly_context(&parts.outer)?.expect("it is in the outer part");
    let paste = |home: &Component, body: &BRepBody| -> Result<[f64; 3]> {
        low(&home.features()?.copy_paste_bodies()?.add(body)?.bodies()?.item(0)?)
    };
    for number in 0..3 {
        let fresh = || -> Result<BRepBody> { Ok(parts.block()?[number].clone()) };
        let seen = fresh()?;
        assert_eq!((paste(&root, &seen)?, paste(&outer, &seen)?), ([7.0, 0.0, 0.0], [2.0, 0.0, 0.0]));

        // Into a component, and into an occurrence, whose copy is seen as the occurrence is.
        for (copy, x) in [
            (seen.copy_to_component(&root)?, 7.0),
            (seen.copy_to_component(&outer)?, 2.0),
            (seen.copy_to_component(&beside)?, 7.0),
            (seen.copy_to_component(&within)?, 2.0),
            (seen.copy_to_component(&within_from_root)?, 7.0),
            (fresh()?.move_to_component(&root)?, 7.0),
            (fresh()?.move_to_component(&outer)?, 2.0),
            (fresh()?.move_to_component(&beside)?, 7.0),
            (fresh()?.move_to_component(&within)?, 2.0),
            (fresh()?.move_to_component(&within_from_root)?, 7.0),
        ] {
            assert_eq!(low(&copy)?, [x, 0.0, 0.0]);
        }
    }

    let tools = parts.block()?;
    parts.once_more(&app)?;
    let before = root.b_rep_bodies()?.count()?;
    for seen in &tools[..2] {
        for error in [
            paste(&root, seen).unwrap_err(),
            seen.copy_to_component(&root).unwrap_err(),
            seen.move_to_component(&root).unwrap_err(),
        ] {
            assert_eq!(error.fault, Fault::Refused);
            assert!(error.text.contains("has several places"), "{}", error.text);
        }
    }
    assert_eq!(root.b_rep_bodies()?.count()?, before);
    // These ways say enough.
    assert_eq!(low(&tools[1].copy_to_component(&outer)?)?, [2.0, 0.0, 0.0]);
    assert_eq!(low(&tools[2].move_to_component(&root)?)?, [7.0, 0.0, 0.0]);
    Ok(())
}
