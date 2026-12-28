// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pictures on planes, and views with a name.

use crate::rules::session;
use design::*;
use geom::Frame;
use num::{Matrix, Vec2, Vec3};

#[test]
fn a_picture_lies_on_its_plane_until_it_is_deleted() {
    let mut s = session();
    let root = s.root();
    let deck = Frame { origin: Vec3::new(0.0, 0.0, 28.0), ..Frame::WORLD };
    let id = s.add_canvas(root, deck, "photo.jpg").unwrap();
    let node = s.canvas(id).unwrap();
    assert_eq!((node.name.as_str(), node.file.as_str(), node.place), ("Canvas1", "photo.jpg", deck));
    assert_eq!((node.spread(), node.opacity, node.shown_through, node.selectable), (None, 50, true, false));
    let thing = Thing::Canvas(id);
    s.rename(thing, "Photo").unwrap();
    assert_eq!((s.name(thing).unwrap().as_str(), s.owner(thing).unwrap()), ("Photo", root));
    assert_eq!(s.find(&thing.token()), Some(thing));
    assert_eq!(s.history().len(), 1);
    s.delete(thing).unwrap();
    assert!(s.canvas(id).is_err() && s.find(&thing.token()).is_none());
    assert!(s.history().is_empty() && s.component(root).unwrap().canvases.is_empty());
}

/// It may be turned, mirrored and stretched, but its corners stay square.
#[test]
fn a_picture_keeps_its_right_angles() {
    let mut s = session();
    let id = s.add_canvas(s.root(), Frame::WORLD, "photo.jpg").unwrap();
    let spread = |right: [f64; 2], up: [f64; 2]| {
        let [right, up] = [right, up].map(|[x, y]| Vec2::new(x, y));
        Spread { corner: Vec2::new(-8.0, 3.0), right, up }
    };
    let turned = spread([217.0, -5.0], [10.0, 434.0]);
    s.spread_canvas(id, turned).unwrap();
    s.spread_canvas(id, spread([-3.0, 0.0], [0.0, 4.0])).unwrap();
    s.spread_canvas(id, turned).unwrap();
    for wrong in [spread([3.0, 0.0], [0.1, 4.0]), spread([0.0, 0.0], [0.0, 4.0]), spread([3.0, 0.0], [0.0, f64::NAN])] {
        assert!(s.spread_canvas(id, wrong).is_err(), "{wrong:?}");
    }
    assert_eq!(s.canvas(id).unwrap().spread(), Some(turned));
}

#[test]
fn a_picture_goes_with_its_component() {
    let mut s = session();
    let place = s.add_new_component(s.root(), Matrix::IDENTITY).unwrap();
    let inside = s.occurrence(place).unwrap().component;
    let id = s.add_canvas(inside, Frame::WORLD, "photo.jpg").unwrap();
    s.move_marker(0).unwrap();
    assert!(s.canvas(id).is_err());
    s.move_marker(2).unwrap();
    assert!(s.canvas(id).is_ok());
    s.delete(Thing::Occurrence(place)).unwrap();
    assert!(s.canvas(id).is_err() && s.history().is_empty());
}

#[test]
fn views_have_names_of_their_own() {
    let mut s = session();
    let camera = Camera { eye: Some(Vec3::Z), ..Camera::default() };
    let first = s.add_view("Lid", camera).unwrap();
    assert!(s.add_view("Lid", camera).is_err() && s.add_view("", camera).is_err());
    let second = s.add_view("Hinge", Camera::default()).unwrap();
    assert_eq!(s.all_views(), [first, second]);
    assert_eq!((s.view(first).unwrap().name.as_str(), s.view(first).unwrap().camera), ("Lid", camera));
    s.delete_view(first).unwrap();
    assert!(s.view(first).is_err() && s.delete_view(first).is_err());
    let again = s.add_view("Lid", Camera::default()).unwrap();
    assert_eq!(s.all_views(), [second, again]);
}

/// Without a window it is not known how far away the eye must be to see everything, only the direction.
#[test]
fn a_camera_keeps_what_was_asked_for() {
    let (eye, target) = (Vec3::new(0.0, -30.0, 40.0), Vec3::ZERO);
    let looking = Camera { eye: Some(eye), target: Some(target), height: Some(9.0), ..Camera::default() };
    let flat = Camera { lens: Some(Lens::Flat), up: Some(Vec3::Z), ..Camera::default() };
    let first = Camera::default().changed_by(&looking).changed_by(&flat);
    assert_eq!(first, Camera { lens: Some(Lens::Flat), up: Some(Vec3::Z), ..looking });
    let fitted = first.fitted(None);
    assert_eq!((fitted.eye, fitted.target, fitted.height), (None, None, None));
    assert_eq!((fitted.side, fitted.lens, fitted.up), (Some(Vec3::new(0.0, -0.6, 0.8)), first.lens, first.up));
    assert_eq!(fitted.fitted(None), fitted);
    // The box that is to be seen counts until somebody says how much is seen, also from another side.
    let around = Some([Vec3::ZERO, Vec3::X]);
    let boxed = first.fitted(around);
    assert_eq!(boxed, Camera { around, ..fitted });
    assert_eq!(boxed.changed_by(&Camera { side: Some(Vec3::Z), ..Camera::default() }).around, around);
    assert_eq!(boxed.changed_by(&looking), first);
    // A side takes the place of an eye, and the other way round.
    let above = first.changed_by(&Camera { side: Some(Vec3::Z), ..Camera::default() });
    assert_eq!((above.eye, above.target, above.height, above.side), (None, None, None, Some(Vec3::Z)));
    assert_eq!(above.changed_by(&looking), first);
    // So does a frame with a height.
    let framed = first.changed_by(&Camera { frame: Some([30.0, 20.0]), ..Camera::default() });
    assert_eq!((framed.frame, framed.height, framed.eye), (Some([30.0, 20.0]), None, first.eye));
    assert_eq!(framed.changed_by(&looking), first);
}
