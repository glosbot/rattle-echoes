// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Going back and forward in the history, and deleting what comes after the marker.

use crate::rules::{at, session};
use design::*;
use geom::Frame;
use num::{Fault, Matrix, Vec3};
use sketch::solver::{Along, Size};

/// Everything in the tree that going back and forward must bring back.
fn picture(s: &Session) -> String {
    let bodies: Vec<_> = s.bodies.iter().map(|b| (b.component, &b.name, b.version, b.alive, b.visible)).collect();
    let sketches: Vec<_> = s.sketches.iter().map(|k| (k.component, &k.name, k.version, k.alive)).collect();
    let features: Vec<_> =
        s.features.iter().map(|f| (f.component, &f.name, &f.bodies, f.suppressed, f.alive)).collect();
    let things = format!("{:?}\n{:?}\n{:?}\n{:?}", s.components, s.planes, s.axes, s.points);
    let moved = s.moved_by_hand();
    let parts = format!("{:?}\n{:?}\n{:?}\n{moved:?}", s.occurrences, s.joints, s.canvases);
    format!("{things}\n{parts}\n{bodies:?}\n{sketches:?}\n{features:?}\n{:?} {}", s.history(), s.marker())
}

/// Goes back to the beginning in a few leaps and forward again, then deletes everything. Says what is not as it was.
pub fn there_and_back(s: &mut Session) -> Result<(), String> {
    let all = s.history().len();
    let leaps = [all, all * 2 / 3, all / 3, 0];
    let mut pictures = Vec::new();
    for done in leaps {
        s.move_marker(done).map_err(|error| format!("going back to {done} of {all}: {error:?}"))?;
        if let Some(entry) = s.history().iter().skip(done).find(|entry| s.is_alive(entry.thing)) {
            return Err(format!("{:?} is still there at {done} of {all}", entry.thing));
        }
        pictures.push(picture(s));
    }
    for (done, before) in leaps.into_iter().zip(pictures).rev() {
        s.move_marker(done).map_err(|error| format!("going forward to {done} of {all}: {error:?}"))?;
        let after = picture(s);
        if let Some(other) = before.lines().zip(after.lines()).find(|(a, b)| a != b) {
            return Err(format!("at {done} of {all} it is not as it was: {other:?}").chars().take(2000).collect());
        }
    }
    s.move_marker(0).map_err(|error| format!("going back at last: {error:?}"))?;
    s.delete_after_marker().map_err(|error| format!("deleting everything: {error:?}"))?;
    let root = s.component(s.root()).unwrap();
    let left = (root.occurrences.len(), root.sketches.len(), root.features.len(), root.joints.len(), root.planes.len());
    if left != (0, 0, 0, 0, 0) || !s.history().is_empty() {
        return Err(format!("this is left after deleting everything: {left:?}"));
    }
    Ok(())
}

/// A box with a lid: components, a sketch, a plane, a picture, steps on one body, a joint that moves the lid. The
/// fifth of the ten entries is the case; the three after it are made in the case.
fn lamp() -> (Session, BodyId) {
    let mut s = session();
    let root = s.root();
    let sketch = s.add_sketch(root, Frame::WORLD).unwrap();
    s.draw(sketch, |drawing| drawing.point(Vec3::X)).unwrap();
    s.add_dimension(sketch, Size::Distance { from: SketchNode::ORIGIN as usize, to: 1, along: Along::Aligned }, true)
        .unwrap();
    let mut body = None;
    s.step(root, "Extrude", |s, _| s.add_body(root, at(1.0)).map(|id| body = Some(id))).unwrap();
    let body = body.unwrap();
    s.add_plane(root, Frame::WORLD).unwrap();
    s.step(root, "Fillet", |s, _| s.change_body(body, at(2.0))).unwrap();
    let case = s.add_new_component(root, Matrix::IDENTITY).unwrap();
    let inside = s.occurrence(case).unwrap().component;
    s.add_sketch(inside, Frame::WORLD).unwrap();
    s.add_canvas(inside, Frame::WORLD, "lamp.png").unwrap();
    s.step(inside, "Extrude", |s, _| s.add_body(inside, at(5.0)).map(|_| ())).unwrap();
    let place = Matrix { origin: Vec3::new(9.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let lid = s.add_occurrence(root, inside, place).unwrap();
    let motion = Motion::revolute(&Frame::WORLD, Vec3::Z).unwrap();
    let joint = Joint::as_built([0, 1], [Matrix::IDENTITY, place], motion).unwrap();
    let id = s.add_joint(root, "Revolute", [vec![case], vec![lid]], joint, true).unwrap();
    s.change_joint(id, |joint| joint.motions[0].value = 0.5).unwrap();
    (s, body)
}

fn x_of(s: &Session, id: BodyId) -> f64 {
    s.body(id).unwrap().shape.mesh.points[0].x
}

#[test]
fn going_back_and_forward_changes_nothing() {
    let (mut s, body) = lamp();
    let root = s.root();
    assert_eq!((s.marker(), s.history().len()), (10, 10));
    s.move_marker(3).unwrap();
    assert_eq!(x_of(&s, body), 1.0, "before the fillet");
    let node = s.component(root).unwrap();
    assert_eq!((node.sketches.len(), node.planes.len(), node.features.len()), (1, 1, 1));
    assert!(node.occurrences.is_empty() && node.joints.is_empty());
    assert_eq!(s.all_components(), [root]);
    s.move_marker(10).unwrap();
    assert_eq!(x_of(&s, body), 2.0);
    assert!(s.move_marker(11).is_err());
    there_and_back(&mut s).unwrap();
}

#[test]
fn after_deleting_everything_the_design_is_empty_and_goes_on() {
    let (mut s, body) = lamp();
    let root = s.root();
    s.set_attribute(Thing::Component(root), "group", "owner", "me").unwrap();
    s.move_marker(0).unwrap();
    assert!(s.parameter_named("d1").is_some(), "it could still come back");
    s.delete_after_marker().unwrap();
    assert!(s.parameter_named("d1").is_none() && s.body(body).is_err() && s.component(root).unwrap().bodies.is_empty());
    assert_eq!(s.attribute(Thing::Component(root), "group", "owner").unwrap().value, "me");
    assert_eq!((s.marker(), s.history().len()), (0, 0));
    let sketch = s.add_sketch(root, Frame::WORLD).unwrap();
    assert_eq!(s.name(Thing::Sketch(sketch)).unwrap(), "Sketch2", "a number is not given twice");
    assert_eq!(s.marker(), 1);
}

#[test]
fn a_dimension_in_a_formula_keeps_the_later_entries() {
    let (mut s, _) = lamp();
    s.add_parameter("other", Input::Formula("d1 * 2".to_string()), Unit::MM, "").unwrap();
    s.move_marker(0).unwrap();
    assert_eq!(s.delete_after_marker().unwrap_err().fault, Fault::Missing);
    s.move_marker(10).unwrap();
}

#[test]
fn a_new_entry_goes_in_front_of_the_later_ones() {
    let (mut s, body) = lamp();
    let root = s.root();
    s.add_group(2, 4).unwrap();
    s.move_marker(3).unwrap();
    let plane = s.add_plane(root, Frame::WORLD).unwrap();
    assert_eq!((s.history()[3].thing, s.marker(), s.history().len()), (Thing::Plane(plane), 4, 11));
    assert!(s.history()[3].group.is_some(), "it stands inside the group");
    s.move_marker(11).unwrap();
    assert_eq!(x_of(&s, body), 2.0);

    s.move_marker(4).unwrap();
    s.step(root, "Chamfer", |s, _| s.change_body(body, at(7.0))).unwrap();
    let error = s.move_marker(12).unwrap_err();
    assert_eq!(error.fault, Fault::Missing, "the fillet would have to be worked out again: {error:?}");
    assert_eq!((s.marker(), x_of(&s, body)), (5, 7.0));
    s.delete(s.history()[4].thing).unwrap();
    s.move_marker(11).unwrap();
}

#[test]
fn what_no_step_has_done_comes_back_too() {
    let (mut s, body) = lamp();
    s.delete(Thing::Body(body)).unwrap();
    s.move_marker(2).unwrap();
    assert_eq!(x_of(&s, body), 1.0);
    s.move_marker(10).unwrap();
    assert!(s.body(body).is_err(), "it was deleted at the end");
    there_and_back(&mut s).unwrap();
}

#[test]
fn what_was_deleted_does_not_come_back() {
    let (mut s, _) = lamp();
    let case = s.component(s.root()).unwrap().occurrences[0];
    s.move_marker(5).unwrap();
    s.delete(Thing::Occurrence(case)).unwrap();
    assert_eq!((s.marker(), s.history().len()), (4, 8), "the joint has lost a part");
    // The other occurrence is further on and brings the component back, with what is made in it before that.
    s.move_marker(7).unwrap();
    assert_eq!(s.all_components().len(), 1);
    s.move_marker(8).unwrap();
    let [lid] = s.component(s.root()).unwrap().occurrences[..] else { panic!("one is left") };
    let inside = s.component(s.occurrence(lid).unwrap().component).unwrap();
    assert_eq!((inside.sketches.len(), inside.canvases.len()), (1, 1));
    assert_eq!((inside.features.len(), inside.bodies.len()), (1, 1));
    assert_eq!(x_of(&s, inside.bodies[0]), 5.0);
    there_and_back(&mut s).unwrap();
}

#[test]
fn deleting_something_else_does_not_touch_the_later_entries() {
    let (mut s, _) = lamp();
    s.move_marker(4).unwrap();
    let other = s.add_new_component(s.root(), Matrix::IDENTITY).unwrap();
    s.delete(Thing::Occurrence(other)).unwrap();
    assert_eq!((s.marker(), s.history().len()), (4, 10));
    s.move_marker(10).unwrap();
    assert_eq!(s.component(s.root()).unwrap().joints.len(), 1);

    s.move_marker(5).unwrap();
    s.delete_after_marker().unwrap();
    assert_eq!(s.all_components().len(), 2, "the case is still there, without anything in it");
    there_and_back(&mut s).unwrap();
}

#[test]
fn a_sketch_that_comes_back_follows_its_parameter() {
    let mut s = session();
    let width = s.add_parameter("width", Input::Formula("4 mm".to_string()), Unit::MM, "").unwrap();
    let sketch = s.add_sketch(s.root(), Frame::WORLD).unwrap();
    s.draw(sketch, |drawing| drawing.point(Vec3::X)).unwrap();
    let own = s
        .add_dimension(sketch, Size::Distance { from: SketchNode::ORIGIN as usize, to: 1, along: Along::Aligned }, true)
        .unwrap();
    let own = s.sketch(sketch).unwrap().rules.dimension(own).unwrap().parameter;
    s.set_parameter(own, Input::Formula("width".to_string())).unwrap();
    let length = |s: &Session| {
        let points = &s.sketch(sketch).unwrap().drawing.points;
        (points[0] - points[1]).length()
    };
    assert!((length(&s) - 4.0).abs() < 1e-9);
    s.move_marker(0).unwrap();
    s.set_parameter(width, Input::Formula("7 mm".to_string())).unwrap();
    s.move_marker(1).unwrap();
    assert!((length(&s) - 7.0).abs() < 1e-9);
}
