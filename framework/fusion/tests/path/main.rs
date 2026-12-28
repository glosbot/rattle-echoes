// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One path through everything, called as Rust and by name: a sketch, a rectangle, its area, a solid, a cut, a volume
//! and the faces with their kinds.

mod boxes;
mod objects;

use boxes::Boxes;
use fusion::table::{call_method, call_static, class, constant, get_property, set_property};
use fusion::*;
use std::rc::Rc;

fn app() -> App {
    App::new(Rc::new(Boxes))
}

/// A plate of 4 x 3 x 1 cm with a window of 2 x 1 cm.
fn plate(app: &App) -> Result<Component> {
    let root = app.root()?;
    let extrudes = root.features()?.extrude_features()?;

    let sketch = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    lines.add_two_point_rectangle(&Point3D::create(0.0, 0.0, 0.0)?, &Point3D::create(4.0, 3.0, 0.0)?)?;
    let input = extrudes.create_input(&sketch.profiles()?.item(0)?, FeatureOperations::NewBodyFeatureOperation)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(1.0)?)?;
    extrudes.add(&input)?;

    let sketch = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    lines.add_two_point_rectangle(&Point3D::create(1.0, 1.0, 0.0)?, &Point3D::create(3.0, 2.0, 0.0)?)?;
    let input = extrudes.create_input(&sketch.profiles()?.item(0)?, FeatureOperations::CutFeatureOperation)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(1.0)?)?;
    input.set_participant_bodies(&[root.b_rep_bodies()?.item(0)?])?;
    extrudes.add(&input)?;
    Ok(root)
}

#[test]
fn as_rust() -> Result<()> {
    let app = app();
    let body = plate(&app)?.b_rep_bodies()?.item(0)?;
    assert!((body.physical_properties()?.volume()? - 10.0).abs() < 1e-12);

    let faces = body.faces()?;
    assert_eq!(faces.count()?, 10);
    let mut up = 0;
    for face in faces.all()? {
        let plane = Plane::cast(&face.geometry()?).expect("every face is flat");
        if plane.normal()?.z()? == 1.0 {
            assert!((face.area()? - 10.0).abs() < 1e-12);
            up += 1;
        }
    }
    assert_eq!(up, 2, "top and bottom");
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// The same path as the interpreter will walk it: nothing but names and values.
struct ByName(App);

impl ByName {
    fn get(&self, object: &Value, path: &str) -> Value {
        path.split('.').fold(object.clone(), |object, name| get_property(self.object(&object), name).unwrap())
    }

    fn call(&self, object: &Value, name: &str, values: &[Value]) -> Value {
        call_method(self.object(object), name, values, &[]).unwrap()
    }

    fn make(&self, module: &str, name: &str, function: &str, values: &[Value]) -> Value {
        call_static(&self.0, class(module, name).unwrap(), function, values, &[]).unwrap()
    }

    fn object<'a>(&self, value: &'a Value) -> &'a Base {
        match value {
            Value::Object(object) => object,
            other => panic!("an object is needed, not {other:?}"),
        }
    }

    fn rectangle(&self, root: &Value, from: [f64; 2], to: [f64; 2]) -> Value {
        let plane = self.get(root, "xYConstructionPlane");
        let sketch = self.call(&self.get(root, "sketches"), "add", &[plane]);
        let corners = [from, to].map(|p| {
            self.make("core", "Point3D", "create", &[Value::Number(p[0]), Value::Number(p[1]), Value::Int(0)])
        });
        self.call(&self.get(&sketch, "sketchCurves.sketchLines"), "addTwoPointRectangle", &corners);
        self.call(&self.get(&sketch, "profiles"), "item", &[Value::Int(0)])
    }

    fn extrude(&self, root: &Value, profile: Value, operation: &str, bodies: Option<Value>) -> Value {
        let extrudes = self.get(root, "features.extrudeFeatures");
        let operation = constant(class("fusion", "FeatureOperations").unwrap(), operation).unwrap();
        let input =
            call_method(self.object(&extrudes), "createInput", &[profile], &[("operation", operation)]).unwrap();
        let distance = self.make("core", "ValueInput", "createByReal", &[Value::Number(1.0)]);
        self.call(&input, "setDistanceExtent", &[Value::Bool(false), distance]);
        if let Some(bodies) = bodies {
            set_property(self.object(&input), "participantBodies", &bodies).unwrap();
        }
        self.call(&extrudes, "add", &[input])
    }
}

#[test]
fn by_name() {
    let app = app();
    let root = app.root().give().unwrap();
    let by = ByName(app.clone());

    let first = by.rectangle(&root, [0.0, 0.0], [4.0, 3.0]);
    by.extrude(&root, first, "NewBodyFeatureOperation", None);
    let body = by.call(&by.get(&root, "bRepBodies"), "item", &[Value::Int(0)]);
    let second = by.rectangle(&root, [1.0, 1.0], [3.0, 2.0]);
    let cut = by.extrude(&root, second, "CutFeatureOperation", Some(Value::List(vec![body.clone()])));

    assert_eq!(by.get(&cut, "name"), Value::Text("Extrude2".to_string()));
    let Value::Number(volume) = by.get(&body, "physicalProperties.volume") else { panic!("no number") };
    assert!((volume - 10.0).abs() < 1e-12);

    let faces = by.get(&body, "faces");
    assert_eq!(by.get(&faces, "count"), Value::Int(10));
    for i in 0..10 {
        let face = by.call(&faces, "item", &[Value::Int(i)]);
        assert_eq!(by.get(&face, "geometry.objectType"), Value::Text("adsk::core::Plane".to_string()));
        assert_eq!(by.make("core", "Cylinder", "cast", &[by.get(&face, "geometry")]), Value::None);
    }
    assert_eq!(by.call(&faces, "item", &[Value::Int(10)]), Value::None);
    assert_eq!(app.report().unwrap(), Default::default());
}

#[test]
fn errors_are_kept_although_the_model_goes_on() -> Result<()> {
    let app = app();
    let root = plate(&app)?;
    let sketch = root.sketches()?.item(0)?;
    let missing = sketch.project(&root.b_rep_bodies()?.item(0)?).unwrap_err();
    assert_eq!(missing.fault, Fault::Missing);
    assert_eq!(missing.text, "Sketch.project is not written yet (package sketch)");

    let sketches = root.sketches()?;
    let place = Value::Object(root.base().clone());
    let wrong = call_method(&sketches, "add", &[], &[("plane", place)]).unwrap_err();
    assert_eq!(wrong.fault, Fault::Argument);
    assert_eq!(wrong.text, "Sketches.add(): there is no argument 'plane'");
    let unknown = get_property(&sketches, "colour").unwrap_err();
    assert_eq!(unknown.text, "'Sketches' object has no attribute 'colour'");

    let report = app.report()?;
    assert_eq!(report.missing, [missing.text, unknown.text]);
    assert_eq!(report.refused, [wrong.text]);
    Ok(())
}

/// Fusion's habit: a cut that touches none of the named bodies raises nothing and is unhealthy.
#[test]
fn a_cut_beside_its_bodies_is_unhealthy() -> Result<()> {
    let app = app();
    let root = plate(&app)?;
    let extrudes = root.features()?.extrude_features()?;
    let sketch = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    lines.add_two_point_rectangle(&Point3D::create(8.0, 8.0, 0.0)?, &Point3D::create(9.0, 9.0, 0.0)?)?;
    let input = extrudes.create_input(&sketch.profiles()?.item(0)?, FeatureOperations::CutFeatureOperation)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(1.0)?)?;
    input.set_participant_bodies(&[root.b_rep_bodies()?.item(0)?])?;
    assert_eq!(extrudes.add(&input)?.error_or_warning_message()?, "No target body!");
    Ok(())
}

#[test]
fn stale_things_are_recognised() -> Result<()> {
    let app = app();
    let root = plate(&app)?;
    let sketch = root.sketches()?.item(0)?;
    let profile = sketch.profiles()?.item(0)?;
    assert!(profile.is_valid()?);
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    lines.add_two_point_rectangle(&Point3D::create(5.0, 0.0, 0.0)?, &Point3D::create(6.0, 1.0, 0.0)?)?;
    assert!(!profile.is_valid()?);
    let extrudes = root.features()?.extrude_features()?;
    let input = extrudes.create_input(&profile, FeatureOperations::NewBodyFeatureOperation)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(1.0)?)?;
    let error = extrudes.add(&input).unwrap_err();
    assert_eq!((error.fault, app.report()?.refused.len()), (Fault::Refused, 1));
    Ok(())
}

/// The axes of sketches on the three planes through the origin.
///
/// XZ was measured inside Fusion: v runs to -Z, the normal is +Y. YZ is only assumed: no measurement or
/// export of Fusion that shows it was found, so designs must go through `modelToSketchSpace` there.
#[test]
fn origin_planes_have_the_axes_of_fusion() -> Result<()> {
    let root = app().root()?;
    let planes = [
        (root.x_y_construction_plane()?, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        (root.x_z_construction_plane()?, [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]),
        (root.y_z_construction_plane()?, [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]),
    ];
    for (plane, [x, y, z]) in planes {
        let sketch = root.sketches()?.add(&plane, None)?;
        let matrix = sketch.transform()?.as_array()?;
        for row in 0..3 {
            assert_eq!(matrix[4 * row..4 * row + 4], [x[row], y[row], z[row], 0.0], "{plane:?}");
        }
        let there = sketch.model_to_sketch_space(&Point3D::create(1.0, 2.0, 3.0)?)?;
        let along = |axis: [f64; 3]| axis[0] + 2.0 * axis[1] + 3.0 * axis[2];
        assert_eq!([there.x()?, there.y()?, there.z()?], [along(x), along(y), along(z)], "{plane:?}");
    }
    Ok(())
}
