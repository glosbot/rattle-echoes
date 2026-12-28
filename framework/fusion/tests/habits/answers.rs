// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What features, bodies, faces and areas answer.

use super::*;
use ::body::Body;
use feature::Extrude;
use fusion::table::set_property;
use geom::{Curve, Frame, Segment};
use num::Vec3;

/// Assumed: designs name several cuts alike, but one of them says in a comment that Fusion refuses it.
#[test]
fn two_features_may_have_one_name() -> Result<()> {
    let (_, root) = empty()?;
    let first = block(&root, [0.0, 0.0, 1.0, 1.0], 1.0, NewBodyFeatureOperation, None)?;
    let second = block(&root, [2.0, 0.0, 3.0, 1.0], 1.0, NewBodyFeatureOperation, None)?;
    first.set_name("Round wells")?;
    second.set_name("Round wells")?;
    assert_eq!((first.name()?, second.name()?), ("Round wells".to_string(), "Round wells".to_string()));
    assert_ne!(first, second);
    Ok(())
}

#[test]
fn participants_are_a_plain_list() -> Result<()> {
    let (app, root) = empty()?;
    let plate = body(&root, [0.0, 0.0, 4.0, 1.0], 1.0)?;
    let profile = sketch(&root, &[[1.0, 0.0, 2.0, 1.0]])?.profiles()?.item(0)?;
    let input = root.features()?.extrude_features()?.create_input(&profile, CutFeatureOperation)?;
    let error = set_property(&input, "participantBodies", &all_of(&[plate.clone()])?.as_value()).unwrap_err();
    assert_eq!(error.text, "list is needed here, not ObjectCollection");
    assert_eq!((input.participant_bodies()?, app.report()?.refused), (None, vec![error.text]));
    set_property(&input, "participantBodies", &Value::List(vec![plate.as_value()]))?;
    assert_eq!(input.participant_bodies()?, Some(vec![plate]));
    Ok(())
}

#[test]
fn an_extrude_needs_an_extent_and_a_length() -> Result<()> {
    let (_, root) = empty()?;
    let extrudes = root.features()?.extrude_features()?;
    let profile = sketch(&root, &[[0.0, 0.0, 1.0, 1.0]])?.profiles()?.item(0)?;
    let input = extrudes.create_input(&profile, NewBodyFeatureOperation)?;
    assert_eq!(extrudes.add(&input).unwrap_err().text, "the extrude has no extent");
    input.set_distance_extent(false, &ValueInput::create_by_real(0.0)?)?;
    assert_eq!(extrudes.add(&input).unwrap_err().text, "the extrude has no length");
    // Down is as good as up.
    input.set_distance_extent(false, &ValueInput::create_by_real(-2.0)?)?;
    let made = extrudes.add(&input)?;
    assert_eq!((made.name()?, made.bodies()?.item(0)?.bounding_box()?.min_point()?.z()?), ("Extrude1".into(), -2.0));
    Ok(())
}

/// The faces of a feature are those on its tool, not all that changed.
#[test]
fn faces_of_a_feature() -> Result<()> {
    let (_, root) = empty()?;
    let made = block(&root, [0.0, 0.0, 4.0, 4.0], 1.0, NewBodyFeatureOperation, None)?;
    assert_eq!(made.faces()?.count()?, 6);
    let cut = block(&root, [1.0, 1.0, 2.0, 2.0], 1.0, CutFeatureOperation, None)?;
    let walls = cut.faces()?.all()?;
    assert_eq!(walls.len(), 4);
    for wall in &walls {
        assert!((wall.area()? - 1.0).abs() < 1e-9);
    }
    // They belong to the body as it is now.
    block(&root, [3.0, 3.0, 5.0, 5.0], 1.0, CutFeatureOperation, None)?;
    assert!(!walls[0].is_valid()?);
    assert_eq!((cut.faces()?.count()?, made.faces()?.count()?), (4, 6));
    Ok(())
}

/// A part that sticks out is cut back flush with the wall beside it. The new wall and the old one are one face, and the
/// feature answers with it: a model asks for the number of faces to learn whether its cut did anything.
#[test]
fn a_wall_that_a_cut_leaves_flush_is_a_face_of_the_cut() -> Result<()> {
    let (_, root) = empty()?;
    block(&root, [0.0, 0.0, 9.0, 9.0], 9.0, NewBodyFeatureOperation, None)?;
    block(&root, [9.0, 1.0, 9.5, 1.5], 0.5, JoinFeatureOperation, None)?;
    let trim = block(&root, [9.0, 0.5, 11.0, 2.0], 1.0, CutFeatureOperation, None)?;
    assert_eq!((trim.bodies()?.item(0)?.volume()?, trim.bodies()?.item(0)?.faces()?.count()?), (729.0, 6));
    let faces = trim.faces()?.all()?;
    assert_eq!((faces.len(), faces[0].area()?), (1, 81.0));
    // The same once more removes nothing, and so it has no faces, though it still touches the wall.
    let nothing = block(&root, [9.0, 0.5, 11.0, 2.0], 1.0, CutFeatureOperation, None)?;
    assert_eq!((nothing.bodies()?.count()?, nothing.faces()?.count()?), (0, 0));
    Ok(())
}

/// The faces of a feature are those of now, however often it was asked before.
#[test]
fn a_later_cut_changes_the_faces_of_a_feature() -> Result<()> {
    let (_, root) = empty()?;
    let made = block(&root, [0.0, 0.0, 4.0, 4.0], 1.0, NewBodyFeatureOperation, None)?;
    let sizes = || {
        let mut areas = Vec::new();
        for i in 0..made.faces()?.count()? {
            areas.push((made.faces()?.item(i)?.area()? * 1e6).round() / 1e6);
        }
        areas.sort_by(f64::total_cmp);
        Ok::<_, Error>(areas)
    };
    assert_eq!((sizes()?, sizes()?), (vec![4.0, 4.0, 4.0, 4.0, 16.0, 16.0], vec![4.0, 4.0, 4.0, 4.0, 16.0, 16.0]));
    let slot = block(&root, [-1.0, 1.0, 5.0, 2.0], 0.5, CutFeatureOperation, None)?;
    assert_eq!(sizes()?, [3.5, 3.5, 4.0, 4.0, 4.0, 8.0, 16.0]);
    slot.delete_me()?;
    assert_eq!(sizes()?, [4.0, 4.0, 4.0, 4.0, 16.0, 16.0]);
    Ok(())
}

/// Lengths are in centimetres; the normal of a flat face is that of its plane, which may point into the body.
#[test]
fn numbers_of_a_body() -> Result<()> {
    let (_, root) = empty()?;
    let block = body(&root, [1.0, 2.0, 4.0, 4.0], 0.5)?;
    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} is not {b}");
    let is_at = |point: Point3D, [x, y, z]: [f64; 3]| -> Result<()> {
        for (a, b) in [(point.x()?, x), (point.y()?, y), (point.z()?, z)] {
            close(a, b);
        }
        Ok(())
    };
    let properties = block.physical_properties()?;
    close(properties.volume()?, 3.0);
    close(properties.area()?, 17.0);
    is_at(properties.center_of_mass()?, [2.5, 3.0, 0.25])?;
    is_at(block.bounding_box()?.min_point()?, [1.0, 2.0, 0.0])?;
    is_at(block.bounding_box()?.max_point()?, [4.0, 4.0, 0.5])?;

    let mut inwards = 0;
    for face in block.faces()?.all()? {
        let normal = Plane::cast(&face.geometry()?).expect("every face is flat").normal()?;
        let (centre, middle) = (face.centroid()?, properties.center_of_mass()?);
        let out = normal.x()? * (centre.x()? - middle.x()?)
            + normal.y()? * (centre.y()? - middle.y()?)
            + normal.z()? * (centre.z()? - middle.z()?);
        inwards += usize::from(out < 0.0);
    }
    assert!(inwards > 0, "all normals point out of the body: that is not what Fusion gives");
    Ok(())
}

#[test]
fn where_a_point_lies() -> Result<()> {
    let (_, root) = empty()?;
    let block = body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
    let place = |x: f64| block.point_containment(&Point3D::create(x, 1.0, 0.5)?);
    assert_eq!(place(1.0)?, PointContainment::PointInsidePointContainment);
    assert_eq!(place(4.0)?, PointContainment::PointOnPointContainment);
    assert_eq!(place(4.1)?, PointContainment::PointOutsidePointContainment);
    Ok(())
}

#[test]
fn borders_and_lumps_can_be_counted() -> Result<()> {
    let (app, root) = empty()?;
    let sketch = sketch(&root, &[[0.0, 0.0, 1.0, 1.0]])?;
    let loops = sketch.profiles()?.item(0)?.profile_loops()?;
    assert_eq!((loops.count()?, loops.item(0)?.is_valid()?), (1, true));
    let block = body(&root, [0.0, 0.0, 1.0, 1.0], 1.0)?;
    assert_eq!((block.lumps()?.count()?, block.lumps()?.item(0)?.is_valid()?), (1, true));
    assert_eq!(block.lumps()?.item(1).unwrap_err().fault, Fault::Refused);

    sketch.set_name("Outline")?;
    assert_eq!(sketch.name()?, "Outline");
    assert_eq!(app.report()?.refused, ["there is no item 1: there are 1"]);
    Ok(())
}

#[test]
fn a_cavity_is_a_shell_of_its_own() -> Result<()> {
    let (app, root) = empty()?;
    let block = body(&root, [0.0, 0.0, 4.0, 4.0], 4.0)?;
    let shells = |body: &BRepBody| Ok::<_, Error>((body.lumps()?.count()?, body.lumps()?.item(0)?.shells()?.count()?));
    assert_eq!(shells(&block)?, (1, 1));
    // Two cubes out of the inside of the block.
    let planes = root.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_offset(&root.x_y_construction_plane()?, &ValueInput::create_by_real(1.0)?)?;
    let above = root.sketches()?.add(&planes.add(&input)?, None)?;
    let lines = above.sketch_curves()?.sketch_lines()?;
    for x in [1.0, 2.5] {
        lines.add_two_point_rectangle(&Point3D::create(x, 1.0, 0.0)?, &Point3D::create(x + 1.0, 2.0, 0.0)?)?;
    }
    extrude(&root, &all_of(&above.profiles()?.all()?)?, 1.0, CutFeatureOperation, Some(&[block.clone()]))?;
    assert_eq!((block.volume()?, shells(&block)?), (62.0, (1, 3)));
    // A slot between them parts the block: two bodies, a cavity in each.
    let slot = super::block(&root, [2.1, -1.0, 2.2, 5.0], 5.0, CutFeatureOperation, Some(&[block]))?;
    let parts = slot.bodies()?.all()?.iter().map(shells).collect::<Result<Vec<_>>>()?;
    assert_eq!(parts, [(1, 2), (1, 2)]);
    assert_eq!(app.report()?.missing, [""; 0]);
    Ok(())
}

/// A block of 4 x 4 x 4 cm with cavities of 1 x 1 x 1 and 1 x 1 x 2 cm, as it is and seen through an occurrence.
#[test]
fn lumps_and_shells_have_their_own_sizes() -> Result<()> {
    let (app, root) = empty()?;
    let turned = Matrix3D::create()?;
    turned.set_with_coordinate_system(
        &Point3D::create(100.0, 0.0, 0.0)?,
        &Vector3D::create(0.0, 1.0, 0.0)?,
        &Vector3D::create(-1.0, 0.0, 0.0)?,
        &Vector3D::create(0.0, 0.0, 1.0)?,
    )?;
    let part = root.occurrences()?.add_new_component(&turned)?;
    let blocks = [
        [[0.0, 0.0, 0.0], [40.0, 40.0, 40.0]],
        [[10.0, 10.0, 10.0], [20.0, 20.0, 20.0]],
        [[25.0, 10.0, 10.0], [35.0, 20.0, 30.0]],
    ];
    let Item::Component(id) = *part.component()?.base().item() else { panic!("a component") };
    app.change(|session| {
        let kernel = session.kernel.clone();
        let mut bodies = Vec::new();
        for [low, high] in blocks {
            let [a, b, c, d] = [[low[0], low[1]], [high[0], low[1]], [high[0], high[1]], [low[0], high[1]]]
                .map(|[x, y]| Vec3::new(x, y, 0.0));
            let line = |a: Vec3, b: Vec3| {
                let direction = (b - a).unit().expect("a side");
                Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
            };
            let border = [[a, b], [b, c], [c, d], [d, a]].map(|[a, b]| (0u32, line(a, b)));
            let borders = [border.to_vec()];
            let place = Frame::WORLD;
            let step = Extrude { place, borders: &borders, start: low[2], end: high[2], taper: [0.0; 2], solid: true };
            bodies.push(kernel.extrude(&mut session.shapes, &step)?);
        }
        let hollow = kernel.cut(&session.shapes, &bodies[0], &[&bodies[1], &bodies[2]])?;
        session.add_body(id, hollow)
    })?;
    let own = part.component()?.b_rep_bodies()?.item(0)?;
    let seen = part.b_rep_bodies()?.item(0)?;
    let rounded = |point: Point3D| Ok::<_, Error>(xyz(&point)?.map(|value| (value * 1e9).round() / 1e9 + 0.0));
    let span = |size: BoundingBox3D| Ok::<_, Error>([rounded(size.min_point()?)?, rounded(size.max_point()?)?]);
    let near = |found: f64, expected: f64| assert!((found - expected).abs() < 1e-9, "{found}, not {expected}");
    // In the assembly x of the part runs along y, and its y against x, from 100 on
    let boxes = [
        [[[0.0; 3], [4.0; 3]], [[96.0, 0.0, 0.0], [100.0, 4.0, 4.0]]],
        [[[2.5, 1.0, 1.0], [3.5, 2.0, 3.0]], [[98.0, 2.5, 1.0], [99.0, 3.5, 3.0]]],
        [[[1.0; 3], [2.0; 3]], [[98.0, 1.0, 1.0], [99.0, 2.0, 2.0]]],
    ];
    for (place, body) in [own, seen].iter().enumerate() {
        let lump = body.lumps()?.item(0)?;
        near(lump.area()?, 96.0 + 10.0 + 6.0);
        assert_eq!(span(lump.bounding_box()?)?, boxes[0][place]);
        let shells = lump.shells()?;
        assert_eq!(shells.count()?, 3);
        for (number, area) in [96.0, 10.0, 6.0].into_iter().enumerate() {
            let shell = shells.item(number)?;
            near(shell.area()?, area);
            assert_eq!(span(shell.bounding_box()?)?, boxes[number][place]);
        }
        assert_eq!(shells.item(3).unwrap_err().fault, Fault::Refused);
        let properties = body.get_physical_properties(CalculationAccuracy::HighCalculationAccuracy)?;
        near(properties.volume()?, 64.0 - 1.0 - 2.0);
        assert_eq!(properties.accuracy()?, CalculationAccuracy::HighCalculationAccuracy);
        assert_eq!(body.physical_properties()?.accuracy()?, CalculationAccuracy::LowCalculationAccuracy);
    }
    assert_eq!(app.report()?.missing, [""; 0]);
    Ok(())
}

/// The edge around a round end has one vertex, where its circle starts.
#[test]
fn a_closed_edge_has_one_vertex() -> Result<()> {
    let (app, root) = empty()?;
    app.change(|session| {
        let circle = Segment {
            curve: Curve::Circle { frame: Frame::WORLD, radius: 20.0 },
            start: 0.0,
            end: std::f64::consts::TAU,
        };
        let borders = [vec![(0u32, circle)]];
        let step =
            Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: 5.0, taper: [0.0, 0.0], solid: true };
        let rod: Body = session.kernel.clone().extrude(&mut session.shapes, &step)?;
        session.add_body(session.root(), rod)
    })?;
    let rod = root.b_rep_bodies()?.item(0)?;
    let mut round = 0;
    for edge in rod.edges()?.all()? {
        if Circle3D::cast(&edge.geometry()?).is_some() {
            assert_eq!(edge.start_vertex()?, edge.end_vertex()?);
            let place = edge.start_vertex()?.geometry()?;
            assert!((place.x()?.hypot(place.y()?) - 2.0).abs() < 1e-9);
            round += 1;
        }
    }
    assert_eq!(round, 2);
    // On the round side it is "on" everywhere, not only at the corners of the facets.
    for degrees in 0..90 {
        let (y, x) = f64::from(degrees).to_radians().sin_cos();
        let point = Point3D::create(2.0 * x, 2.0 * y, 0.25)?;
        assert_eq!(rod.point_containment(&point)?, PointContainment::PointOnPointContainment);
    }
    Ok(())
}
