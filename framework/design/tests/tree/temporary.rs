// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that stand in no component and in no history.

use crate::rules::{at, session};
use design::*;
use material::By;
use num::Fault;

#[test]
fn a_temporary_body_is_nowhere_in_the_tree() {
    let mut s = session();
    let feature = s.add_feature(s.root(), "BaseFeature").unwrap();
    let body = s.add_temporary_body(at(1.0));
    let node = s.body(body).unwrap();
    assert!(node.temporary && !node.visible);
    assert_eq!(s.name(Thing::Body(body)).unwrap(), "");
    assert!(s.component(s.root()).unwrap().bodies.is_empty());
    assert_eq!(s.component_of(body).unwrap_err().fault, Fault::Refused);
    // The step was open, but it has not made this body, and a lasting one is still called Body1.
    s.delete(Thing::Feature(feature)).unwrap();
    assert!(s.is_alive(Thing::Body(body)));
    let lasting = s.add_body(s.root(), s.body(body).unwrap().shape.clone()).unwrap();
    assert_eq!(s.name(Thing::Body(lasting)).unwrap(), "Body1");
    assert_eq!(s.component(s.root()).unwrap().bodies, [lasting]);
}

#[test]
fn a_temporary_body_can_change_and_go_but_not_in_a_step() {
    let mut s = session();
    let body = s.add_temporary_body(at(1.0));
    let refused = s.step(s.root(), "Combine", |s, _| s.change_body(body, at(2.0))).unwrap_err();
    assert_eq!(refused.fault, Fault::Refused);
    let refused = s.step(s.root(), "Remove", |s, _| s.remove_body(body)).unwrap_err();
    assert_eq!(refused.fault, Fault::Refused);
    assert_eq!((s.body(body).unwrap().version, s.history().len()), (0, 0));

    s.change_body(body, at(2.0)).unwrap();
    assert_eq!(s.body(body).unwrap().version, 1);
    s.delete(Thing::Body(body)).unwrap();
    assert!(!s.is_alive(Thing::Body(body)));
}

/// A look on the component around it counts for a lasting body, not for a temporary one.
#[test]
fn a_temporary_body_wears_only_its_own() {
    let mut s = session();
    let root = s.root();
    s.set_material(By::Model, Wearer::Component(root), Some("steel")).unwrap();
    let body = s.add_temporary_body(at(1.0));
    let lasting = s.add_body(root, at(1.0)).unwrap();
    assert_eq!(s.material_seen(&[], lasting).unwrap().unwrap().id, "steel");
    assert!(s.material_seen(&[], body).unwrap().is_none());
    s.set_material(By::Model, Wearer::Body(body), Some("brass")).unwrap();
    s.dress_like(lasting, body, true).unwrap();
    assert_eq!(s.material_seen(&[], lasting).unwrap().unwrap().id, "brass");
}
