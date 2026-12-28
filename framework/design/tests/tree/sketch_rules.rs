// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Constraints and dimensions of sketches, and the parameters behind them.

use crate::rules::session;
use design::*;
use geom::Frame;
use num::{Fault, Matrix, Vec3};
use sketch::solver::{Along, Constraint, Entity, Size};
use sketch::{Curve, CurveKind};

/// A sketch with a line from its origin to a point at (x, 0).
fn line(s: &mut Session, x: f64) -> SketchId {
    line_in(s, s.root(), x)
}

fn line_in(s: &mut Session, component: ComponentId, x: f64) -> SketchId {
    let id = s.add_sketch(component, Frame::WORLD).unwrap();
    s.draw(id, |drawing| {
        let (start, end) = (SketchNode::ORIGIN, drawing.point(Vec3::new(x, 0.0, 0.0)));
        drawing.curves.push(Curve { kind: CurveKind::Line { start, end }, construction: false, reference: false });
    })
    .unwrap();
    s.change_rules(id, |rules| {
        rules.constraints.push(Some(Constraint::Horizontal(0)));
        Ok(())
    })
    .unwrap();
    id
}

const LENGTH: Size = Size::Distance { from: 0, to: 1, along: Along::Aligned };

fn end(s: &Session, id: SketchId) -> f64 {
    s.sketch(id).unwrap().drawing.points[1].x
}

fn formula(text: &str) -> Input {
    Input::Formula(text.to_string())
}

/// The parameter of the last dimension of a sketch.
fn parameter(s: &Session, id: SketchId) -> ParameterId {
    s.sketch(id).unwrap().rules.dimensions.last().unwrap().as_ref().unwrap().parameter
}

#[test]
fn a_dimension_moves_its_sketch() {
    let mut s = session();
    let id = line(&mut s, 10.0);
    assert!(!s.sketch_state(id).unwrap().is_fully_defined());
    let version = s.sketch(id).unwrap().version;
    assert_eq!(s.add_dimension(id, LENGTH, true), Ok(0));
    assert!(s.sketch_state(id).unwrap().is_fully_defined());
    assert_eq!(s.sketch(id).unwrap().version, version, "nothing has moved, so the areas stay valid");

    let length = parameter(&s, id);
    assert_eq!(s.parameter(length).unwrap().name, "d1");
    assert_eq!(s.parameter_text(length).unwrap(), "10 mm");
    s.set_parameter(length, Input::Value(25.0)).unwrap();
    assert_eq!(end(&s, id), 25.0);
    assert_ne!(s.sketch(id).unwrap().version, version);
}

#[test]
fn a_sketch_follows_the_parameters_in_its_formulas() {
    let mut s = session();
    let wall = s.add_parameter("wall", Input::Value(2.0), Unit::MM, "").unwrap();
    let id = line(&mut s, 10.0);
    s.add_dimension(id, LENGTH, true).unwrap();
    let length = parameter(&s, id);
    s.set_parameter(length, formula("wall * 4")).unwrap();
    assert_eq!(end(&s, id), 8.0);
    s.set_parameter(wall, Input::Value(3.0)).unwrap();
    assert_eq!((end(&s, id), s.parameter_value(length)), (12.0, Ok(12.0)));

    assert!(s.set_parameter(wall, Input::Value(-1.0)).is_err(), "a length below zero");
    assert!(s.set_parameter(wall, formula("d1")).is_err(), "it would depend on itself");
    assert_eq!((end(&s, id), s.parameter_value(wall)), (12.0, Ok(3.0)));
    assert!(s.delete_parameter(wall).is_err(), "the dimension needs it");
    assert!(s.delete_parameter(length).is_err(), "it goes with its sketch");
}

#[test]
fn a_driven_dimension_only_tells_what_came_out() {
    let mut s = session();
    let (one, two) = (line(&mut s, 10.0), line(&mut s, 7.0));
    s.add_dimension(one, LENGTH, true).unwrap();
    let first = parameter(&s, one);
    s.add_dimension(one, LENGTH, false).unwrap();
    let shown = parameter(&s, one);
    assert!(s.set_parameter(shown, Input::Value(3.0)).is_err());

    s.add_dimension(two, LENGTH, true).unwrap();
    let second = parameter(&s, two);
    s.set_parameter(second, formula("2 * d2")).unwrap();
    s.set_parameter(first, Input::Value(15.0)).unwrap();
    assert_eq!(s.parameter_value(shown), Ok(15.0));
    assert_eq!(end(&s, two), 30.0, "it follows what the first sketch shows");
    assert!(s.set_parameter(first, formula("d2 + 1 mm")).is_err(), "it would push itself away");
    assert_eq!((end(&s, one), end(&s, two)), (15.0, 30.0));

    s.set_driving(two, 0, false).unwrap();
    s.set_parameter(first, Input::Value(5.0)).unwrap();
    assert_eq!(s.parameter_text(second).unwrap(), "30 mm", "the formula was given up");
    s.set_driving(two, 0, true).unwrap();
    s.set_parameter(second, Input::Value(6.0)).unwrap();
    assert_eq!(end(&s, two), 6.0);
}

#[test]
fn what_cannot_hold_changes_nothing() {
    let mut s = session();
    let id = line(&mut s, 10.0);
    s.add_dimension(id, LENGTH, true).unwrap();
    let version = s.sketch(id).unwrap().version;
    let vertical = |rules: &mut Rules| {
        rules.constraints.push(Some(Constraint::Vertical(0)));
        Ok(())
    };
    assert!(s.change_rules(id, vertical).is_err());
    let sketch = s.sketch(id).unwrap();
    assert_eq!((sketch.rules.constraints.len(), sketch.version), (1, version));
    assert_eq!(end(&s, id), 10.0);

    s.change_rules(id, |rules| {
        rules.constraints[0] = None;
        Ok(())
    })
    .unwrap();
    s.change_rules(id, vertical).unwrap();
    assert_eq!(s.sketch(id).unwrap().rules.constraints.len(), 2, "the others keep their numbers");
    assert!(end(&s, id).abs() < 1e-9);
}

#[test]
fn an_offset_is_found_after_a_constraint_was_deleted() {
    let mut s = session();
    let id = line(&mut s, 10.0);
    s.draw(id, |drawing| {
        let (start, end) = (drawing.point(Vec3::new(0.0, 3.0, 0.0)), drawing.point(Vec3::new(10.0, 3.0, 0.0)));
        drawing.curves.push(Curve { kind: CurveKind::Line { start, end }, construction: false, reference: false });
    })
    .unwrap();
    s.change_rules(id, |rules| {
        rules.constraints.push(Some(Constraint::Offset(vec![(0, 1)])));
        Ok(())
    })
    .unwrap();
    s.add_dimension(id, Size::OffsetOf(1), true).unwrap();
    let gap = parameter(&s, id);
    s.change_rules(id, |rules| {
        rules.constraints[0] = None;
        rules.constraints.push(Some(Constraint::Horizontal(1)));
        Ok(())
    })
    .unwrap();
    s.set_parameter(gap, Input::Value(5.0)).unwrap();
    let points = &s.sketch(id).unwrap().drawing.points;
    assert!((points[2].y - points[0].y - 5.0).abs() < 1e-9, "{points:?}");
    let delete = |rules: &mut Rules| {
        rules.constraints[1] = None;
        Ok(())
    };
    assert!(s.change_rules(id, delete).is_err(), "the dimension measures it");
}

#[test]
fn dimensions_go_with_their_sketch() {
    let mut s = session();
    let id = line(&mut s, 10.0);
    s.add_dimension(id, LENGTH, true).unwrap();
    let length = parameter(&s, id);
    let other = s.add_parameter("other", formula("d1 / 2"), Unit::MM, "").unwrap();
    assert!(s.delete(Thing::Sketch(id)).is_err(), "nobody knows what the formula becomes then");
    assert!(s.sketch(id).is_ok() && s.parameter(length).is_ok());
    s.delete_parameter(other).unwrap();
    s.delete(Thing::Sketch(id)).unwrap();
    assert!(s.parameter(length).is_err());

    let part = s.add_new_component(s.root(), Matrix::IDENTITY).unwrap();
    let component = s.occurrence(part).unwrap().component;
    let inside = line_in(&mut s, component, 10.0);
    s.add_dimension(inside, LENGTH, true).unwrap();
    let length = parameter(&s, inside);
    assert_eq!(s.parameter(length).unwrap().name, "d2", "a number is not given twice");
    s.delete(Thing::Occurrence(part)).unwrap();
    assert!(s.parameter(length).is_err());
}

#[test]
fn a_curve_goes_with_its_rules() {
    let mut s = session();
    let id = line(&mut s, 10.0);
    // A second line on the end of the first one, with a constraint, a size and a fixed end of its own.
    s.draw(id, |drawing| {
        let end = drawing.point(Vec3::new(10.0, 4.0, 0.0));
        let kind = CurveKind::Line { start: 1, end };
        drawing.curves.push(Curve { kind, construction: false, reference: false });
    })
    .unwrap();
    s.change_rules(id, |rules| {
        rules.constraints.extend([Some(Constraint::Perpendicular(0, 1)), Some(Constraint::Horizontal(0))]);
        rules.fixed.push(Entity::Point(2));
        Ok(())
    })
    .unwrap();
    let height = Size::Distance { from: 1, to: 2, along: Along::Aligned };
    let height = s.add_dimension(id, height, false).unwrap();
    let length = s.add_dimension(id, LENGTH, true).unwrap();
    let of = |s: &Session, number: u32| s.sketch(id).unwrap().rules.dimension(number).map(|own| own.parameter);
    let gone = of(&s, height).unwrap();
    let version = s.sketch(id).unwrap().version;

    s.erase(id, Entity::Curve(1)).unwrap();
    let sketch = s.sketch(id).unwrap();
    assert!(sketch.version > version, "areas that were read before are stale");
    assert!(!sketch.drawing.has(Entity::Point(2)) && sketch.drawing.has(Entity::Point(1)));
    let left: Vec<bool> = sketch.rules.constraints.iter().map(Option::is_some).collect();
    assert_eq!(left, [true, false, true], "the others keep their numbers");
    assert!(sketch.rules.fixed.is_empty());
    assert!(of(&s, height).is_err() && s.parameter(gone).is_err());

    let length = of(&s, length).unwrap();
    s.set_parameter(length, Input::Value(6.0)).unwrap();
    assert!((end(&s, id) - 6.0).abs() < 1e-9, "the rules that are left still hold");
    assert!(s.sketch_state(id).unwrap().is_fully_defined());
    assert_eq!(s.erase(id, Entity::Curve(1)).unwrap_err().fault, Fault::Refused);
}

#[test]
fn an_offset_goes_with_the_size_that_measures_it() {
    let mut s = session();
    let id = line(&mut s, 10.0);
    s.draw(id, |drawing| {
        let (start, end) = (drawing.point(Vec3::new(0.0, 3.0, 0.0)), drawing.point(Vec3::new(10.0, 3.0, 0.0)));
        drawing.curves.push(Curve { kind: CurveKind::Line { start, end }, construction: false, reference: false });
    })
    .unwrap();
    s.change_rules(id, |rules| {
        rules.constraints.push(Some(Constraint::Offset(vec![(0, 1)])));
        Ok(())
    })
    .unwrap();
    s.add_dimension(id, Size::OffsetOf(1), true).unwrap();
    let gap = parameter(&s, id);
    s.erase(id, Entity::Curve(1)).unwrap();
    assert!(s.parameter(gap).is_err());
    assert!(s.sketch_state(id).is_ok());
}

#[test]
fn what_cannot_be_erased_changes_nothing() {
    let mut s = session();
    let id = line(&mut s, 10.0);
    s.add_dimension(id, LENGTH, true).unwrap();
    let length = parameter(&s, id);
    let half = s.add_parameter("half", formula("d1 / 2"), Unit::MM, "").unwrap();
    let before = s.sketch(id).unwrap().clone();
    for (what, fault) in [
        (Entity::Point(SketchNode::ORIGIN as usize), Fault::Refused),
        (Entity::Point(1), Fault::Refused),
        (Entity::Curve(0), Fault::Missing),
    ] {
        assert_eq!(s.erase(id, what).unwrap_err().fault, fault, "{what:?}");
        let sketch = s.sketch(id).unwrap();
        assert_eq!((&sketch.drawing, sketch.version), (&before.drawing, before.version));
        assert_eq!(sketch.rules.constraints, before.rules.constraints);
        assert_eq!(s.parameter_value(half).unwrap(), 5.0);
    }
    s.delete_parameter(half).unwrap();
    s.erase(id, Entity::Curve(0)).unwrap();
    assert!(s.parameter(length).is_err());
    let drawing = &s.sketch(id).unwrap().drawing;
    assert!(drawing.has(Entity::Point(0)) && !drawing.has(Entity::Point(1)), "the origin stays");
}
