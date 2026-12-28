// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Joints in a design: what they move, and what goes when something goes.

use crate::rules::session;
use design::*;
use geom::Frame;
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

fn at(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { origin: Vec3::new(x, y, z), ..Matrix::IDENTITY }
}

fn near(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-9, "{a:?} is not {b:?}");
}

/// A component with three occurrences in a row, 10 mm apart along x.
fn row() -> (Session, [OccurrenceId; 3]) {
    let mut s = session();
    let parts = [0.0, 10.0, 20.0].map(|x| s.add_new_component(s.root(), at(x, 0.0, 0.0)).unwrap());
    (s, parts)
}

fn origin(s: &Session, id: OccurrenceId) -> Vec3 {
    s.occurrence(id).unwrap().place.origin
}

/// The second part turns around the z axis of the first one.
fn hinge(s: &Session, parts: [OccurrenceId; 2]) -> Joint {
    let places = parts.map(|id| s.path_matrix(&[id]).unwrap());
    Joint::as_built([0, 1], places, Motion::revolute(&Frame::WORLD, Vec3::Z).unwrap()).unwrap()
}

fn paths(parts: [OccurrenceId; 2]) -> [Vec<OccurrenceId>; 2] {
    parts.map(|id| vec![id])
}

#[test]
fn an_as_built_joint_leaves_its_parts_and_stands_in_the_history() {
    let (mut s, [a, b, c]) = row();
    let root = s.root();
    let joint = hinge(&s, [a, b]);
    let id = s.add_joint(root, "Revolute", paths([a, b]), joint, true).unwrap();
    near(origin(&s, b), Vec3::new(10.0, 0.0, 0.0));
    assert_eq!(s.name(Thing::Joint(id)).unwrap(), "Revolute1");
    assert_eq!(s.component(root).unwrap().joints, [id]);
    assert_eq!(s.history().last().unwrap().thing, Thing::Joint(id));
    assert_eq!(s.find(&Thing::Joint(id).token()), Some(Thing::Joint(id)));
    assert_eq!(
        (s.joints_on(a).unwrap(), s.joints_on(b).unwrap(), s.joints_on(c).unwrap()),
        (vec![id], vec![id], vec![])
    );
    s.rename(Thing::Joint(id), "Lid").unwrap();
    assert_eq!(s.joint(id).unwrap().name, "Lid");
}

#[test]
fn a_value_moves_the_part_that_is_not_grounded_and_goes_back_with_the_joint() {
    let (mut s, [a, b, _]) = row();
    let joint = hinge(&s, [a, b]);
    let id = s.add_joint(s.root(), "Revolute", paths([a, b]), joint, true).unwrap();
    s.change_joint(id, |joint| {
        joint.motions[0].high = Some(PI);
        joint.motions[0].value = FRAC_PI_2;
    })
    .unwrap();
    near(origin(&s, b), Vec3::new(0.0, 10.0, 0.0));
    near(origin(&s, a), Vec3::ZERO);

    let error = s.change_joint(id, |joint| joint.motions[0].value = 4.0).unwrap_err();
    assert!(error.text.contains("above the limit"), "{}", error.text);
    assert_eq!(s.joint(id).unwrap().joint.motions[0].value, FRAC_PI_2, "a refused change leaves nothing");
    near(origin(&s, b), Vec3::new(0.0, 10.0, 0.0));

    s.delete(Thing::Joint(id)).unwrap();
    near(origin(&s, b), Vec3::new(10.0, 0.0, 0.0));
    assert!(!s.is_alive(Thing::Joint(id)) && s.entry(Thing::Joint(id)).is_none());
    assert!(s.component(s.root()).unwrap().joints.is_empty());

    s.occurrence_mut(b).unwrap().grounded = true;
    let joint = hinge(&s, [a, b]);
    let id = s.add_joint(s.root(), "Revolute", paths([a, b]), joint, true).unwrap();
    s.change_joint(id, |joint| joint.motions[0].value = PI).unwrap();
    near(origin(&s, b), Vec3::new(10.0, 0.0, 0.0));
    // The hinge goes through the origin of a, which now turns the other way.
    near(origin(&s, a), Vec3::ZERO);
    near(s.occurrence(a).unwrap().place.x, -Vec3::X);
}

#[test]
fn a_joint_brings_its_parts_together_and_the_others_along() {
    let (mut s, [a, b, c]) = row();
    let root = s.root();
    let joint = hinge(&s, [b, c]);
    let late = s.add_joint(root, "Rigid", paths([b, c]), Joint { motions: Vec::new(), ..joint }, true).unwrap();
    // The bottom of b goes 5 mm above the origin of a.
    let frames = [Frame::WORLD, Frame::WORLD];
    let joint = Joint::between([0, 1], frames, true, 0.0, 5.0, Vec::new()).unwrap();
    let id = s.add_joint(root, "Rigid", paths([a, b]), joint.clone(), false).unwrap();
    near(origin(&s, b), Vec3::new(0.0, 0.0, 5.0));
    near(origin(&s, c), Vec3::new(10.0, 0.0, 5.0));
    assert!(!s.joint(id).unwrap().as_built && s.joint(late).unwrap().as_built);

    // The same two parts in another place: the two joints contradict each other.
    let before = s.history().len();
    let other = Joint { rest: at(0.0, 0.0, 6.0), ..joint };
    let error = s.add_joint(root, "Rigid", paths([a, b]), other, false).unwrap_err();
    assert!(error.text.contains("contradicts"), "{}", error.text);
    assert_eq!((s.history().len(), s.component(root).unwrap().joints.len()), (before, 2));
    near(origin(&s, b), Vec3::new(0.0, 0.0, 5.0));

    s.delete(Thing::Joint(id)).unwrap();
    near(origin(&s, b), Vec3::new(10.0, 0.0, 0.0));
    near(origin(&s, c), Vec3::new(20.0, 0.0, 0.0));
}

#[test]
fn a_joint_goes_with_its_part() {
    let (mut s, [a, b, c]) = row();
    let joint = hinge(&s, [a, b]);
    let id = s.add_joint(s.root(), "Revolute", paths([a, b]), joint, true).unwrap();
    s.change_joint(id, |joint| joint.motions[0].value = PI).unwrap();
    s.delete(Thing::Occurrence(c)).unwrap();
    assert!(s.is_alive(Thing::Joint(id)));
    s.delete(Thing::Occurrence(a)).unwrap();
    assert!(!s.is_alive(Thing::Joint(id)) && s.entry(Thing::Joint(id)).is_none());
    assert!(s.component(s.root()).unwrap().joints.is_empty());
    near(origin(&s, b), Vec3::new(-10.0, 0.0, 0.0));
}

#[test]
fn the_parts_are_two_different_ones_of_the_component() {
    let (mut s, [a, b, _]) = row();
    let (root, inside) = (s.root(), s.occurrence(a).unwrap().component);
    let deep = s.add_new_component(inside, at(0.0, 3.0, 0.0)).unwrap();
    let joint = hinge(&s, [a, b]);
    let mut add = |component, paths| s.add_joint(component, "Rigid", paths, joint.clone(), true);
    assert!(add(root, paths([a, a])).unwrap_err().text.contains("two different parts"));
    assert!(add(inside, paths([a, b])).unwrap_err().text.contains("its own component"));
    assert!(add(root, paths([deep, b])).unwrap_err().text.contains("its own component"));
    let error = add(root, [vec![a], vec![a, deep]]).unwrap_err();
    assert_eq!(error.fault, num::Fault::Missing, "{}", error.text);
}

#[test]
fn a_component_can_hold_what_is_in_it_and_never_moves() {
    let (mut s, [_, b, _]) = row();
    let place = s.path_matrix(&[b]).unwrap();
    let motions = Motion::slider(&Frame::WORLD, Vec3::Y).unwrap();
    let joint = Joint::as_built([0, 1], [Matrix::IDENTITY, place], motions).unwrap();
    let id = s.add_joint(s.root(), "Slider", [vec![], vec![b]], joint, true).unwrap();
    s.change_joint(id, |joint| joint.motions[0].value = 4.0).unwrap();
    near(origin(&s, b), Vec3::new(10.0, 4.0, 0.0));
}

#[test]
fn a_part_that_stands_twice_cannot_move_in_one_place_only() {
    let mut s = session();
    let root = s.root();
    let shelf = s.add_new_component(root, at(0.0, 0.0, 0.0)).unwrap();
    let inside = s.occurrence(shelf).unwrap().component;
    let part = s.add_new_component(inside, at(0.0, 0.0, 0.0)).unwrap();
    let second = s.add_occurrence(root, inside, at(0.0, 0.0, 50.0)).unwrap();
    let both = [vec![shelf, part], vec![second, part]];
    let places = [0, 1].map(|i: usize| s.path_matrix(&both[i]).unwrap());
    let motions = Motion::slider(&Frame::WORLD, Vec3::Z).unwrap();
    let id = s.add_joint(root, "Slider", both, Joint::as_built([0, 1], places, motions).unwrap(), true).unwrap();
    let error = s.change_joint(id, |joint| joint.motions[0].value = 1.0).unwrap_err();
    assert!(error.text.contains("in two places at once"), "{}", error.text);
    near(origin(&s, part), Vec3::ZERO);
}
