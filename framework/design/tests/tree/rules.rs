// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The rules of the tree, one by one.

use body::{Body, Mesh, Shapes};
use design::*;
use geom::Frame;
use material::{Library, Origin};
use num::{Error, Matrix, Result, Vec3};
use std::rc::Rc;

/// Moves the points of a body. That is all that these tests look at.
struct Points;

impl Kernel for Points {
    fn moved(&self, _: &mut Shapes, body: &Body, matrix: &Matrix) -> Result<Body> {
        let mut body = body.clone();
        for point in &mut body.mesh.points {
            *point = matrix.point(*point);
        }
        Ok(body)
    }
}

pub fn session() -> Session {
    Session::new(Rc::new(Points))
}

/// A stand-in for a body, known by the place of its one point.
pub fn at(x: f64) -> Body {
    Body {
        mesh: Mesh { points: vec![Vec3::new(x, 0.0, 0.0)], triangles: Vec::new(), surfaces: Vec::new() },
        solid: true,
    }
}

fn x_of(session: &Session, id: BodyId) -> f64 {
    session.body(id).unwrap().shape.mesh.points[0].x
}

fn shift(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { origin: Vec3::new(x, y, z), ..Matrix::IDENTITY }
}

/// A quarter turn about z, then a shift.
fn turn(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { x: Vec3::new(0.0, 1.0, 0.0), y: Vec3::new(-1.0, 0.0, 0.0), ..shift(x, y, z) }
}

/// Our own materials and looks.
fn library() -> Library {
    Library::plain().unwrap()
}

fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-12
}

#[test]
fn a_component_used_twice_shows_its_content_twice() {
    let mut s = session();
    let root = s.root();
    let shelf = s.add_new_component(root, shift(100.0, 0.0, 0.0)).unwrap();
    let shelf_component = s.occurrence(shelf).unwrap().component;
    let screw = s.add_new_component(shelf_component, turn(0.0, 5.0, 0.0)).unwrap();
    let screw_component = s.occurrence(screw).unwrap().component;
    let second = s.add_occurrence(root, shelf_component, shift(0.0, 0.0, 7.0)).unwrap();
    s.rename(Thing::Component(shelf_component), "Shelf").unwrap();
    s.rename(Thing::Component(screw_component), "Screw").unwrap();

    let paths = s.paths(root).unwrap();
    assert_eq!(paths, [vec![shelf], vec![shelf, screw], vec![second], vec![second, screw]]);
    let names: Vec<String> = paths.iter().map(|path| s.path_name(path).unwrap()).collect();
    assert_eq!(names, ["Shelf:1", "Shelf:1+Screw:1", "Shelf:2", "Shelf:2+Screw:1"]);

    let place = s.path_matrix(&[shelf, screw]).unwrap();
    assert!(near(place.point(Vec3::new(1.0, 0.0, 0.0)), Vec3::new(100.0, 6.0, 0.0)));
    s.occurrence_mut(second).unwrap().visible = false;
    assert!(s.path_visible(&[shelf, screw]).unwrap());
    assert!(!s.path_visible(&[second, screw]).unwrap());

    // The place of an inner occurrence is set as seen from the root.
    s.set_path_matrix(&[shelf, screw], shift(1.0, 2.0, 3.0)).unwrap();
    assert!(near(s.path_matrix(&[shelf, screw]).unwrap().origin, Vec3::new(1.0, 2.0, 3.0)));
    assert!(near(s.path_matrix(&[second, screw]).unwrap().origin, Vec3::new(-99.0, 2.0, 10.0)));
}

#[test]
fn each_place_in_which_a_component_is_shown_is_seen_once() {
    let mut s = session();
    let root = s.root();
    let shelf = s.add_new_component(root, shift(100.0, 0.0, 0.0)).unwrap();
    let shelf_component = s.occurrence(shelf).unwrap().component;
    let screw = s.add_new_component(shelf_component, turn(0.0, 5.0, 0.0)).unwrap();
    let screw_component = s.occurrence(screw).unwrap().component;
    let seen = |s: &Session, from, to| -> Vec<Vec3> {
        s.places_seen(from, to).unwrap().iter().map(|place| place.point(Vec3::new(1.0, 0.0, 0.0))).collect()
    };
    assert_eq!(seen(&s, screw_component, root), [Vec3::new(100.0, 6.0, 0.0)]);
    assert_eq!(seen(&s, root, shelf_component), [Vec3::new(-99.0, 0.0, 0.0)]);
    assert_eq!(s.places_seen(screw_component, screw_component).unwrap(), [Matrix::IDENTITY]);

    // From another shelf every screw is seen: its own and the one that stands 7 away, in both directions.
    let second = s.add_occurrence(root, shelf_component, shift(100.0, 0.0, 7.0)).unwrap();
    let heights: Vec<f64> = seen(&s, screw_component, shelf_component).iter().map(|point| point.z).collect();
    assert_eq!(heights, [0.0, 7.0, -7.0]);
    // A second one in the same place is no other place.
    s.add_occurrence(root, shelf_component, shift(100.0, 0.0, 7.0)).unwrap();
    assert_eq!(s.places_seen(screw_component, root).unwrap().len(), 2);

    s.occurrence_mut(second).unwrap().visible = false;
    s.occurrence_mut(shelf).unwrap().visible = false;
    assert_eq!(seen(&s, screw_component, root), [Vec3::new(100.0, 6.0, 7.0)]);
    s.occurrence_mut(screw).unwrap().visible = false;
    assert!(s.places_seen(screw_component, root).unwrap().is_empty());
    // One that stands nowhere sees nothing and is not seen.
    let loose = s.add_component("Loose");
    assert!(s.places_seen(loose, root).unwrap().is_empty() && s.places_seen(root, loose).unwrap().is_empty());
}

#[test]
fn a_part_holds_one_component_and_an_open_design_takes_more() {
    let mut s = session();
    let root = s.root();
    assert_eq!(s.intent(), Intent::Open);
    s.set_intent(Intent::Part).unwrap();
    let error = s.add_new_component(root, Matrix::IDENTITY).unwrap_err();
    assert!(error.text.contains("Part Design documents can only contain one component"), "{error}");
    assert!(s.component(root).unwrap().occurrences.is_empty());

    s.set_intent(Intent::Open).unwrap();
    s.add_new_component(root, Matrix::IDENTITY).unwrap();
    assert!(s.set_intent(Intent::Part).is_err());
    assert_eq!(s.intent(), Intent::Open);

    s.set_intent(Intent::Assembly).unwrap();
    assert_eq!(s.intent(), Intent::Assembly);
    s.add_body(root, at(0.0)).unwrap();
    s.set_intent(Intent::Assembly).unwrap();
    assert_eq!(s.intent(), Intent::Hybrid);
}

#[test]
fn a_component_cannot_be_inside_itself() {
    let mut s = session();
    let outer = s.add_new_component(s.root(), Matrix::IDENTITY).unwrap();
    let outer = s.occurrence(outer).unwrap().component;
    let inner = s.add_new_component(outer, Matrix::IDENTITY).unwrap();
    let inner = s.occurrence(inner).unwrap().component;
    assert!(s.add_occurrence(inner, outer, Matrix::IDENTITY).is_err());
    assert!(s.add_occurrence(inner, inner, Matrix::IDENTITY).is_err());
    assert!(s.add_occurrence(outer, s.root(), Matrix::IDENTITY).is_err());
}

#[test]
fn what_is_deleted_stays_away_with_its_content() {
    let mut s = session();
    let first = s.add_new_component(s.root(), Matrix::IDENTITY).unwrap();
    let component = s.occurrence(first).unwrap().component;
    let second = s.add_occurrence(s.root(), component, Matrix::IDENTITY).unwrap();
    let body = s.add_body(component, at(1.0)).unwrap();
    let sketch = s.add_sketch(component, Frame::WORLD).unwrap();

    s.delete(Thing::Occurrence(first)).unwrap();
    assert!(!s.is_alive(Thing::Occurrence(first)));
    assert!(s.is_alive(Thing::Body(body)), "the component is still used once");
    s.delete(Thing::Occurrence(second)).unwrap();
    for thing in [Thing::Component(component), Thing::Body(body), Thing::Sketch(sketch)] {
        assert!(!s.is_alive(thing), "{thing:?}");
        assert!(s.name(thing).is_err());
    }
    assert!(s.history().is_empty());
    assert!(s.delete(Thing::Occurrence(second)).is_err());
    assert!(s.delete(Thing::Component(s.root())).is_err());
    let plane = s.component(s.root()).unwrap().origin_planes[0];
    assert!(s.delete(Thing::Plane(plane)).is_err());
}

#[test]
fn tokens_find_their_things_until_these_are_deleted() {
    let mut s = session();
    let body = Thing::Body(s.add_body(s.root(), at(1.0)).unwrap());
    let occurrence = Thing::Occurrence(s.add_new_component(s.root(), Matrix::IDENTITY).unwrap());
    let root = Thing::Component(s.root());
    for thing in [Thing::Design, root, body, occurrence] {
        assert_eq!(s.find(&thing.token()), Some(thing));
    }
    s.rename(body, "Lid").unwrap();
    assert_eq!(s.find(&body.token()), Some(body));
    s.delete(body).unwrap();
    assert_eq!(s.find(&body.token()), None);
    for nonsense in ["", "body", "body-", "body-000000", "body-99", "lid-000001", "body-000001x"] {
        assert_eq!(s.find(nonsense), None, "{nonsense}");
    }
}

#[test]
fn an_undone_step_gives_the_bodies_back() {
    let mut s = session();
    let root = s.root();
    let mut made = BodyId(0);
    let first = s
        .step(root, "Extrude", |s, _| {
            made = s.add_body(s.root(), at(1.0))?;
            Ok(())
        })
        .unwrap();
    let second = s.step(root, "Combine", |s, _| s.change_body(made, at(2.0))).unwrap();
    let third = s.step(root, "Remove", |s, _| s.remove_body(made)).unwrap();
    assert!(!s.is_alive(Thing::Body(made)));
    assert!(s.delete(Thing::Feature(first)).is_err(), "later steps changed the same body");

    s.delete(Thing::Feature(third)).unwrap();
    assert_eq!(x_of(&s, made), 2.0);
    s.delete(Thing::Feature(second)).unwrap();
    assert_eq!(x_of(&s, made), 1.0);
    s.delete(Thing::Feature(first)).unwrap();
    assert!(!s.is_alive(Thing::Body(made)));
    assert!(s.component(root).unwrap().bodies.is_empty());
    assert!(s.history().is_empty());
}

#[test]
fn a_step_that_fails_leaves_nothing_behind() {
    let mut s = session();
    let root = s.root();
    let body = s.add_body(root, at(1.0)).unwrap();
    let failed = s.step(root, "Combine", |s, _| {
        s.change_body(body, at(2.0))?;
        s.add_body(s.root(), at(3.0))?;
        Err(Error::refused("nothing to cut"))
    });
    assert!(failed.is_err());
    assert_eq!(x_of(&s, body), 1.0);
    assert_eq!(s.component(root).unwrap().bodies, [body]);
    assert!(s.component(root).unwrap().features.is_empty());
    assert!(s.history().is_empty());
}

/// Logs from Fusion show it: one names a failed `Combine4` twice, then `Combine5` twice, and so on up to `Combine27`,
/// with one join that works between the pairs. In another the pairs go from `Combine14` to `Combine37`: another build
/// stood in the document before and was cleared, and its numbers were not given again.
#[test]
fn a_step_that_fails_gives_its_number_back() {
    let mut s = session();
    let root = s.root();
    let combine = |s: &mut Session, works: bool| {
        let mut name = String::new();
        let step = s.step(root, "Combine", |s, id| {
            name = s.feature(id)?.name.clone();
            if works { Ok(()) } else { Err(Error::refused("ALL_TOOL_BODY_REFERENCE_LOST")) }
        });
        assert_eq!(step.is_ok(), works);
        (name, step.ok())
    };
    for number in 1..=3 {
        assert_eq!(combine(&mut s, false).0, format!("Combine{number}"));
        assert_eq!(combine(&mut s, false).0, format!("Combine{number}"));
        assert_eq!(combine(&mut s, true).0, format!("Combine{number}"));
    }
    // Another kind of step counts for itself.
    s.step(root, "Extrude", |_, _| Ok(())).unwrap();
    assert_eq!(s.component(root).unwrap().features.len(), 4);
}

#[test]
fn a_deleted_step_keeps_its_number() {
    let mut s = session();
    let root = s.root();
    let first = s.step(root, "Combine", |_, _| Ok(())).unwrap();
    s.delete(Thing::Feature(first)).unwrap();
    assert!(s.step(root, "Combine", |_, _| Err(Error::refused("nothing to cut"))).is_err());
    let next = s.step(root, "Combine", |_, _| Ok(())).unwrap();
    assert_eq!(s.feature(next).unwrap().name, "Combine2");
}

#[test]
fn a_copy_lies_where_the_body_was_seen() {
    let mut s = session();
    let root = s.root();
    let from = s.add_new_component(root, shift(10.0, 0.0, 0.0)).unwrap();
    let to = s.add_new_component(root, shift(0.0, 0.0, 0.0)).unwrap();
    let (a, b) = (s.occurrence(from).unwrap().component, s.occurrence(to).unwrap().component);
    let body = s.add_body(a, at(1.0)).unwrap();
    s.rename(Thing::Body(body), "Lid").unwrap();
    let copy = s.copy_body(body, &[from], b, &[to]).unwrap();
    assert_eq!(x_of(&s, copy), 11.0);
    assert_eq!(s.owner(Thing::Body(copy)), Ok(b));
    assert!(s.name(Thing::Body(copy)).unwrap().starts_with("Lid"));
    assert_eq!(x_of(&s, body), 1.0);
}

#[test]
fn groups_hold_neighbours_in_the_history() {
    let mut s = session();
    let root = s.root();
    let sketches: Vec<Thing> = (0..4).map(|_| Thing::Sketch(s.add_sketch(root, Frame::WORLD).unwrap())).collect();
    let group = s.add_group(1, 2).unwrap();
    let grouped = |s: &Session| s.history().iter().map(|entry| entry.group.is_some()).collect::<Vec<_>>();
    assert_eq!(grouped(&s), [false, true, true, false]);
    assert!(s.add_group(2, 3).is_err(), "one is in a group already");
    assert!(s.add_group(3, 4).is_err(), "there are only four");
    assert_eq!(s.groups(), [group]);
    s.delete(sketches[1]).unwrap();
    s.delete(sketches[2]).unwrap();
    assert!(s.groups().is_empty());
    assert_eq!(s.history().len(), 2);
}

#[test]
fn attributes_belong_to_one_thing() {
    let mut s = session();
    let root = Thing::Component(s.root());
    let body = Thing::Body(s.add_body(s.root(), at(1.0)).unwrap());
    assert_eq!(s.set_attribute(root, "notes", "model", "lamp"), Ok(true));
    assert_eq!(s.set_attribute(root, "notes", "model", "sign"), Ok(true));
    assert_eq!(s.set_attribute(body, "notes", "model", ""), Ok(false));
    assert_eq!(s.attribute(root, "notes", "model").unwrap().value, "sign");
    assert_eq!(s.attributes(root).len(), 1);
    assert!(s.attributes(body).is_empty());
}

/// They stay on a face while its body only moves, back and forth in the history too. A face of another shape is another
/// one, and then the session says that it does not know them all.
#[test]
fn attributes_on_faces() {
    let mut s = session();
    let root = s.root();
    let body = s.add_body(root, at(1.0)).unwrap();
    let face = |s: &Session, number| Bearer::Face(body, s.body(body).unwrap().version, number);
    let on_two = |s: &Session| s.attribute(face(s, 2), "notes", "side").map(|note| note.value.clone());
    let first = face(&s, 2);
    assert_eq!(s.set_attribute(first, "notes", "side", "left"), Ok(true));
    assert!(s.attributes(face(&s, 1)).is_empty() && s.attributes(Thing::Body(body)).is_empty());

    s.step(root, "Move", |s, _| s.move_body(body, &shift(5.0, 0.0, 0.0))).unwrap();
    assert_eq!(on_two(&s).as_deref(), Some("left"));
    assert!(s.set_attribute(first, "notes", "side", "right").is_err(), "the face stands somewhere else now");
    s.move_marker(0).unwrap();
    assert_eq!((on_two(&s).as_deref(), s.faces_followed()), (Some("left"), true));
    s.move_marker(1).unwrap();
    let copy = s.copy_body(body, &[], root, &[]).unwrap();
    s.write_like(copy, body).unwrap();
    assert_eq!(s.attributes(Bearer::Face(copy, s.body(copy).unwrap().version, 2)).len(), 1);

    let failed = |s: &mut Session, _| s.change_body(body, at(2.0)).and(Err(Error::refused("too thin")));
    s.step(root, "Extrude", failed).unwrap_err();
    assert_eq!((on_two(&s).as_deref(), s.faces_followed()), (Some("left"), true), "nothing has happened");
    s.step(root, "Extrude", |s, _| s.change_body(body, at(2.0))).unwrap();
    assert_eq!((on_two(&s), s.faces_followed()), (None, false));
}

/// Writing on a face after a move and then going back before the move: the older face does not have it.
#[test]
fn attributes_on_faces_and_the_marker() {
    let mut s = session();
    let root = s.root();
    let body = s.add_body(root, at(1.0)).unwrap();
    s.step(root, "Move", |s, _| s.move_body(body, &shift(5.0, 0.0, 0.0))).unwrap();
    let face = Bearer::Face(body, s.body(body).unwrap().version, 2);
    s.set_attribute(face, "notes", "side", "left").unwrap();
    assert!(s.faces_followed());
    s.move_marker(0).unwrap();
    assert!(!s.faces_followed());
}

#[test]
fn parameters_follow_each_other() {
    let mut s = session();
    let formula = |text: &str| Input::Formula(text.to_string());
    let wall = s.add_parameter("wall", Input::Value(2.0), Unit::MM, "").unwrap();
    let outer = s.add_parameter("outer", formula("20 mm + 2 * wall"), Unit::MM, "the outside").unwrap();
    assert_eq!(s.parameter_value(outer), Ok(24.0));
    assert_eq!(s.parameter_text(wall).unwrap(), "2 mm");
    assert_eq!(s.parameter_text(outer).unwrap(), "20 mm + 2 * wall");

    s.set_parameter(wall, formula("0.3 cm")).unwrap();
    assert_eq!(s.parameter_value(outer), Ok(26.0));
    assert!(s.set_parameter(wall, formula("outer / 2")).is_err(), "it would depend on itself");
    assert!(s.set_parameter(wall, formula("wall + 1 mm")).is_err());
    assert_eq!(s.parameter_value(wall), Ok(3.0));
    assert!(s.add_parameter("wall", Input::Value(1.0), Unit::MM, "").is_err());
    assert!(s.add_parameter("bad", formula("nothing * 2"), Unit::MM, "").is_err());
    assert_eq!(s.parameter_named("bad"), None);

    assert!(s.delete_parameter(wall).is_err(), "the outside needs it");
    s.delete_parameter(outer).unwrap();
    s.delete_parameter(wall).unwrap();
    assert!(s.user_parameters().is_empty());
}

#[test]
fn dimensions_are_numbered_through_the_design() {
    let mut s = session();
    let first = s.add_sketch(s.root(), Frame::WORLD).unwrap();
    let second = s.add_sketch(s.root(), Frame::WORLD).unwrap();
    s.add_parameter("d2", Input::Value(1.0), Unit::MM, "").unwrap();
    let a = s.add_dimension_parameter(first, 5.0, Unit::MM).unwrap();
    let b = s.add_dimension_parameter(second, 6.0, Unit::MM).unwrap();
    assert_eq!((s.parameter(a).unwrap().name.as_str(), s.parameter(b).unwrap().name.as_str()), ("d1", "d3"));
    assert_eq!(s.user_parameters().len(), 1);
}

#[test]
fn a_place_can_be_turned_back() {
    let place = turn(3.0, -4.0, 5.0);
    let point = Vec3::new(1.0, 2.0, 3.0);
    assert!(near(inverse(&place).unwrap().point(place.point(point)), point));
    let flat = Matrix { z: Vec3::new(0.0, 0.0, 0.0), ..Matrix::IDENTITY };
    assert!(inverse(&flat).is_err());
}

#[test]
fn the_users_looks_go_before_the_models_and_the_nearest_part_first() {
    let library = library();
    let mut s = session();
    let shelf = s.add_new_component(s.root(), Matrix::IDENTITY).unwrap();
    let component = s.occurrence(shelf).unwrap().component;
    let body = s.add_body(component, at(1.0)).unwrap();
    let seen = |s: &Session, face| s.look_seen(&library, &[shelf], body, face).unwrap();
    assert_eq!(seen(&s, None), None);

    // From the weakest to the strongest: each one hides those before it.
    let mut number = 0;
    for by in [By::Model, By::User] {
        for (on, origin) in [
            (Wearer::Component(s.root()), Origin::Component),
            (Wearer::Component(component), Origin::Component),
            (Wearer::Occurrence(shelf), Origin::Occurrence),
            (Wearer::Body(body), Origin::Body),
            (Wearer::Face(body, 0), Origin::Face),
        ] {
            let id = format!("look {number}");
            s.set_look(by, on, Some(&id)).unwrap();
            assert_eq!(seen(&s, Some(0)), Some(Seen { id, origin, by }));
            number += 1;
        }
    }
    assert_eq!(seen(&s, Some(1)).unwrap().id, "look 8", "another face shows the body's look");
    // Without a path the body is seen alone, so no occurrence counts.
    s.set_look(By::User, Wearer::Body(body), None).unwrap();
    assert_eq!(s.look_seen(&library, &[], body, None).unwrap().unwrap().id, "look 6");
    assert!(s.look_seen(&library, &[shelf, shelf], body, None).is_err());
}

#[test]
fn a_material_brings_its_look_at_the_end_of_the_turn_of_the_one_who_set_it() {
    let library = library();
    let mut s = session();
    let (root, body) = (Wearer::Component(s.root()), s.add_body(s.root(), at(1.0)).unwrap());
    let look = |s: &Session| s.look_seen(&library, &[], body, None).unwrap().unwrap();
    let material = |s: &Session| s.material_seen(&[], body).unwrap().unwrap();
    let seen = |id: &str, origin, by| Seen { id: id.to_string(), origin, by };
    s.set_material(By::Model, root, Some("maple-hard")).unwrap();
    assert_eq!(material(&s), seen("maple-hard", Origin::Component, By::Model));
    assert_eq!(look(&s), seen("wood-light", Origin::Material, By::Model));
    s.set_material(By::Model, Wearer::Body(body), Some("titanium-grade-5")).unwrap();
    assert_eq!(material(&s), seen("titanium-grade-5", Origin::Body, By::Model));
    assert_eq!(look(&s), seen("metal-polished", Origin::Material, By::Model));
    s.set_look(By::Model, root, Some("wood-light")).unwrap();
    assert_eq!(look(&s), seen("wood-light", Origin::Component, By::Model));

    // The user's material on the component hides the model's look and material on the body.
    s.set_material(By::User, root, Some("titanium-grade-5")).unwrap();
    assert_eq!(material(&s), seen("titanium-grade-5", Origin::Component, By::User));
    assert_eq!(look(&s), seen("metal-polished", Origin::Material, By::User));
    s.set_material(By::User, root, Some("unobtainium")).unwrap();
    assert!(s.look_seen(&library, &[], body, None).is_err(), "the library has no such material");
    s.set_look(By::User, root, Some("wood-light")).unwrap();
    assert_eq!(look(&s), seen("wood-light", Origin::Component, By::User));
    assert!(s.set_material(By::User, Wearer::Face(body, 0), Some("pla")).is_err());
}

#[test]
fn a_moved_body_keeps_the_numbers_of_its_faces() {
    let turned = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: Vec3::new(100.0, 0.0, 0.0) };
    let mirrored = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
    for matrix in [turned, mirrored] {
        let mut s = Session::new(Rc::new(Rattle));
        let shape = s.kernel.clone().cuboid(&mut s.shapes, &Frame::WORLD, Vec3::new(10.0, 20.0, 30.0)).unwrap();
        let body = s.add_body(s.root(), shape).unwrap();
        let before = s.topology(body).unwrap();
        s.move_body(body, &matrix).unwrap();
        let after = s.topology(body).unwrap();
        assert_eq!((before.faces.len(), after.faces.len()), (6, 6));
        for (before, after) in before.faces.iter().zip(&after.faces) {
            assert!((matrix.point(before.centre) - after.centre).length() < 1e-9);
        }
    }
}

#[test]
fn looks_follow_a_body_and_its_copies() {
    let mut s = session();
    let root = s.root();
    let body = s.add_body(root, at(1.0)).unwrap();
    let face = Wearer::Face(body, 2);
    s.set_look(By::Model, Wearer::Body(body), Some("red")).unwrap();
    s.set_opacity(By::Model, Wearer::Body(body), Some(0.5)).unwrap();
    s.set_look(By::Model, face, Some("blue")).unwrap();
    assert!(s.set_opacity(By::Model, Wearer::Body(body), Some(1.5)).is_err());

    let copy = s.copy_body(body, &[], root, &[]).unwrap();
    let worn = s.dress(By::Model, Wearer::Body(copy)).unwrap().unwrap();
    assert_eq!((worn.look.as_deref(), worn.opacity), (Some("red"), Some(0.5)));
    assert_eq!(s.dress(By::Model, Wearer::Face(copy, 2)).unwrap().unwrap().look.as_deref(), Some("blue"));

    let up = Matrix { origin: Vec3::new(0.0, 0.0, 5.0), ..Matrix::IDENTITY };
    let moved = s.step(root, "Move", |s, _| s.move_body(body, &up)).unwrap();
    assert_eq!(s.body(body).unwrap().shape.mesh.points[0].z, 5.0);
    assert_eq!(s.dress(By::Model, face).unwrap().unwrap().look.as_deref(), Some("blue"), "it is only somewhere else");
    s.set_look(By::Model, face, Some("green")).unwrap();
    s.delete(Thing::Feature(moved)).unwrap();
    assert_eq!(s.dress(By::Model, face).unwrap().unwrap().look.as_deref(), Some("blue"), "as before the move");

    let cut = s.step(root, "Combine", |s, _| s.change_body(body, at(2.0))).unwrap();
    assert_eq!(s.dress(By::Model, face).unwrap(), None, "the faces are others now");
    assert!(s.dress(By::Model, Wearer::Body(body)).unwrap().is_some());
    s.delete(Thing::Feature(cut)).unwrap();
    assert!(s.dress(By::Model, face).unwrap().is_some());
    s.delete(Thing::Body(body)).unwrap();
    assert!(s.dress(By::Model, Wearer::Body(body)).is_err());
}
