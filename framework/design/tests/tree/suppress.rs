// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Steps that are in the history without doing anything, and designs without a history.

use crate::marker::there_and_back;
use crate::rules::{at, session};
use design::*;
use geom::Frame;
use num::{Fault, Matrix};

/// A box, a fillet on it and a second box. The number of a shape says which step has made it.
fn boxes() -> (Session, [FeatureId; 3], BodyId) {
    let mut s = session();
    let root = s.root();
    let mut body = None;
    let extrude = s.step(root, "Extrude", |s, id| {
        body = Some(s.add_body(root, at(1.0))?);
        s.feature_mut(id)?.bodies.extend(body);
        Ok(())
    });
    let body_id = body.unwrap();
    let fillet = s.step(root, "Fillet", |s, id| {
        s.feature_mut(id)?.bodies.push(body_id);
        s.change_body(body_id, at(2.0))
    });
    let other = s.step(root, "Extrude", |s, _| s.add_body(root, at(5.0)).map(|_| ()));
    (s, [extrude, fillet, other].map(Result::unwrap), body_id)
}

fn x_of(s: &Session, id: BodyId) -> f64 {
    s.body(id).unwrap().shape.mesh.points[0].x
}

#[test]
fn a_suppressed_step_does_nothing_until_it_is_wanted_again() {
    let (mut s, [_, fillet, _], body) = boxes();
    let version = s.body(body).unwrap().version;
    s.suppress(fillet, true).unwrap();
    s.suppress(fillet, true).unwrap();
    assert_eq!((x_of(&s, body), s.feature(fillet).unwrap().suppressed), (1.0, true));
    assert_eq!((s.history().len(), s.marker()), (3, 3), "it keeps its place");
    assert_eq!(s.features_of(s.root(), "Fillet").unwrap(), [fillet]);
    assert!(s.feature_bodies(fillet).unwrap().is_empty());
    s.suppress(fillet, false).unwrap();
    assert_eq!((x_of(&s, body), s.body(body).unwrap().version), (2.0, version));
    assert_eq!(s.feature_bodies(fillet).unwrap(), [body]);
}

#[test]
fn the_marker_passes_a_suppressed_step() {
    let (mut s, [extrude, fillet, _], body) = boxes();
    s.suppress(fillet, true).unwrap();
    s.move_marker(1).unwrap();
    assert_eq!(x_of(&s, body), 1.0);
    assert!(s.suppress(fillet, false).is_err(), "it is not there yet");
    s.move_marker(2).unwrap();
    assert_eq!((x_of(&s, body), s.feature(fillet).unwrap().suppressed), (1.0, true));
    s.suppress(fillet, false).unwrap();
    s.move_marker(3).unwrap();
    assert_eq!(x_of(&s, body), 2.0);

    // With the step that made it, the body goes; the marker does not bring it back.
    s.suppress(fillet, true).unwrap();
    s.suppress(extrude, true).unwrap();
    assert!(s.body(body).is_err());
    s.move_marker(0).unwrap();
    s.move_marker(3).unwrap();
    assert_eq!(s.component(s.root()).unwrap().bodies.len(), 1);
    assert_eq!(s.suppress(fillet, false).unwrap_err().fault, Fault::Missing, "there is no body to round");
    there_and_back(&mut s).unwrap();
}

#[test]
fn later_steps_on_the_same_body_stand_in_the_way() {
    let (mut s, [_, fillet, _], body) = boxes();
    let root = s.root();
    let chamfer = s.step(root, "Chamfer", |s, _| s.change_body(body, at(7.0))).unwrap();
    let error = s.suppress(fillet, true).unwrap_err();
    assert_eq!((error.fault, x_of(&s, body)), (Fault::Missing, 7.0), "{error:?}");
    assert!(!s.feature(fillet).unwrap().suppressed);

    s.delete(Thing::Feature(chamfer)).unwrap();
    s.suppress(fillet, true).unwrap();
    s.step(root, "Chamfer", |s, _| s.change_body(body, at(8.0))).unwrap();
    assert_eq!(s.suppress(fillet, false).unwrap_err().fault, Fault::Missing);
    assert!(s.feature(fillet).unwrap().suppressed);
    s.delete(Thing::Feature(fillet)).unwrap();
    assert_eq!(x_of(&s, body), 8.0, "deleting it changes nothing");
    there_and_back(&mut s).unwrap();
}

#[test]
fn a_direct_design_keeps_what_was_made() {
    let (mut s, features, body) = boxes();
    let root = s.root();
    let sketch = s.add_sketch(root, Frame::WORLD).unwrap();
    let part = s.add_new_component(root, Matrix::IDENTITY).unwrap();
    s.move_marker(2).unwrap();
    assert_eq!(s.set_parametric(false).unwrap_err().fault, Fault::Refused, "three entries would be lost");
    assert!(s.is_parametric());
    s.move_marker(5).unwrap();

    s.set_parametric(false).unwrap();
    assert!(s.history().is_empty() && !s.is_parametric());
    assert_eq!((s.marker(), x_of(&s, body)), (0, 2.0));
    assert!(features.iter().all(|id| s.feature(*id).is_err()) && s.component(root).unwrap().features.is_empty());
    assert!(s.sketch(sketch).is_ok() && s.occurrence(part).is_ok());
    s.delete(Thing::Sketch(sketch)).unwrap();
    s.delete(Thing::Occurrence(part)).unwrap();
}

/// The logs of Fusion show the first case only. In the others the step stays, and the report says that this is assumed.
#[test]
fn a_body_that_is_deleted_takes_the_step_along_that_did_nothing_else() {
    let mut s = session();
    let root = s.root();
    let make = |s: &mut Session, sizes: &[f64]| {
        let mut made = Vec::new();
        let add = |s: &mut Session, _| {
            sizes.iter().try_for_each(|size| s.add_body(root, at(*size)).map(|body| made.push(body)))
        };
        s.step(root, "Extrude", add).unwrap();
        made
    };
    let names = |s: &Session| s.history().iter().map(|entry| s.name(entry.thing).unwrap()).collect::<Vec<_>>();
    let (alone, two, changed) = (make(&mut s, &[1.0]), make(&mut s, &[2.0, 3.0]), make(&mut s, &[4.0]));
    s.step(root, "Fillet", |s, _| s.change_body(changed[0], at(5.0))).unwrap();

    s.delete(Thing::Body(alone[0])).unwrap();
    assert_eq!(names(&s), ["Extrude2", "Extrude3", "Fillet1"]);
    assert_eq!(s.report, Report::default());
    s.delete(Thing::Body(two[0])).unwrap();
    s.delete(Thing::Body(changed[0])).unwrap();
    assert_eq!(names(&s), ["Extrude2", "Extrude3", "Fillet1"]);
    let stays = |step: &str, body: &str| format!("{step}, which made '{body}', stays when this body is deleted");
    assert_eq!(s.report.assumed, [stays("Extrude2", "Body2"), stays("Extrude3", "Body4")]);
    let left = [alone[0], two[0], two[1], changed[0]].map(|body| s.is_alive(Thing::Body(body)));
    assert_eq!(left, [false, false, true, false]);
}

#[test]
fn a_step_of_a_direct_design_is_gone_when_it_is_done() {
    let mut s = session();
    let root = s.root();
    s.set_parametric(false).unwrap();
    let body = s.add_body(root, at(1.0)).unwrap();
    let step = s.step(root, "Fillet", |s, id| {
        s.feature_mut(id)?.bodies.push(body);
        s.change_body(body, at(2.0))
    });
    assert!(s.feature(step.unwrap()).is_err() && s.history().is_empty());
    let failed = s.step(root, "Fillet", |s, _| {
        s.change_body(body, at(3.0))?;
        Err(num::Error::refused("too large"))
    });
    assert_eq!(failed.unwrap_err().text, "too large");
    assert_eq!(x_of(&s, body), 2.0, "nothing stays of a step that failed");
    s.add_plane(root, Frame::WORLD).unwrap();
    s.delete(Thing::Body(body)).unwrap();
    assert!(s.history().is_empty());

    s.set_parametric(true).unwrap();
    s.add_plane(root, Frame::WORLD).unwrap();
    assert_eq!((s.history().len(), s.component(root).unwrap().planes.len()), (1, 2), "the first has no entry");
}

/// A step that gets a second body later: both go and come back together.
#[test]
fn a_step_can_be_gone_on_with_unless_it_is_suppressed() {
    let mut s = session();
    let root = s.root();
    let base = s.step(root, "BaseFeature", |s, _| s.add_body(root, at(1.0)).map(|_| ())).unwrap();
    s.add_plane(root, Frame::WORLD).unwrap();
    s.reopen_step(base).unwrap();
    let second = s.add_body(root, at(2.0)).unwrap();
    s.close_step();
    let count = |s: &Session| s.component(root).unwrap().bodies.len();
    s.move_marker(0).unwrap();
    assert_eq!(count(&s), 0);
    s.move_marker(1).unwrap();
    assert_eq!((count(&s), x_of(&s, second)), (2, 2.0));

    s.suppress(base, true).unwrap();
    assert_eq!(count(&s), 0);
    assert_eq!(s.reopen_step(base).unwrap_err().fault, Fault::Refused);
    s.suppress(base, false).unwrap();
    assert_eq!(count(&s), 2);
    there_and_back(&mut s).unwrap();
}
