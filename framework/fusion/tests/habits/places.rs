// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where planes, axes, sketches and occurrences stand.

use super::*;
use num::{Matrix, Vec3};

fn text(value: &str) -> Result<ValueInput> {
    ValueInput::create_by_string(value)
}

/// Origin, x and y of a sketch, in centimetres.
fn place(sketch: &Sketch) -> Result<[[f64; 3]; 3]> {
    let origin = xyz(&sketch.origin()?)?;
    let [x, y] = [sketch.x_direction()?, sketch.y_direction()?];
    let axes = [origin, [x.x()?, x.y()?, x.z()?], [y.x()?, y.y()?, y.z()?]];
    // Without -0.0.
    Ok(axes.map(|v| v.map(|x| (x * 1e9).round() / 1e9 + 0.0)))
}

pub(super) fn moved(x: f64, y: f64, z: f64) -> Result<Matrix3D> {
    let matrix = Matrix3D::create()?;
    matrix.set_translation(&Vector3D::create(x, y, z)?)?;
    Ok(matrix)
}

/// The number of the highest face of a block. A body has the same faces wherever it is seen.
fn top(block: &BRepBody) -> Result<usize> {
    let heights = block.faces()?.all()?.iter().map(|face| face.point_on_face()?.z()).collect::<Result<Vec<_>>>()?;
    Ok((0..heights.len()).max_by(|a, b| heights[*a].total_cmp(&heights[*b])).expect("a block has faces"))
}

/// Fusion's own numbers from a recorded build: an offset of -72.2 cm from the YZ plane.
#[test]
fn a_plane_beside_another_one() -> Result<()> {
    let (_, root) = empty()?;
    let planes = root.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_offset(&root.y_z_construction_plane()?, &ValueInput::create_by_real(-72.2)?)?;
    let plane = planes.add(&input)?;
    assert_eq!((plane.name()?, planes.item_by_name("Plane1")?), ("Plane1".into(), Some(plane.clone())));
    let sketch = root.sketches()?.add(&plane, None)?;
    assert_eq!(place(&sketch)?, [[-72.2, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]);
    Ok(())
}

/// A plate 2 cm high in one part, and a plane 0.5 cm above it in a second part inside the first one. Both parts stand in the
/// same place, away from the root.
#[test]
fn a_plane_on_a_face_of_another_component() -> Result<()> {
    let (_, root) = empty()?;
    let outer = root.occurrences()?.add_new_component(&moved(7.0, 0.0, 1.0)?)?;
    let inner = outer.component()?.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let plate = body(&outer.component()?, [1.0, 1.0, 4.0, 3.0], 2.0)?;
    let home = inner.component()?;
    let (top, seen) = (top(&plate)?, outer.b_rep_bodies()?.item(0)?);
    for plate in [plate, seen] {
        let input = home.construction_planes()?.create_input(None)?;
        input.set_by_offset(&plate.faces()?.item(top)?, &ValueInput::create_by_real(0.5)?)?;
        let sketch = home.sketches()?.add(&home.construction_planes()?.add(&input)?, None)?;
        assert_eq!(place(&sketch)?, [[0.0, 0.0, 2.5], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    }
    Ok(())
}

/// The part is turned by a quarter to the left and stands at (10, 0, 0): its x is the y of the root.
pub(super) fn turned_part(root: &Component) -> Result<Occurrence> {
    let matrix = moved(10.0, 0.0, 0.0)?;
    let y = Vector3D::create(0.0, 1.0, 0.0)?;
    let back = Vector3D::create(-1.0, 0.0, 0.0)?;
    matrix.set_with_coordinate_system(
        &matrix.translation()?.as_point()?,
        &y,
        &back,
        &Vector3D::create(0.0, 0.0, 1.0)?,
    )?;
    root.occurrences()?.add_new_component(&matrix)
}

#[test]
fn points_and_lines_of_a_component_in_another_place() -> Result<()> {
    let (_, root) = empty()?;
    let part = turned_part(&root)?;
    let sides = sketch(&part.component()?, &[[1.0, 2.0, 4.0, 4.0]])?.sketch_curves()?.sketch_lines()?;
    let (line, next) = (sides.item(0)?, sides.item(1)?);
    let planes = root.construction_planes()?;

    // (1, 2), (4, 2) and (4, 4) of the part are (8, 1), (8, 4) and (6, 4) of the root.
    let input = planes.create_input(None)?;
    input.set_by_three_points(&line.start_sketch_point()?, &line.end_sketch_point()?, &next.end_sketch_point()?)?;
    let through = root.sketches()?.add(&planes.add(&input)?, None)?;
    // The line runs along +y of the root, and y of the plane would then point along -x: both are turned over (assumed).
    assert_eq!(place(&through)?, [[8.0, 1.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]]);

    // Halfway along the first side, with the normal along it: +y of the root.
    let input = planes.create_input(None)?;
    input.set_by_distance_on_path(&line, &ValueInput::create_by_real(0.5)?)?;
    let across = place(&root.sketches()?.add(&planes.add(&input)?, None)?)?;
    let [x, y] = [across[1], across[2]];
    assert_eq!(across[0], [8.0, 2.5, 0.0]);
    assert_eq!(x[2] * y[0] - x[0] * y[2], 1.0, "the normal is x cross y");

    // The XY plane, turned upright around that side.
    let input = planes.create_input(None)?;
    input.set_by_angle(&line, &text("90 deg")?, &root.x_y_construction_plane()?)?;
    let [origin, x, y] = place(&root.sketches()?.add(&planes.add(&input)?, None)?)?;
    let normal = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
    assert_eq!((origin[0], normal), (8.0, [1.0, 0.0, 0.0]));
    Ok(())
}

/// A design whose shape in Fusion is known draws the slot above a hole for a magnet on a plane beside the lower face of
/// the foot: from half a slot along +x and half a slot against y of the hole's centre, along +x and +y of the sketch.
/// The slot lies around the hole only when these are -x and +y of the space.
#[test]
fn a_sketch_beside_a_face_that_looks_down_runs_against_x() -> Result<()> {
    let (_, root) = empty()?;
    let block = body(&root, [0.0, 0.0, 4.0, 4.0], 2.0)?;
    let faces = block.faces()?.all()?;
    let heights = faces.iter().map(|face| face.point_on_face()?.z()).collect::<Result<Vec<_>>>()?;
    let lowest = (0..faces.len()).min_by(|a, b| heights[*a].total_cmp(&heights[*b])).expect("a block has faces");
    let input = root.construction_planes()?.create_input(None)?;
    input.set_by_offset(&faces[lowest], &ValueInput::create_by_real(-0.24)?)?;
    let sketch = root.sketches()?.add(&root.construction_planes()?.add(&input)?, None)?;
    assert_eq!(place(&sketch)?, [[0.0, 0.0, 0.24], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);

    let (slot, hole) = ([0.65, 0.3], [0.775, 0.775]);
    let corner = Point3D::create(hole[0] + slot[0] / 2.0, hole[1] - slot[1] / 2.0, 0.0)?;
    let start = sketch.model_to_sketch_space(&corner)?;
    let end = sketch.sketch_to_model_space(&Point3D::create(start.x()? + slot[0], start.y()? + slot[1], 0.0)?)?;
    let middle = [(corner.x()? + end.x()?) / 2.0, (corner.y()? + end.y()?) / 2.0];
    assert!((middle[0] - hole[0]).abs() < 1e-12 && (middle[1] - hole[1]).abs() < 1e-12, "{middle:?}");
    Ok(())
}

/// The face lies where it lies, but nobody knows where Fusion begins to count on it.
#[test]
fn a_plane_on_a_face_in_another_place_is_not_guessed() -> Result<()> {
    let (_, root) = empty()?;
    let part = turned_part(&root)?;
    let plate = body(&part.component()?, [1.0, 1.0, 4.0, 3.0], 2.0)?;
    let planes = root.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_offset(&plate.faces()?.item(top(&plate)?)?, &ValueInput::create_by_real(0.0)?)?;
    let error = planes.add(&input).unwrap_err();
    assert_eq!(error.fault, Fault::Missing);
    assert!(error.text.contains("a component that stands in another place"), "{}", error.text);
    assert_eq!(planes.item_by_name("Plane1")?, None);
    Ok(())
}

#[test]
fn a_plane_through_three_points() -> Result<()> {
    let (_, root) = empty()?;
    let points = root.sketches()?.add(&root.x_y_construction_plane()?, None)?.sketch_points()?;
    let point = |x, y| points.add(&Point3D::create(x, y, 0.0)?);
    let through = |third: SketchPoint| {
        let input = root.construction_planes()?.create_input(None)?;
        input.set_by_three_points(&point(1.0, 1.0)?, &point(1.0, 3.0)?, &third)?;
        place(&root.sketches()?.add(&root.construction_planes()?.add(&input)?, None)?)
    };
    // It begins in the first point and x leads to the second.
    assert_eq!(through(point(2.0, 1.0)?)?, [[1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]);
    // With the third point on the other side y would point along -x. Then both axes are turned over, as on every plane
    // that is made. No file of Fusion shows it for a plane through points.
    assert_eq!(through(point(0.0, 1.0)?)?, [[1.0, 1.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]]);
    Ok(())
}

#[test]
fn an_input_without_a_definition_is_refused() -> Result<()> {
    let (_, root) = empty()?;
    let planes = root.construction_planes()?;
    assert_eq!(planes.add(&planes.create_input(None)?).unwrap_err().fault, Fault::Refused);
    let axes = root.construction_axes()?;
    assert_eq!(axes.add(&axes.create_input(None)?).unwrap_err().fault, Fault::Refused);
    assert_eq!(planes.item_by_name("Plane1")?, None);
    Ok(())
}

/// On a flat face z leads out of the body and the origin is the one of the component, moved straight onto the face.
#[test]
fn a_sketch_on_a_face() -> Result<()> {
    let (_, root) = empty()?;
    let block = body(&root, [1.0, 2.0, 4.0, 4.0], 0.5)?;
    let mut seen = Vec::new();
    for face in block.faces()?.all()? {
        seen.push(place(&root.sketches()?.add(&face, None)?)?);
    }
    let expected = [
        [[0.0, 0.0, 0.5], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        [[0.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        [[4.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.0, 4.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.0, 2.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    ];
    assert_eq!(seen.len(), 6);
    for side in expected {
        assert!(seen.contains(&side), "{side:?} is not in {seen:#?}");
    }
    let error = root.sketches()?.add(&block, None).unwrap_err();
    assert_eq!(error.text, "a sketch needs a planar face or plane");
    Ok(())
}

/// The edges of the face are in the sketch from the beginning, so a circle on it leaves a ring as well as a disc.
#[test]
fn a_sketch_on_a_face_begins_with_its_edges() -> Result<()> {
    let (_, root) = empty()?;
    let block = body(&root, [1.0, 2.0, 5.0, 4.0], 0.5)?;
    let sketch = root.sketches()?.add(&block.faces()?.item(top(&block)?)?, None)?;
    let curves = sketch.sketch_curves()?;
    // The origin and the four corners.
    let count = (curves.count()?, curves.sketch_lines()?.count()?, sketch.sketch_points()?.count()?);
    assert_eq!(count, (4, 4, 5));
    let sizes = || -> Result<Vec<f64>> {
        let parts = sketch.profiles()?.all()?;
        let size = |part: &Profile| part.area_properties(CalculationAccuracy::LowCalculationAccuracy)?.area();
        parts.iter().map(|part| Ok((size(part)? * 1e6).round() / 1e6)).collect()
    };
    assert_eq!(sizes()?, [8.0]);
    curves.sketch_circles()?.add_by_center_radius(&Point3D::create(3.0, 3.0, 0.0)?, 0.5)?;
    assert_eq!(sizes()?, [0.785398, 7.214602]);

    // The ring is cut away and the disc stays.
    extrude(&root, &sketch.profiles()?.item(1)?, -0.25, CutFeatureOperation, Some(&[block.clone()]))?;
    assert!((block.volume()? - (4.0 - 0.25 * 7.214601836602551)).abs() < 1e-9, "{}", block.volume()?);
    Ok(())
}

#[test]
fn an_occurrence_stands_where_its_matrix_puts_it() -> Result<()> {
    let (_, root) = empty()?;
    let case = root.occurrences()?.add_new_component(&moved(10.0, 0.0, 0.0)?)?;
    let component = case.component()?;
    component.set_name("Case")?;
    assert_eq!(case.name()?, "Case:1");
    let block = body(&component, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    // The body itself answers in the coordinates of its component, the one in the occurrence in those of the root.
    let seen = case.b_rep_bodies()?.item(0)?;
    assert_eq!((block.name()?, seen.name()?), ("Body1".to_string(), "Body1".to_string()));
    let low = |body: &BRepBody| xyz(&body.bounding_box()?.min_point()?);
    assert_eq!((low(&block)?, low(&seen)?), ([0.0; 3], [10.0, 0.0, 0.0]));
    let inside = seen.point_containment(&Point3D::create(10.5, 0.5, 0.5)?)?;
    assert_eq!(inside, PointContainment::PointInsidePointContainment);
    assert_eq!(root.b_rep_bodies()?.count()?, 0);
    Ok(())
}

/// Fusion's own words for this error.
#[test]
fn only_an_occurrence_seen_from_the_root_can_be_moved() -> Result<()> {
    let (app, root) = empty()?;
    let outer = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let inner = outer.component()?.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let error = inner.set_transform2(&moved(1.0, 0.0, 0.0)?).unwrap_err();
    assert_eq!(error.text, "transform overrides can only be set on Occurrence proxy from root component");
    assert_eq!(app.report()?.refused.len(), 1);

    let seen = inner.create_for_assembly_context(&outer)?.expect("the inner one is in the outer one");
    seen.set_transform2(&moved(1.0, 0.0, 0.0)?)?;
    outer.set_transform2(&moved(0.0, 5.0, 0.0)?)?;
    let at = seen.transform2()?.translation()?;
    assert_eq!([at.x()?, at.y()?, at.z()?], [1.0, 5.0, 0.0]);
    Ok(())
}

/// A body is measured against the Z axis, both seen through the same occurrence.
#[test]
fn an_axis_seen_through_an_occurrence() -> Result<()> {
    let (_, root) = empty()?;
    let outer = root.occurrences()?.add_new_component(&moved(1.0, 0.0, 0.0)?)?;
    let inner = outer.component()?.occurrences()?.add_new_component(&moved(0.0, 2.0, 0.0)?)?;
    let axis = inner.component()?.z_construction_axis()?;
    let seen = axis.create_for_assembly_context(&inner)?;
    assert_eq!((seen.name()?, seen.is_valid()?), ("Z".to_string(), true));
    assert!(seen != axis && seen == axis.create_for_assembly_context(&inner)?);
    let from_root = inner.create_for_assembly_context(&outer)?.expect("the inner one is in the outer one");
    let from_root = axis.create_for_assembly_context(&from_root)?;
    assert!(from_root != seen && from_root == seen.create_for_assembly_context(&outer)?);

    let error = axis.create_for_assembly_context(&outer).unwrap_err();
    assert_eq!((error.fault, error.text.as_str()), (Fault::Refused, "Z does not stand in Component1:1"));
    // What is built around it stands where the occurrence puts it.
    let planes = root.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_angle(&from_root, &ValueInput::create_by_real(0.0)?, &root.x_z_construction_plane()?)?;
    let upright = root.sketches()?.add(&planes.add(&input)?, None)?;
    assert_eq!(place(&upright)?[0][1], 2.0);
    Ok(())
}

/// The XZ plane of a component, turned by a quarter around an axis: origin, x and y of a sketch on it.
fn turned_around(axis: &ConstructionAxis, home: &Component) -> Result<[[f64; 3]; 3]> {
    let planes = home.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_angle(axis, &text("90 deg")?, &home.x_z_construction_plane()?)?;
    place(&home.sketches()?.add(&planes.add(&input)?, None)?)
}

/// The axis goes through (1, 2) of the root and through (0, 2) of the outer part, whichever way it is seen: alone, from the
/// outer part, or from the root. The XZ plane is first moved onto it, then its origin, 1 cm to the left of the axis or on
/// it, turns to the left around it. The axes are those that `design::plane_at_angle` assumes for this plane.
#[test]
fn a_plane_around_an_axis_inside_of_two_occurrences() -> Result<()> {
    let (app, root) = empty()?;
    let outer = root.occurrences()?.add_new_component(&moved(1.0, 0.0, 0.0)?)?;
    let inner = outer.component()?.occurrences()?.add_new_component(&moved(0.0, 2.0, 0.0)?)?;
    let own = inner.component()?.z_construction_axis()?;
    let from_outer = own.create_for_assembly_context(&inner)?;
    let from_root = from_outer.create_for_assembly_context(&outer)?;
    let [x, y] = [[0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
    for axis in [&own, &from_outer, &from_root] {
        assert_eq!(turned_around(axis, &root)?, [[1.0, 1.0, 0.0], x, y]);
        assert_eq!(turned_around(axis, &outer.component()?)?, [[0.0, 2.0, 0.0], x, y]);
    }

    // With a second outer part, only a path from the root says which axis the root means.
    app.change(|session| {
        let outer = session.occurrence(design::OccurrenceId(0))?.component;
        session.add_occurrence(session.root(), outer, Matrix { origin: Vec3::new(50.0, 0.0, 0.0), ..Matrix::IDENTITY })
    })?;
    assert_eq!(turned_around(&from_outer, &outer.component()?)?, [[0.0, 2.0, 0.0], x, y]);
    assert_eq!(turned_around(&from_root, &root)?, [[1.0, 1.0, 0.0], x, y]);
    for axis in [&own, &from_outer] {
        let error = turned_around(axis, &root).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);
        assert!(error.text.contains("has several places"), "{}", error.text);
    }
    Ok(())
}

/// One component in two places: both show the same body, and a change is seen in both.
#[test]
fn a_component_stands_in_two_places() -> Result<()> {
    let (_, root) = empty()?;
    let first = root.occurrences()?.add_new_component(&moved(1.0, 0.0, 0.0)?)?;
    let part = first.component()?;
    let second = root.occurrences()?.add_existing_component(&part, &moved(5.0, 2.0, 0.0)?)?;
    body(&part, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    assert_eq!((root.occurrences()?.count()?, root.parent_design()?.all_components()?.count()?), (2, 2));
    assert_eq!((first.name()?, second.name()?), ("Component1:1".to_string(), "Component1:2".to_string()));
    assert_eq!(second.component()?, part);
    for (place, corner) in [(&first, [1.0, 0.0, 0.0]), (&second, [5.0, 2.0, 0.0])] {
        let found = xyz(&place.b_rep_bodies()?.item(0)?.bounding_box()?.min_point()?)?;
        assert!(found.iter().zip(corner).all(|(a, b)| (a - b).abs() < 1e-9), "{found:?} and not {corner:?}");
    }
    let error = part.occurrences()?.add_existing_component(&part, &Matrix3D::create()?).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    Ok(())
}

#[test]
fn deleting_an_occurrence() -> Result<()> {
    let (_, root) = empty()?;
    let case = root.occurrences()?.add_new_component(&Matrix3D::create()?)?;
    let component = case.component()?;
    body(&component, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    assert_eq!(root.parent_design()?.all_components()?.count()?, 2);
    assert!(case.delete_me()?);
    assert!(!case.is_valid()? && !component.is_valid()?);
    assert_eq!((root.occurrences()?.count()?, root.parent_design()?.all_components()?.count()?), (0, 1));
    Ok(())
}

/// What an extrusion of 1 cm2 reaches with each kind of extent: its lowest and its highest z.
#[test]
fn extents_of_an_extrusion() -> Result<()> {
    let (_, root) = empty()?;
    // Something for "through all" to pass: it ends at 3 cm.
    body(&root, [5.0, 5.0, 6.0, 6.0], 3.0)?;
    let extrudes = root.features()?.extrude_features()?;
    let profile = sketch(&root, &[[0.0, 0.0, 1.0, 1.0]])?.profiles()?.item(0)?;
    let distance = |cm: f64| DistanceExtentDefinition::create(&ValueInput::create_by_real(cm)?);
    let reaches = |fill: &dyn Fn(&ExtrudeFeatureInput) -> Result<bool>| -> Result<[f64; 2]> {
        let input = extrudes.create_input(&profile, NewBodyFeatureOperation)?;
        fill(&input)?;
        let space = extrudes.add(&input)?.bodies()?.item(0)?.bounding_box()?;
        Ok([space.min_point()?.z()?, space.max_point()?.z()?].map(|z| (z * 1e9).round() / 1e9))
    };
    use ExtentDirections::*;
    let one = |direction| {
        reaches(&|input| {
            let two = distance(2.0)?;
            input.set_one_side_extent(&two, direction, None)
        })
    };
    assert_eq!(one(PositiveExtentDirection)?, [0.0, 2.0]);
    assert_eq!(one(NegativeExtentDirection)?, [-2.0, 0.0]);
    assert_eq!(one(SymmetricExtentDirection)?, [-2.0, 2.0]);
    let two = reaches(&|input| {
        let (up, down) = (distance(2.0)?, distance(0.5)?);
        input.set_two_sides_extent(&up, &down, None, None)
    })?;
    assert_eq!(two, [-0.5, 2.0]);
    assert_eq!(reaches(&|input| input.set_symmetric_extent(&text("20 mm")?, true, None))?, [-1.0, 1.0]);
    assert_eq!(reaches(&|input| input.set_symmetric_extent(&text("20 mm")?, false, None))?, [-2.0, 2.0]);
    let raised = reaches(&|input| {
        let start = OffsetStartDefinition::create(&text("5 mm")?)?;
        input.set_start_extent(&start)?;
        input.set_distance_extent(false, &text("1 cm")?)
    })?;
    assert_eq!(raised, [0.5, 1.5]);
    let all = reaches(&|input| input.set_all_extent(PositiveExtentDirection))?;
    assert!(all[0] == 0.0 && all[1] > 3.0, "{all:?}");
    Ok(())
}

/// Both halves grow wider away from the sketch.
#[test]
fn a_symmetric_extrude_with_a_taper() -> Result<()> {
    let (_, root) = empty()?;
    let extrudes = root.features()?.extrude_features()?;
    let profile = sketch(&root, &[[0.0, 0.0, 1.0, 1.0]])?.profiles()?.item(0)?;
    let input = extrudes.create_input(&profile, NewBodyFeatureOperation)?;
    input.set_symmetric_extent(&text("20 mm")?, true, Some(&text("5 deg")?))?;
    let body = extrudes.add(&input)?.bodies()?.item(0)?;
    let end = 1.0 + 2.0 * 5f64.to_radians().tan();
    let half = (1.0 + end + end * end) / 3.0;
    assert!((body.volume()? - 2.0 * half).abs() < 1e-9, "{}", body.volume()?);
    let highest = body.bounding_box()?.max_point()?;
    assert!((highest.x()? - (1.0 + end) / 2.0).abs() < 1e-9 && (highest.z()? - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn an_axis_across_two_planes() -> Result<()> {
    let (app, root) = empty()?;
    let axes = root.construction_axes()?;
    let input = axes.create_input(None)?;
    input.set_by_two_planes(&root.x_y_construction_plane()?, &root.y_z_construction_plane()?)?;
    let axis = axes.add(&input)?;
    assert_eq!(axis.name()?, "Axis1");
    let along = app.read(|session| Ok(session.axes.last().map(|axis| axis.line.direction)))?;
    assert!(along.is_some_and(|d| d.cross(Vec3::Y).length() < 1e-12), "{along:?}");
    Ok(())
}

/// Designs look for the highest flat face this way. The middle of the face, or a place beside the hole that is there.
#[test]
fn a_point_on_a_face() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 10.0, 2.0], 1.0)?;
    let highest = || -> Result<[f64; 3]> {
        let points =
            plate.faces()?.all()?.iter().map(|face| xyz(&face.point_on_face()?)).collect::<Result<Vec<_>>>()?;
        Ok(points.into_iter().max_by(|a, b| a[2].total_cmp(&b[2])).unwrap())
    };
    let near = |found: [f64; 3], wanted: [f64; 3]| {
        assert!(found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-12), "{found:?} instead of {wanted:?}");
    };
    near(highest()?, [5.0, 1.0, 1.0]);
    // The middle is gone. The next ones to be looked at divide the box into five parts, and the first lies in a corner.
    block(&root, [4.0, 0.5, 6.0, 1.5], 1.0, CutFeatureOperation, None)?;
    near(highest()?, [2.0, 0.4, 1.0]);
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// Two parts, 3 cm apart, are held as they stand. The joint is a step of the history and goes with either part.
#[test]
fn an_as_built_joint_leaves_the_parts_where_they_are() -> Result<()> {
    let (_, root) = empty()?;
    let timeline = root.parent_design()?.timeline()?;
    let occurrences = root.occurrences()?;
    let first = occurrences.add_new_component(&moved(1.0, 0.0, 0.0)?)?;
    let second = occurrences.add_new_component(&moved(4.0, 0.0, 0.0)?)?;
    let steps = timeline.count()?;

    let joints = root.as_built_joints()?;
    let joint = joints.add(&joints.create_input(&first, &second, None)?)?;
    assert_eq!((joints.count()?, joints.item(0)?, root.joints()?.count()?), (1, joint.clone(), 0));
    assert_eq!((joint.occurrence_one()?, joint.occurrence_two()?), (Some(first.clone()), Some(second.clone())));
    let stands = |part: &Occurrence| part.transform2()?.translation()?.x();
    assert_eq!((stands(&first)?, stands(&second)?), (1.0, 4.0));
    assert_eq!(second.as_built_joints()?.all()?, [joint.clone()]);
    assert_eq!((timeline.count()?, timeline.item(steps)?.entity()?), (steps + 1, joint.base().clone()));

    let twice = joints.add(&joints.create_input(&first, &first, None)?).unwrap_err();
    assert_eq!((twice.fault, joints.count()?), (Fault::Refused, 1));
    second.delete_me()?;
    assert_eq!((joint.is_valid()?, joints.count()?), (false, 0));
    Ok(())
}

/// The normal of a face leads out of the body, on both ends of a plate and into a hole, also in a part that is turned.
#[test]
fn the_normal_of_a_face() -> Result<()> {
    let (app, root) = empty()?;
    let turned = Matrix3D::create()?;
    // A quarter around z takes x to y and y to -x.
    turned.set_with_coordinate_system(
        &Point3D::create(100.0, 0.0, 0.0)?,
        &Vector3D::create(0.0, 1.0, 0.0)?,
        &Vector3D::create(-1.0, 0.0, 0.0)?,
        &Vector3D::create(0.0, 0.0, 1.0)?,
    )?;
    let part = root.occurrences()?.add_new_component(&turned)?;
    let component = part.component()?;
    let plate = body(&component, [0.0, 0.0, 10.0, 4.0], 1.0)?;
    let round = component.sketches()?.add(&component.x_y_construction_plane()?, None)?;
    round.sketch_curves()?.sketch_circles()?.add_by_center_radius(&Point3D::create(5.0, 2.0, 0.0)?, 1.0)?;
    let bodies = [plate.clone()];
    extrude(&component, &round.profiles()?.item(0)?, 1.0, CutFeatureOperation, Some(&bodies))?;

    let seen = part.b_rep_bodies()?.item(0)?;
    let (mut flat, mut round) = (Vec::new(), 0);
    for (own, seen) in plate.faces()?.all()?.iter().zip(seen.faces()?.all()?) {
        let point = own.point_on_face()?;
        let (is_there, normal) = own.evaluator()?.get_normal_at_point(&point)?;
        let there = seen.point_on_face()?;
        let (is_seen, turned) = seen.evaluator()?.get_normal_at_point(&there)?;
        assert!(is_there && is_seen);
        let [x, y, z] = xyz(&point)?;
        near(xyz(&there)?, [100.0 - y, x, z]);
        let [nx, ny, nz] = [normal.x()?, normal.y()?, normal.z()?];
        near([turned.x()?, turned.y()?, turned.z()?], [-ny, nx, nz]);
        if Cylinder::cast(&own.geometry()?).is_some() {
            near([nx, ny, nz], [5.0 - x, 2.0 - y, 0.0]);
            round += 1;
        } else {
            flat.push([nx, ny, nz].map(|part| part.round() as i32));
        }
    }
    flat.sort();
    let six = [[-1, 0, 0], [0, -1, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0], [1, 0, 0]];
    assert_eq!((&flat[..], round), (&six[..], 1));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

fn near(found: [f64; 3], wanted: [f64; 3]) {
    assert!(found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-9), "{found:?} instead of {wanted:?}");
}

/// Designs look at a face through a grid of its parameters: a plate of 10 by 4 cm with a hole of 2 cm, 1 cm thick.
#[test]
fn a_face_by_its_parameters() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 10.0, 4.0], 1.0)?;
    let round = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    round.sketch_curves()?.sketch_circles()?.add_by_center_radius(&Point3D::create(5.0, 2.0, 0.0)?, 1.0)?;
    extrude(&root, &round.profiles()?.item(0)?, 1.0, CutFeatureOperation, None)?;
    // How many of 21 by 21 places lie on each face, its lowest and its highest corner, and the same for its normals.
    let look = |face: &BRepFace| -> Result<(usize, [[f64; 3]; 4])> {
        let evaluator = face.evaluator()?;
        let range = evaluator.parametric_range()?;
        let (low, high) = (range.min_point()?, range.max_point()?);
        let at = |low: f64, high: f64, i: u32| low * (1.0 - f64::from(i) / 20.0) + high * f64::from(i) / 20.0;
        let mut count = 0;
        let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3], [f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for (i, j) in (0..=20).flat_map(|i| (0..=20).map(move |j| (i, j))) {
            let place = Point2D::create(at(low.x()?, high.x()?, i), at(low.y()?, high.y()?, j))?;
            if !evaluator.is_parameter_on_face(&place)? {
                continue;
            }
            count += 1;
            let ((_, point), (is_there, normal)) =
                (evaluator.get_point_at_parameter(&place)?, evaluator.get_normal_at_parameter(&place)?);
            assert!(is_there);
            let (point, normal) = (xyz(&point)?, [normal.x()?, normal.y()?, normal.z()?]);
            for axis in 0..3 {
                bounds[0][axis] = bounds[0][axis].min(point[axis]);
                bounds[1][axis] = bounds[1][axis].max(point[axis]);
                bounds[2][axis] = bounds[2][axis].min(normal[axis]);
                bounds[3][axis] = bounds[3][axis].max(normal[axis]);
            }
        }
        Ok((count, bounds))
    };
    let mut kinds = [0; 3];
    for face in plate.faces()?.all()? {
        let (count, [low, high, normal, other]) = look(&face)?;
        if Cylinder::cast(&face.geometry()?).is_some() {
            // Every fifth of the 21 places around lies on an axis.
            assert_eq!(count, 441);
            near(low, [4.0, 1.0, 0.0]);
            near(high, [6.0, 3.0, 1.0]);
            near(normal, [-1.0, -1.0, 0.0]);
            near(other, [1.0, 1.0, 0.0]);
            assert!((face.evaluator()?.area()? - 2.0 * std::f64::consts::PI).abs() < 1e-6);
            kinds[0] += 1;
            continue;
        }
        near(normal, other);
        if normal[2].abs() > 0.5 {
            // Steps of 0.5 and 0.2 cm. Inside the hole lie 9 places in each of three columns: it reaches 1 cm up and
            // down in the middle one and 0.866 cm in the others. What lies on its rim belongs to the face.
            assert_eq!(count, 441 - 27);
            near(low, [0.0, 0.0, low[2]]);
            near(high, [10.0, 4.0, low[2]]);
            near(normal, [0.0, 0.0, 2.0 * low[2] - 1.0]);
            kinds[1] += 1;
        } else {
            assert_eq!(count, 441);
            kinds[2] += 1;
        }
    }
    assert_eq!(kinds, [1, 2, 4]);
    assert_eq!(app.report()?, Default::default());
    // A plane goes on beside its face.
    let evaluator = plate.faces()?.item(0)?.evaluator()?;
    let far = Point2D::create(1e3, -1e3)?;
    assert!(!evaluator.is_parameter_on_face(&far)? && evaluator.get_point_at_parameter(&far)?.0);
    Ok(())
}

/// 14 mm are 1.4 cm to the last digit: a design looks for edges nearer than such a limit.
#[test]
fn a_point_comes_back_as_it_was_given() -> Result<()> {
    let (_, root) = empty()?;
    let points = root.sketches()?.add(&root.x_y_construction_plane()?, None)?.sketch_points()?;
    for x in [1.4, -1.4, 0.7, 2.3, 5.6] {
        assert_eq!(points.add(&Point3D::create(x, 0.0, 0.0)?)?.geometry()?.x()?, x);
    }
    Ok(())
}

/// A plate of 10 by 4 cm, 1 cm thick, with a hole of this radius around the origin.
fn plate_with_a_hole(component: &Component, radius: f64) -> Result<BRepBody> {
    let plate = body(component, [-5.0, -2.0, 5.0, 2.0], 1.0)?;
    let round = component.sketches()?.add(&component.x_y_construction_plane()?, None)?;
    round.sketch_curves()?.sketch_circles()?.add_by_center_radius(&Point3D::create(0.0, 0.0, 0.0)?, radius)?;
    let bodies = [plate.clone()];
    extrude(component, &round.profiles()?.item(0)?, 1.0, CutFeatureOperation, Some(&bodies))?;
    Ok(plate)
}

/// The designs of rings ask how far the bore is from its axis, both seen through the occurrence of the part.
#[test]
fn the_shortest_way_between_two_things() -> Result<()> {
    let (app, root) = empty()?;
    let turned = Matrix3D::create()?;
    // A quarter around z takes x to y and y to -x.
    turned.set_with_coordinate_system(
        &Point3D::create(100.0, 0.0, 3.0)?,
        &Vector3D::create(0.0, 1.0, 0.0)?,
        &Vector3D::create(-1.0, 0.0, 0.0)?,
        &Vector3D::create(0.0, 0.0, 1.0)?,
    )?;
    let part = root.occurrences()?.add_new_component(&turned)?;
    let component = part.component()?;
    let (plate, axis) = (plate_with_a_hole(&component, 1.0)?, component.z_construction_axis()?);
    let (plate_there, axis_there) =
        (plate.create_for_assembly_context(&part)?, axis.create_for_assembly_context(&part)?);
    let manager = Application::get(&app)?.measure_manager()?;
    let ask = |one: &dyn Fn() -> Result<MeasureResults>, wanted: f64| -> Result<[[f64; 3]; 2]> {
        let found = one()?;
        let ends = [xyz(&found.position_one()?)?, xyz(&found.position_two()?)?];
        let length = ends[0].iter().zip(ends[1]).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt();
        assert!((found.value()? - wanted).abs() < 1e-9, "{} instead of {wanted}", found.value()?);
        assert!((length - wanted).abs() < 1e-9, "{ends:?}");
        Ok(ends)
    };

    // The hole has a radius of 1 cm to the last digits, not that of its facets. The places are in the coordinates of
    // the root, and without an occurrence in those of the part.
    for (one, two, foot) in [(&plate_there, &axis_there, [100.0, 0.0]), (&plate, &axis, [0.0, 0.0])] {
        let [_, on_axis] = ask(&|| manager.measure_minimum_distance(one, two), 1.0)?;
        let [on_axis_first, _] = ask(&|| manager.measure_minimum_distance(two, one), 1.0)?;
        for place in [on_axis, on_axis_first] {
            assert!((place[0] - foot[0]).abs() < 1e-9 && (place[1] - foot[1]).abs() < 1e-9, "{place:?}");
        }
    }
    // One seen in the assembly and one in its part are brought together: the axis of the part stands at x = 100.
    ask(&|| manager.measure_minimum_distance(&plate, &axis_there), 1.0)?;

    // A block 2 cm wide in a second part, 1.5 cm above the plate, which reaches from z = 3 to 4 cm. The long side of
    // the plate runs along y there.
    let above = root.occurrences()?.add_new_component(&moved(100.0, 4.0, 5.5)?)?;
    let block = body(&above.component()?, [-1.0, -1.0, 1.0, 1.0], 1.0)?;
    let block = block.create_for_assembly_context(&above)?;
    let [low, high] = ask(&|| manager.measure_minimum_distance(&plate_there, &block), 1.5)?;
    near([low[2], high[2], low[0] - high[0]], [4.0, 5.5, 0.0]);
    // A face, an edge, a corner and a point are lowest or nearest there as well.
    let point = Point3D::create(100.0, 4.0, 2.0)?;
    ask(&|| manager.measure_minimum_distance(&plate_there, &point), 1.0)?;
    let mut nearest = [f64::INFINITY; 3];
    for face in block.faces()?.all()? {
        nearest[0] = nearest[0].min(manager.measure_minimum_distance(&face, &plate_there)?.value()?);
    }
    for edge in block.edges()?.all()? {
        nearest[1] = nearest[1].min(manager.measure_minimum_distance(&edge, &plate_there)?.value()?);
        let corner = edge.start_vertex()?;
        nearest[2] = nearest[2].min(manager.measure_minimum_distance(&plate_there, &corner)?.value()?);
    }
    assert!(nearest.iter().all(|value| (value - 1.5).abs() < 1e-9), "{nearest:?}");

    // What touches, overlaps or lies inside is 0 away.
    let touching = root.occurrences()?.add_new_component(&moved(100.0, 4.0, 4.0)?)?;
    let touching = body(&touching.component()?, [-1.0, -1.0, 1.0, 1.0], 1.0)?.create_for_assembly_context(&touching)?;
    ask(&|| manager.measure_minimum_distance(&plate_there, &touching), 0.0)?;
    ask(&|| manager.measure_minimum_distance(&plate_there, &Point3D::create(100.0, 4.0, 3.5)?), 0.0)?;

    // Two axes have no ends, and a sketch has no shape that is measured.
    assert_eq!(app.report()?, Default::default());
    assert_eq!(manager.measure_minimum_distance(&axis, &axis).unwrap_err().fault, Fault::Limit);
    let sketch = component.sketches()?.item(0)?;
    assert_eq!(manager.measure_minimum_distance(&plate, &sketch).unwrap_err().fault, Fault::Missing);
    Ok(())
}

/// Designs follow an edge between its two parameters. The parameters themselves are ours, not Fusion's.
#[test]
fn an_edge_by_its_parameters() -> Result<()> {
    let (app, root) = empty()?;
    let part = root.occurrences()?.add_new_component(&moved(100.0, 0.0, 3.0)?)?;
    plate_with_a_hole(&part.component()?, 1.0)?;
    let plate = part.b_rep_bodies()?.item(0)?;
    let between = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt();
    let (mut straight, mut round) = (0, 0);
    let edges = plate.edges()?.all()?;
    for edge in &edges {
        let evaluator = edge.evaluator()?;
        let (is_there, low, high) = evaluator.get_parameter_extents()?;
        assert!(is_there && low < high);
        let at = |t: f64| -> Result<[f64; 3]> { xyz(&evaluator.get_point_at_parameter(t)?.1) };
        let (_, start, end) = evaluator.get_end_points()?;
        near(at(low)?, xyz(&start)?);
        near(at(high)?, xyz(&end)?);
        let (_, length) = evaluator.get_length_at_parameter(low, high)?;
        assert!((length - edge.length()?).abs() < 1e-9);

        let middle = 0.5 * (low + high);
        let (_, back) = evaluator.get_parameter_at_point(&evaluator.get_point_at_parameter(middle)?.1)?;
        assert!((back - middle).abs() < 1e-9);
        let (_, halfway) = evaluator.get_parameter_at_length(low, 0.5 * length)?;
        assert!((halfway - middle).abs() < 1e-9);
        let (_, halfway) = evaluator.get_parameter_at_length(high, -0.5 * length)?;
        assert!((halfway - middle).abs() < 1e-9);
        assert!(!evaluator.get_parameter_at_length(middle, length)?.0);
        let (_, points) = evaluator.get_points_at_parameters(&[low, middle])?;
        let (_, parameters) = evaluator.get_parameters_at_points(&points)?;
        assert!((parameters[0] - low).abs() < 1e-9 && (parameters[1] - middle).abs() < 1e-9);

        // The first derivative is what a small step shows, and the tangent is its direction.
        let vector = |v: &Vector3D| -> Result<[f64; 3]> { Ok([v.x()?, v.y()?, v.z()?]) };
        let first = vector(&evaluator.get_first_derivative(middle)?.1)?;
        let (step, here, there) = (1e-6, at(middle - 1e-6)?, at(middle + 1e-6)?);
        let slope = [0, 1, 2].map(|i| (there[i] - here[i]) / (2.0 * step));
        assert!(between(first, slope) < 1e-6, "{first:?} {slope:?}");
        let speed = between(first, [0.0; 3]);
        near(vector(&evaluator.get_tangent(middle)?.1)?, first.map(|part| part / speed));
        let (_, inwards, curvature) = evaluator.get_curvature(middle)?;
        let second = vector(&evaluator.get_second_derivative(middle)?.1)?;

        // No point of the edge is farther from the strokes than the tolerance, and they are not much finer than that.
        let (_, strokes) = evaluator.get_strokes(low, high, 0.002)?;
        let strokes = strokes.iter().map(xyz).collect::<Result<Vec<_>>>()?;
        near(strokes[0], at(low)?);
        near(strokes[strokes.len() - 1], at(high)?);
        if speed == 1.0 && curvature == 0.0 {
            assert_eq!(strokes.len(), 3);
            near(second, [0.0; 3]);
            straight += 1;
        } else {
            let centre = [100.0, 0.0, at(low)?[2]];
            let depth = |pair: &[[f64; 3]]| {
                let half = [0, 1, 2].map(|i| 0.5 * (pair[0][i] + pair[1][i]));
                1.0 - between(half, centre)
            };
            let deepest = strokes.windows(2).map(depth).fold(0.0, f64::max);
            assert!((0.0005..=0.002).contains(&deepest), "{deepest} with {} strokes", strokes.len());
            assert!((curvature - 1.0).abs() < 1e-9 && (length - std::f64::consts::TAU).abs() < 1e-9);
            let place = at(middle)?;
            near(vector(&inwards)?, [0, 1, 2].map(|i| centre[i] - place[i]));
            near(second, [0, 1, 2].map(|i| centre[i] - place[i]));
            round += 1;
        }
        // Half of it has half as many.
        let (_, half) = evaluator.get_strokes(low, middle, 0.002)?;
        near(xyz(&half[half.len() - 1])?, at(middle)?);
    }
    assert_eq!((straight, round), (12, 2));
    assert_eq!(app.report()?, Default::default());
    for edge in &edges {
        let evaluator = edge.evaluator()?;
        let (_, low, high) = evaluator.get_parameter_extents()?;
        for beyond in [low - 1e-9, high + 1e-9, f64::NAN] {
            assert_eq!(evaluator.get_point_at_parameter(beyond).unwrap_err().fault, Fault::Argument);
            assert_eq!(evaluator.get_strokes(low, beyond, 0.002).unwrap_err().fault, Fault::Argument);
        }
    }
    Ok(())
}

/// A script finds a wall by asking for points closer and closer to it. The facets of a hole stand up to 0.002 mm in it.
#[test]
fn a_point_close_to_a_round_wall() -> Result<()> {
    let (app, root) = empty()?;
    let case = root.occurrences()?.add_new_component(&moved(10.0, 0.0, 0.0)?)?;
    plate_with_a_hole(&case.component()?, 1.0)?;
    let plate = case.b_rep_bodies()?.item(0)?;
    for degrees in [0.0_f64, 1.0, 17.3, 90.0, 201.7] {
        let (y, x) = degrees.to_radians().sin_cos();
        // In cm, counted from the wall into the plate.
        let place = |off: f64| {
            let out = 1.0 + off;
            plate.point_containment(&Point3D::create(10.0 + out * x, out * y, 0.5)?)
        };
        assert_eq!(place(0.0)?, PointContainment::PointOnPointContainment, "at {degrees}");
        for off in [1.1e-5, 1e-4, 2.1e-4, 0.01] {
            assert_eq!(place(off)?, PointContainment::PointInsidePointContainment, "{off} at {degrees}");
            assert_eq!(place(-off)?, PointContainment::PointOutsidePointContainment, "-{off} at {degrees}");
        }
    }
    assert!(app.report()?.assumed.is_empty());
    Ok(())
}

/// How close a point has to be to be on a surface is not known of Fusion. Where that decides, the report says so.
#[test]
fn a_point_so_close_that_the_answer_is_assumed() -> Result<()> {
    for (off, expected) in [
        (0.5e-6, PointContainment::PointOnPointContainment),
        (-0.5e-6, PointContainment::PointOnPointContainment),
        (2e-6, PointContainment::PointInsidePointContainment),
        (-9e-6, PointContainment::PointOutsidePointContainment),
    ] {
        let (app, root) = empty()?;
        plate_with_a_hole(&root, 1.0)?;
        let plate = root.b_rep_bodies()?.item(0)?;
        // In cm, counted from the wall into the plate.
        let at = |off: f64| Point3D::create(1.0 + off, 0.0, 0.5);
        assert_eq!(plate.point_containment(&at(0.02)?)?, PointContainment::PointInsidePointContainment);
        assert!(app.report()?.assumed.is_empty());
        assert_eq!(plate.point_containment(&at(off)?)?, expected, "{off}");
        assert_eq!(app.report()?.assumed, ["how close to a surface a point is on it: 1e-6 cm"], "{off}");
    }
    Ok(())
}

/// Build books measure the length of a slanted bar in its own direction: a plate of 10 by 4 by 1 cm, here at 30°.
#[test]
fn a_box_in_any_direction() -> Result<()> {
    let (app, root) = empty()?;
    let turned = Matrix3D::create()?;
    turned.set_with_coordinate_system(
        &Point3D::create(100.0, 0.0, 0.0)?,
        &Vector3D::create(0.0, 1.0, 0.0)?,
        &Vector3D::create(-1.0, 0.0, 0.0)?,
        &Vector3D::create(0.0, 0.0, 1.0)?,
    )?;
    let part = root.occurrences()?.add_new_component(&turned)?;
    let plate = body(&part.component()?, [0.0, 0.0, 10.0, 4.0], 1.0)?;
    let seen = part.b_rep_bodies()?.item(0)?;
    let (cos, sin) = (0.75f64.sqrt(), 0.5);
    // The length of a direction says nothing.
    let along = Vector3D::create(3.0 * cos, 3.0 * sin, 0.0)?;
    let across = Vector3D::create(-sin, cos, 0.0)?;
    let up = Vector3D::create(0.0, 0.0, 0.1)?;
    let measure = Application::get(&app)?.measure_manager()?;
    let look = |geometry: &BRepBody, length: &Vector3D, width: &Vector3D| -> Result<[[f64; 3]; 4]> {
        let found = measure.get_oriented_bounding_box(geometry, length, width)?;
        let way = |v: Vector3D| -> Result<[f64; 3]> { Ok([v.x()?, v.y()?, v.z()?]) };
        let size = [found.length()?, found.width()?, found.height()?];
        Ok([xyz(&found.center_point()?)?, size, way(found.length_direction()?)?, way(found.width_direction()?)?])
    };
    let [centre, size, length, width] = look(&plate, &along, &across)?;
    near(centre, [5.0, 2.0, 0.5]);
    near(size, [10.0 * cos + 4.0 * sin, 10.0 * sin + 4.0 * cos, 1.0]);
    near(length, [cos, sin, 0.0]);
    near(width, [-sin, cos, 0.0]);
    // In the assembly, its long side runs along y.
    let [centre, size, ..] = look(&seen, &along, &up)?;
    near(centre, [98.0, 5.0, 0.5]);
    near(size, [10.0 * sin + 4.0 * cos, 1.0, 10.0 * cos + 4.0 * sin]);

    let zero = Vector3D::create(0.0, 0.0, 0.0)?;
    let slanted = Vector3D::create(0.0, 1.0, 0.0)?;
    for (length, width) in [(&zero, &up), (&along, &zero), (&along, &slanted), (&along, &along)] {
        assert_eq!(look(&plate, length, width).unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// What is drawn by its coordinates on the side of a body depends on axes that no file of Fusion shows. The report says
/// so, but only when the model did not ask for the axes first, and never on a plane of the origin.
#[test]
fn a_build_tells_when_it_relies_on_assumed_axes() -> Result<()> {
    let relies = |on_the_side: bool, asks: bool| -> Result<usize> {
        let (app, root) = empty()?;
        let block = body(&root, [1.0, 2.0, 5.0, 4.0], 0.5)?;
        let mut sketch = root.sketches()?.add(&root.x_z_construction_plane()?, None)?;
        for face in block.faces()?.all()? {
            if on_the_side && (face.point_on_face()?.x()? - 5.0).abs() < 1e-9 {
                sketch = root.sketches()?.add(&face, None)?;
            }
        }
        if asks {
            sketch.model_to_sketch_space(&Point3D::create(1.0, 2.0, 0.0)?)?;
        }
        assert_eq!(app.report()?, Default::default());
        // Around the origin it lies in the same place with any axes.
        let round = sketch.sketch_curves()?.sketch_circles()?;
        round.add_by_center_radius(&Point3D::create(0.0, 0.0, 0.0)?, 0.05)?;
        assert_eq!(app.report()?, Default::default());
        round.add_by_center_radius(&Point3D::create(0.1, 0.2, 0.0)?, 0.05)?;
        Ok(app.report()?.assumed.len())
    };
    assert_eq!([relies(false, false)?, relies(true, false)?, relies(true, true)?], [0, 1, 0]);
    Ok(())
}

/// A model that takes an area without looking at the others relies on the order in which they are numbered.
#[test]
fn a_build_tells_when_it_relies_on_the_order_of_areas() -> Result<()> {
    type Look = dyn Fn(&Profiles) -> Result<()>;
    let circles = |on_a_face: bool, places: &[[f64; 2]], look: &Look| -> Result<Vec<String>> {
        let (app, root) = empty()?;
        let block = body(&root, [-9.0, -9.0, 9.0, 9.0], 0.5)?;
        let sketch = if on_a_face {
            root.sketches()?.add(&block.faces()?.item(top(&block)?)?, None)?
        } else {
            root.sketches()?.add(&root.x_y_construction_plane()?, None)?
        };
        sketch.set_name("Rings")?;
        let round = sketch.sketch_curves()?.sketch_circles()?;
        for &[x, radius] in places {
            round.add_by_center_radius(&Point3D::create(x, 0.0, 0.0)?, radius)?;
        }
        look(&sketch.profiles()?)?;
        extrude(&root, &sketch.profiles()?.item(0)?, 1.0, NewBodyFeatureOperation, None)?;
        Ok(app.report()?.assumed)
    };
    let rule = "the order of the areas in the sketch 'Rings', of which the design takes one";
    let blind = |_: &Profiles| Ok(());
    let all = |areas: &Profiles| areas.all()?.iter().try_for_each(|area| area.profile_loops()?.count().map(|_| ()));
    let first = |areas: &Profiles| areas.item(0)?.profile_loops()?.count().map(|_| ());

    let beside = [[-3.0, 1.0], [3.0, 1.0]];
    assert_eq!(circles(false, &beside, &blind)?, [rule]);
    assert_eq!(circles(false, &beside, &first)?, [rule]);
    assert_eq!(circles(false, &beside, &all)?, [""; 0]);
    // One inside the other, as in Fusion's files. Of two holes in one plate no file shows which comes first.
    for on_a_face in [false, true] {
        assert_eq!(circles(on_a_face, &[[0.0, 1.0], [0.0, 2.0]], &blind)?, [""; 0]);
    }
    assert_eq!(circles(true, &beside, &blind)?, [rule]);
    Ok(())
}
