// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The small things that need no geometry: points of sketches, matrices, lists, inputs, and the way from a body to its
//! edges and their ends.

use crate::boxes::Boxes;
use body::{Body, Edge, Face, Loop, Measure, Shapes, Topology};
use design::Kernel;
use feature::Extrude;
use fusion::*;
use geom::{Curve, Segment};
use num::Vec3;
use sketch::{Area, Drawing};
use std::rc::Rc;

/// As `Boxes`, but every body has one face, with three edges.
struct Triangle;

impl Kernel for Triangle {
    fn areas(&self, drawing: &Drawing) -> Result<Vec<Area>> {
        Boxes.areas(drawing)
    }

    fn extrude(&self, shapes: &mut Shapes, step: &Extrude) -> Result<Body> {
        Boxes.extrude(shapes, step)
    }

    fn measure(&self, shapes: &Shapes, body: &Body) -> Result<Measure> {
        Boxes.measure(shapes, body)
    }

    fn topology(&self, _shapes: &Shapes, _body: &Body) -> Result<Topology> {
        let corners = vec![Vec3::ZERO, Vec3::X * 30.0, Vec3::Y * 40.0];
        let edge = |from: usize, to: usize| {
            let way = corners[to] - corners[from];
            let curve = Curve::Line { origin: corners[from], direction: way.unit().unwrap() };
            let length = way.length();
            Edge {
                curve: Segment { curve, start: 0.0, end: length },
                faces: vec![0],
                corners: Some([from as u32, to as u32]),
                length,
            }
        };
        let edges = vec![edge(0, 1), edge(1, 2), edge(2, 0)];
        let face = Face {
            surface: 0,
            reversed: false,
            triangles: vec![0],
            loops: vec![Loop { outer: true, edges: vec![(0, false), (1, false), (2, false)] }],
            area: 600.0,
            centre: Vec3::new(10.0, 40.0 / 3.0, 0.0),
        };
        Ok(Topology { faces: vec![face], edges, corners })
    }
}

/// 4 x 3 x 2 cm, one half on each side of the sketch.
fn block(app: &App) -> Result<(Component, ExtrudeFeature)> {
    let root = app.root()?;
    let sketch = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    lines.add_two_point_rectangle(&Point3D::create(0.0, 0.0, 0.0)?, &Point3D::create(4.0, 3.0, 0.0)?)?;
    let extrudes = root.features()?.extrude_features()?;
    let input = extrudes.create_input(&sketch.profiles()?.item(0)?, FeatureOperations::NewBodyFeatureOperation)?;
    input.set_symmetric_extent(&ValueInput::create_by_real(2.0)?, true, None)?;
    let feature = extrudes.add(&input)?;
    Ok((root, feature))
}

#[test]
fn symmetric_extents() -> Result<()> {
    let app = App::new(Rc::new(Triangle));
    let (root, feature) = block(&app)?;
    let height = |body: &BRepBody| -> Result<[f64; 2]> {
        let span = body.bounding_box()?;
        Ok([span.min_point()?.z()?, span.max_point()?.z()?])
    };
    assert_eq!(height(&feature.bodies()?.item(0)?)?, [-1.0, 1.0]);

    // Not the full length: the distance counts to each side.
    let extrudes = root.features()?.extrude_features()?;
    let profile = root.sketches()?.item(0)?.profiles()?.item(0)?;
    let input = extrudes.create_input(&profile, FeatureOperations::NewBodyFeatureOperation)?;
    input.set_symmetric_extent(&ValueInput::create_by_real(2.0)?, false, None)?;
    assert_eq!(height(&extrudes.add(&input)?.bodies()?.item(0)?)?, [-2.0, 2.0]);
    input.set_distance_extent(true, &ValueInput::create_by_real(3.0)?)?;
    assert_eq!(height(&extrudes.add(&input)?.bodies()?.item(0)?)?, [-3.0, 3.0]);
    Ok(())
}

#[test]
fn from_a_body_to_the_ends_of_its_edges() -> Result<()> {
    let app = App::new(Rc::new(Triangle));
    let (_, feature) = block(&app)?;
    assert_eq!(feature.health_state()?, FeatureHealthStates::HealthyFeatureHealthState);
    let body = feature.bodies()?.item(0)?;
    assert_eq!((body.native_object()?, body.parent_component()?), (None, Some(app.root()?)));

    let face = body.faces()?.item(0)?;
    assert_eq!(face.loops()?.count()?, 1);
    let edges = face.edges()?;
    assert_eq!((edges.count()?, body.edges()?.count()?), (3, 3));
    let edge = edges.item(1)?;
    assert_eq!(edge, body.edges()?.item(1)?);
    let line = Line3D::cast(&edge.geometry()?).expect("it is straight");
    assert_eq!(line.start_point()?.x()?, 3.0);
    let end = edge.end_vertex()?.geometry()?;
    assert!((line.end_point()?.y()? - end.y()?).abs() < 1e-12 && end.y()? == 4.0);

    feature.set_name("Block")?;
    assert_eq!(feature.name()?, "Block");
    Ok(())
}

#[test]
fn lines_share_the_points_they_are_drawn_from() -> Result<()> {
    let app = App::new(Rc::new(Boxes));
    let root = app.root()?;
    let sketch = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    let point = sketch.sketch_points()?.add(&Point3D::create(1.0, 2.0, 0.0)?)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let first = lines.add_by_two_points(&Point3D::create(0.0, 0.0, 0.0)?, &point)?;
    let second = lines.add_by_two_points(&first.end_sketch_point()?, &Point3D::create(5.0, 5.0, 0.0)?)?;
    assert_eq!((first.end_sketch_point()?, second.start_sketch_point()?), (point.clone(), point.clone()));
    assert_eq!(second.start_sketch_point()?.geometry()?.y()?, 2.0);
    assert_eq!(point.parent_sketch()?, sketch);

    first.set_is_construction(true)?;
    assert!(first.is_construction()? && !second.is_construction()?);

    let curves = sketch.sketch_curves()?;
    assert_eq!((lines.count()?, curves.sketch_arcs()?.count()?, curves.sketch_circles()?.count()?), (2, 0, 0));
    assert_eq!(lines.item(1)?, second);
    assert_eq!(lines.item(2).unwrap_err().fault, Fault::Refused);

    let other = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    let foreign = other.sketch_curves()?.sketch_lines()?.add_by_two_points(&point, &Point3D::create(1.0, 1.0, 0.0)?);
    assert_eq!(foreign.unwrap_err().fault, Fault::Refused);
    let wrong = lines.add_by_two_points(&root, &point).unwrap_err();
    assert_eq!(wrong.text, "Point3D is needed here, not Component");
    Ok(())
}

#[test]
fn matrices_and_directions() -> Result<()> {
    let vector = Vector3D::create;
    let matrix = Matrix3D::create()?;
    let turned = [vector(0.0, 1.0, 0.0)?, vector(-1.0, 0.0, 0.0)?, vector(0.0, 0.0, 1.0)?];
    matrix.set_with_coordinate_system(&Point3D::create(5.0, 6.0, 7.0)?, &turned[0], &turned[1], &turned[2])?;
    let rows = [[0.0, -1.0, 0.0, 5.0], [1.0, 0.0, 0.0, 6.0], [0.0, 0.0, 1.0, 7.0], [0.0, 0.0, 0.0, 1.0]];
    assert_eq!(matrix.as_array()?, rows.concat());

    // A direction is turned, but not moved.
    let along = vector(2.0, 0.0, 0.0)?;
    along.transform_by(&matrix)?;
    assert_eq!([along.x()?, along.y()?, along.z()?], [0.0, 2.0, 0.0]);
    along.set_z(1.5)?;
    matrix.set_translation(&along)?;
    assert_eq!(matrix.translation()?.z()?, 1.5);
    Ok(())
}

#[test]
fn inputs_keep_what_they_are_given() -> Result<()> {
    let app = App::new(Rc::new(Boxes));
    let features = app.root()?.features()?;
    let input = features.fillet_features()?.create_input()?;
    assert!(input.is_rolling_ball_corner()?);
    let edges = ObjectCollection::create()?;
    edges.add(&Point3D::create(0.0, 0.0, 0.0)?)?;
    assert_eq!(edges.count()?, 1);
    input.edge_set_inputs()?.add_constant_radius_edge_set(&edges, &ValueInput::create_by_real(0.1)?, true)?;
    let kept = input.edge_set_inputs()?;
    assert_eq!(kept.list()?.borrow().len(), 1);

    let error = features.fillet_features()?.add(&input).unwrap_err();
    assert_eq!((error.fault, error.text.as_str()), (Fault::Argument, "a fillet takes edges, not a Point3D"));
    Ok(())
}
