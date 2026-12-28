// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The small functions that need no kernel: points, vectors, matrices, planes and what an input keeps.

#[path = "path/boxes.rs"]
mod boxes;

use boxes::Boxes;
use fusion::*;
use std::rc::Rc;

fn root() -> Result<Component> {
    App::new(Rc::new(Boxes)).root()
}

fn length(cm: f64) -> Result<ValueInput> {
    ValueInput::create_by_real(cm)
}

#[test]
fn points_and_vectors() -> Result<()> {
    let point = Point3D::create(1.0, 2.0, 3.0)?;
    assert_eq!(point.distance_to(&Point3D::create(1.0, 5.0, 7.0)?)?, 5.0);
    assert!(point.is_equal_to(&Point3D::create(1.0, 2.0, 3.0 + 1e-9)?)?);
    assert!(!point.is_equal_to(&Point3D::create(1.0, 2.0, 3.001)?)?);
    assert!(point.is_equal_to_by_tolerance(&Point3D::create(1.0, 2.0, 3.001)?, 0.01)?);

    assert_eq!(point.as_array()?, [1.0, 2.0, 3.0]);

    let vector = point.as_vector()?;
    vector.add(&Vector3D::create(1.0, 0.0, 0.0)?)?;
    vector.scale_by(2.0)?;
    vector.subtract(&Vector3D::create(0.0, 4.0, 0.0)?)?;
    assert_eq!(vector.as_array()?, [4.0, 0.0, 6.0]);
    assert_eq!(vector.dot_product(&Vector3D::create(1.0, 1.0, 1.0)?)?, 10.0);
    assert_eq!((point.x()?, vector.as_point()?.z()?), (1.0, 6.0), "the point itself stays as it was");
    Ok(())
}

#[test]
fn a_value_of_an_enumeration_is_fusions_number() {
    assert_eq!((TextStyles::TextStyleItalic as i64, DialogResults::DialogError as i64), (2, -1));
}

#[test]
fn a_value_says_what_it_was_given() -> Result<()> {
    let (number, text) = (ValueInput::create_by_real(2.5)?, ValueInput::create_by_string("6 mm + 1 cm")?);
    assert_eq!((number.value_type()?, number.real_value()?), (ValueTypes::RealValueType, 2.5));
    assert_eq!((text.value_type()?, text.string_value()?), (ValueTypes::StringValueType, "6 mm + 1 cm".to_string()));
    assert_eq!(number.string_value().unwrap_err().fault, Fault::Refused);
    assert_eq!(text.real_value().unwrap_err().fault, Fault::Refused);
    Ok(())
}

#[test]
fn matrices() -> Result<()> {
    // A quarter turn about z, then a move by 5, 6, 7.
    let cells = [0.0, -1.0, 0.0, 5.0, 1.0, 0.0, 0.0, 6.0, 0.0, 0.0, 1.0, 7.0, 0.0, 0.0, 0.0, 1.0];
    let matrix = Matrix3D::create()?;
    assert!(matrix.set_with_array(&cells)?);
    assert_eq!(matrix.as_array()?, cells);
    assert_eq!((matrix.get_cell(0, 1)?, matrix.get_cell(2, 3)?), (-1.0, 7.0));
    assert!(matrix.get_cell(4, 0).is_err() && matrix.set_with_array(&cells[1..]).is_err());

    let copy = matrix.copy()?;
    assert!(copy.is_equal_to(&matrix)?);
    copy.set_with_array(&Matrix3D::create()?.as_array()?)?;
    assert!(!copy.is_equal_to(&matrix)?);

    let flat = Matrix2D::create()?;
    assert_eq!(flat.as_array()?, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    let cells = [0.0, -1.0, 5.0, 1.0, 0.0, 6.0, 0.0, 0.0, 1.0];
    assert!(flat.set_with_array(&cells)?);
    assert_eq!(flat.as_array()?, cells);
    Ok(())
}

#[test]
fn planes_and_sketch_axes() -> Result<()> {
    let plane = Plane::create(&Point3D::create(1.0, 2.0, 3.0)?, &Vector3D::create(0.0, 0.0, 5.0)?)?;
    assert_eq!((plane.origin()?.z()?, plane.normal()?.z()?), (3.0, 1.0));
    let (u, v) = (plane.u_direction()?, plane.v_direction()?);
    assert_eq!((u.dot_product(&v)?, u.dot_product(&plane.normal()?)?, u.length()?), (0.0, 0.0, 1.0));
    assert!(Plane::create(&Point3D::create(0.0, 0.0, 0.0)?, &Vector3D::create(0.0, 0.0, 0.0)?).is_err());

    // Measured in Fusion: on the XZ plane a sketch's y runs along -Z.
    let root = root()?;
    let plane = root.x_z_construction_plane()?;
    assert_eq!(plane.geometry()?.normal()?.as_array()?, [0.0, 1.0, 0.0]);
    let sketch = root.sketches()?.add(&plane, None)?;
    assert_eq!(sketch.x_direction()?.as_array()?, [1.0, 0.0, 0.0]);
    assert_eq!(sketch.y_direction()?.as_array()?, [0.0, 0.0, -1.0]);
    let there = sketch.sketch_to_model_space(&Point3D::create(1.0, 2.0, 0.0)?)?;
    assert!(there.is_equal_to(&Point3D::create(1.0, 0.0, -2.0)?)?);
    assert!(sketch.model_to_sketch_space(&there)?.is_equal_to(&Point3D::create(1.0, 2.0, 0.0)?)?);
    Ok(())
}

/// However a chamfer is filled, the feature finds one form: the name of the function that made the group, then its
/// values.
#[test]
fn chamfers_keep_one_form() -> Result<()> {
    let chamfers = root()?.features()?.chamfer_features()?;
    let edges = ObjectCollection::create()?;

    let new = chamfers.create_input2()?;
    new.chamfer_edge_sets()?.add_equal_distance_chamfer_edge_set(&edges, &length(0.1)?, true)?;
    let old = chamfers.create_input(&edges, true)?;
    old.set_to_equal_distance(&length(0.3)?)?;
    old.set_to_equal_distance(&length(0.1)?)?;
    for input in [&new, &old] {
        let sets = input.chamfer_edge_sets()?;
        let groups = sets.list()?.borrow();
        assert_eq!(groups.len(), 1, "the last size counts, and it counts as one group");
        let Value::Tuple(group) = &groups[0] else { panic!("{groups:?}") };
        let [Value::Text(function), Value::List(values)] = &group[..] else { panic!("{group:?}") };
        assert_eq!(&**function, "addEqualDistanceChamferEdgeSet");
        let [Value::Object(_), Value::Object(size), Value::Bool(true)] = &values[..] else { panic!("{values:?}") };
        assert_eq!(size.field::<f64>("_value")?, 0.1);
    }

    let without_edges = chamfers.create_input2()?.set_to_equal_distance(&length(0.1)?);
    assert!(without_edges.is_err(), "createInput2 has no edges to give the size to");
    Ok(())
}

#[test]
fn a_fillet_takes_edges_the_older_way() -> Result<()> {
    let fillets = root()?.features()?.fillet_features()?;
    let edges = ObjectCollection::create()?;
    let input = fillets.create_input()?;
    assert!(input.add_constant_radius_edge_set(&edges, &length(0.1)?, true)?);
    input.edge_set_inputs()?.add_constant_radius_edge_set(&edges, &length(0.2)?, true)?;
    Ok(())
}
