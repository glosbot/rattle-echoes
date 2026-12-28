// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Places of occurrences that were moved by hand, in the history.

use crate::marker::there_and_back;
use crate::rules::session;
use design::*;
use geom::Frame;
use num::{Fault, Matrix, Vec3};

fn at(x: f64) -> Matrix {
    Matrix { origin: Vec3::new(x, 0.0, 0.0), ..Matrix::IDENTITY }
}

fn x_of(s: &Session, id: OccurrenceId) -> f64 {
    s.occurrence(id).unwrap().place.origin.x
}

/// Two occurrences next to each other.
fn pair() -> (Session, [OccurrenceId; 2]) {
    let mut s = session();
    let root = s.root();
    let pair = [0.0, 10.0].map(|x| s.add_new_component(root, at(x)).unwrap());
    (s, pair)
}

#[test]
fn a_snapshot_keeps_what_was_moved_by_hand() {
    let (mut s, [first, second]) = pair();
    assert!(s.moved_by_hand().is_empty(), "where they were put is in the history already");
    assert_eq!(s.add_snapshot().unwrap_err().fault, Fault::Refused);
    s.set_path_matrix(&[second], at(30.0)).unwrap();
    s.set_path_matrix(&[second], at(40.0)).unwrap();
    s.set_path_matrix(&[first], at(0.0)).unwrap();
    assert_eq!(s.moved_by_hand(), [second]);

    let snapshot = s.add_snapshot().unwrap();
    assert!(s.moved_by_hand().is_empty());
    let last = s.history().last().unwrap().thing;
    assert_eq!((last, s.name(last).unwrap().as_str()), (Thing::Snapshot(snapshot), "Snapshot1"));
    s.move_marker(2).unwrap();
    assert_eq!((x_of(&s, second), s.is_alive(last)), (10.0, false));
    s.move_marker(3).unwrap();
    assert_eq!(x_of(&s, second), 40.0);
    s.delete(last).unwrap();
    assert_eq!((x_of(&s, second), s.history().len()), (10.0, 2));
    there_and_back(&mut s).unwrap();
}

/// What was moved after a snapshot is in no entry, so the marker leaves it alone.
#[test]
fn later_moves_stay_when_the_marker_passes() {
    let (mut s, [_, second]) = pair();
    s.set_path_matrix(&[second], at(40.0)).unwrap();
    s.add_snapshot().unwrap();
    s.set_path_matrix(&[second], at(50.0)).unwrap();
    s.move_marker(2).unwrap();
    assert_eq!((x_of(&s, second), s.moved_by_hand()), (50.0, vec![second]));
    s.move_marker(3).unwrap();
    s.set_path_matrix(&[second], at(40.0)).unwrap();
    assert!(s.moved_by_hand().is_empty(), "it is back where the snapshot has it");
    there_and_back(&mut s).unwrap();
}

#[test]
fn a_new_step_undoes_the_moves_that_no_snapshot_keeps() {
    let (mut s, [first, second]) = pair();
    s.set_path_matrix(&[first], at(20.0)).unwrap();
    s.add_snapshot().unwrap();
    s.set_path_matrix(&[first], at(25.0)).unwrap();
    s.set_path_matrix(&[second], at(40.0)).unwrap();
    s.add_plane(s.root(), Frame::WORLD).unwrap();
    assert_eq!(s.moved_by_hand(), [first, second], "a plane is no step");
    assert!(s.report.assumed.is_empty());

    let refused = s.step(s.root(), "Extrude", |s, _| {
        assert_eq!((x_of(s, first), x_of(s, second)), (20.0, 10.0));
        Err(num::Error::refused("no"))
    });
    assert_eq!(refused.unwrap_err().text, "no");
    assert_eq!((x_of(&s, first), x_of(&s, second)), (20.0, 10.0), "they stay there although the step has failed");
    assert_eq!((s.moved_by_hand().len(), s.report.assumed.len()), (0, 2));
    s.step(s.root(), "Extrude", |_, _| Ok(())).unwrap();
    assert_eq!((x_of(&s, first), s.report.assumed.len()), (20.0, 2));
    there_and_back(&mut s).unwrap();
}

/// A part that a joint holds goes back to where the joint wants it, with the angle that the joint has now.
#[test]
fn joints_hold_after_a_move_is_undone() {
    let (mut s, [first, second]) = pair();
    let motion = Motion::revolute(&Frame::WORLD, Vec3::Z).unwrap();
    let joint = Joint::as_built([0, 1], [at(0.0), at(10.0)], motion).unwrap();
    let joint = s.add_joint(s.root(), "Revolute", [vec![first], vec![second]], joint, true).unwrap();
    s.set_path_matrix(&[second], at(40.0)).unwrap();
    s.change_joint(joint, |joint| joint.motions[0].value = 1.0).unwrap();
    let turned = x_of(&s, second);
    s.set_path_matrix(&[second], at(40.0)).unwrap();
    s.step(s.root(), "Extrude", |_, _| Ok(())).unwrap();
    assert!((x_of(&s, second) - turned).abs() < 1e-9 && (turned - 10.0 * 1.0_f64.cos()).abs() < 1e-9, "{turned}");
}

#[test]
fn what_a_joint_moves_needs_no_snapshot() {
    let (mut s, [first, second]) = pair();
    let motion = Motion::revolute(&Frame::WORLD, Vec3::Z).unwrap();
    let joint = Joint::as_built([0, 1], [at(0.0), at(10.0)], motion).unwrap();
    let joint = s.add_joint(s.root(), "Revolute", [vec![first], vec![second]], joint, true).unwrap();
    s.change_joint(joint, |joint| joint.motions[0].value = 1.0).unwrap();
    assert!((x_of(&s, second) - 10.0).abs() > 1.0);
    assert!(s.moved_by_hand().is_empty());
}

#[test]
fn a_direct_design_needs_no_snapshot() {
    let (mut s, [_, second]) = pair();
    s.set_path_matrix(&[second], at(40.0)).unwrap();
    s.set_parametric(false).unwrap();
    assert!(s.moved_by_hand().is_empty());
    s.set_path_matrix(&[second], at(50.0)).unwrap();
    assert!(s.moved_by_hand().is_empty() && s.add_snapshot().is_err());
    assert_eq!(x_of(&s, second), 50.0);
}
