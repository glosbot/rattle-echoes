// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Materials and looks on the parts of a document: what counts, where it comes from, and the edits.

mod common;

use common::{json, small};
use io::json::Json;
use material::{
    Assigned, Assignment, Body, By, Error, Library, Occurrence, On, Origin, Parts, Property, Quantity, Sourced, Spot,
    Status, Total, Weighed, mass,
};

/// A box with a lid in it. The panel lies in the lid, the shell in the box, and the plate in the root. The lid is there a
/// second time, beside the box.
struct Built {
    occurrences: Vec<Occurrence>,
    bodies: Vec<Body>,
    /// Every body has this many flat faces. Face 2 goes from x = 2 to x = 3, and so on.
    faces: usize,
}

const PANEL: &str = "box:1/lid:1/panel";
const SHELL: &str = "box:1/shell";
const PLATE: &str = "plate";
const SECOND: &str = "lid:2/panel";

fn built() -> Built {
    let occurrence = |path: &str, component: &str, parent: Option<&str>| Occurrence {
        path: path.to_string(),
        component: component.to_string(),
        parent: parent.map(String::from),
    };
    let body = |id: &str, path: &str| Body { id: id.to_string(), path: path.to_string() };
    Built {
        occurrences: vec![
            occurrence("box:1", "box", None),
            occurrence("box:1/lid:1", "lid", Some("box:1")),
            occurrence("lid:2", "lid", None),
        ],
        bodies: vec![body(PANEL, "box:1/lid:1"), body(SHELL, "box:1"), body(PLATE, ""), body(SECOND, "lid:2")],
        faces: 6,
    }
}

impl Parts for Built {
    fn occurrences(&self) -> &[Occurrence] {
        &self.occurrences
    }

    fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    fn face(&self, body: &str, spot: &Spot) -> Option<usize> {
        let x = spot.point[0];
        let is_there = self.bodies.iter().any(|other| other.id == body) && spot.kind == "plane";
        (is_there && x >= 0.0 && x < self.faces as f64).then_some(x as usize)
    }
}

/// The small library with a look for each name, and a material for each name that has the look of the same name.
fn library(looks: &[&str], materials: &[&str]) -> Library {
    let mut library = small();
    for name in looks {
        assert_eq!(library.looks.duplicate("shiny", name).unwrap(), *name);
    }
    for name in materials {
        library.looks.duplicate("shiny", name).unwrap();
        assert_eq!(library.materials.duplicate("metal-a", name).unwrap(), *name);
        let mut material = library.materials.find(name).unwrap().clone();
        material.look = Some(name.to_string());
        library.change_material(material).unwrap();
    }
    library
}

fn on(on: On, id: &str, material: Option<&str>, look: Option<&str>) -> Assignment {
    let text = |id: Option<&str>| id.map(String::from);
    Assignment { on, id: id.to_string(), face: None, material: text(material), look: text(look), lost: false }
}

fn with_look(place: On, id: &str, look: &str) -> Assignment {
    on(place, id, None, Some(look))
}

fn with_material(place: On, id: &str, material: &str) -> Assignment {
    on(place, id, Some(material), None)
}

fn on_face(body: &str, x: f64, look: &str) -> Assignment {
    let spot = Spot { kind: "plane".to_string(), point: [x, 0.0, 0.0] };
    Assignment { face: Some(spot), ..with_look(On::Face, body, look) }
}

/// The look that is seen, where it comes from and who has set it.
fn seen(all: &Assigned<'_, Built>, library: &Library, body: &str, face: Option<usize>) -> (String, Origin, Option<By>) {
    let shown = all.look(library, body, face).unwrap();
    assert_eq!(shown.remark.is_some(), shown.by.is_none());
    (shown.look.head.id.clone(), shown.origin, shown.by)
}

fn code(error: &Error) -> (u16, String) {
    let (status, body) = error.answer("stock");
    let body = json(&body);
    match body.get("error").unwrap().get("code") {
        Some(Json::Text(code)) => (status, code.clone()),
        other => panic!("{other:?}"),
    }
}

/// Every level is set once by the user and once by the model, each with a look of its own. The one that is seen is taken
/// away, then the next one has to be seen, until nothing is left.
#[test]
fn the_order_of_looks_on_one_assembly_with_all_levels_set() {
    let build = built();
    let levels = [
        ("face", Origin::Face),
        ("body", Origin::Body),
        ("inner-occurrence", Origin::Occurrence),
        ("outer-occurrence", Origin::Occurrence),
        ("inner-component", Origin::Component),
        ("outer-component", Origin::Component),
        ("material-of-body", Origin::Material),
        ("material-of-inner", Origin::Material),
        ("material-of-outer", Origin::Material),
    ];
    let set = |who: &str, level: &str| {
        let id = format!("{who}-{level}");
        match level {
            "face" => on_face(PANEL, 2.5, &id),
            "body" => with_look(On::Body, PANEL, &id),
            "inner-occurrence" => with_look(On::Occurrence, "box:1/lid:1", &id),
            "outer-occurrence" => with_look(On::Occurrence, "box:1", &id),
            "inner-component" => with_look(On::Component, "lid", &id),
            "outer-component" => with_look(On::Component, "box", &id),
            "material-of-body" => with_material(On::Body, PANEL, &id),
            "material-of-inner" => with_material(On::Component, "lid", &id),
            _ => with_material(On::Component, "box", &id),
        }
    };
    let names = |materials: bool| {
        let names = levels.iter().filter(|(level, _)| level.starts_with("material") == materials);
        names.flat_map(|(level, _)| ["user", "model"].map(|who| format!("{who}-{level}"))).collect::<Vec<_>>()
    };
    let (looks, materials) = (names(false), names(true));
    let refer = |names: &[String]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    let (looks, materials) = (refer(&looks), refer(&materials));
    let looks: Vec<&str> = looks.iter().map(|name| name.as_str()).collect();
    let materials: Vec<&str> = materials.iter().map(|name| name.as_str()).collect();
    let library = library(&looks, &materials);

    // The order in the lists has no meaning, so the last level stands first.
    let list = |who: &str| levels.iter().rev().map(|(level, _)| set(who, level)).collect::<Vec<_>>();
    let (mut user, mut model) = (list("user"), list("model"));
    for (who, by) in [("user", By::User), ("model", By::Model)] {
        for (level, origin) in levels {
            let all = Assigned::new(&user, &model, &build);
            let expected = (format!("{who}-{level}"), origin, Some(by));
            assert_eq!(seen(&all, &library, PANEL, Some(2)), expected);
            // The face beside it and the body do not have what is set on this face.
            for face in [None, Some(1)] {
                let other = seen(&all, &library, PANEL, face);
                if level == "face" { assert_eq!(other.0, format!("{who}-body")) } else { assert_eq!(other, expected) }
            }
            let list = if by == By::User { &mut user } else { &mut model };
            list.pop();
        }
    }
    let all = Assigned::new(&user, &model, &build);
    assert_eq!(seen(&all, &library, PANEL, Some(2)), ("none".to_string(), Origin::None, None));
    assert_eq!(all.look(&library, PANEL, None).unwrap().remark, Some("no material"));
}

/// What belongs to other parts of the same assembly is not touched.
#[test]
fn a_look_counts_only_for_its_part() {
    let build = built();
    let library = library(&["a", "b", "c", "d"], &[]);
    let user = [
        with_look(On::Component, "lid", "a"),
        with_look(On::Occurrence, "lid:2", "b"),
        with_look(On::Component, "box", "c"),
        with_look(On::Body, PLATE, "d"),
    ];
    let all = Assigned::new(&user, &[], &build);
    let look = |body: &str| seen(&all, &library, body, None).0;
    assert_eq!([PANEL, SECOND, SHELL, PLATE].map(look), ["a", "b", "c", "d"]);
    let error = all.look(&library, "gone", None).unwrap_err();
    assert_eq!(error.to_string(), "the last build has no body \"gone\"");
}

#[test]
fn the_order_of_materials() {
    let build = built();
    let names = ["user-body", "user-lid", "user-box", "model-body", "model-lid", "model-box"];
    let library = library(&[], &names);
    let list = |who: &str| {
        vec![
            with_material(On::Component, "box", &format!("{who}-box")),
            with_material(On::Component, "lid", &format!("{who}-lid")),
            with_material(On::Body, PANEL, &format!("{who}-body")),
        ]
    };
    let (mut user, mut model) = (list("user"), list("model"));
    for name in names {
        let all = Assigned::new(&user, &model, &build);
        let found = all.material(&library, PANEL).unwrap().unwrap();
        let by = if name.starts_with("user") { By::User } else { By::Model };
        let origin = if name.ends_with("body") { Origin::Body } else { Origin::Component };
        assert_eq!((found.material.head.id.as_str(), found.origin, found.by), (name, origin, by));
        if by == By::User {
            user.pop()
        } else {
            model.pop()
        };
    }
    assert!(Assigned::new(&user, &model, &build).material(&library, PANEL).unwrap().is_none());
}

#[test]
fn a_material_without_a_look_sets_none() {
    let build = built();
    let mut library = library(&["blue"], &["steel"]);
    let mut material = library.materials.find("steel").unwrap().clone();
    material.look = None;
    library.change_material(material).unwrap();
    let user = [with_material(On::Body, PLATE, "steel")];
    let model = [with_look(On::Body, PLATE, "blue")];
    let look = |model: &[Assignment]| {
        let shown = Assigned::new(&user, model, &build).look(&library, PLATE, None).unwrap().clone();
        (shown.look.head.id.clone(), shown.origin, shown.by, shown.remark)
    };
    assert_eq!(look(&model), ("blue".to_string(), Origin::Body, Some(By::Model), None));
    assert_eq!(look(&[]), ("none".to_string(), Origin::None, None, Some("the material has no look")));
    // The look of the model's material does not count when the user has set another material.
    let other = [with_material(On::Body, PLATE, "metal-a")];
    assert_eq!(look(&other), ("none".to_string(), Origin::None, None, Some("the material has no look")));
}

/// Models set a material and a look one after the other, and sometimes the same part twice.
#[test]
fn the_model_may_set_a_part_more_than_once() {
    let build = built();
    let library = library(&["red", "blue"], &["steel"]);
    let model = [
        with_look(On::Body, PLATE, "red"),
        with_look(On::Body, PLATE, "blue"),
        with_material(On::Body, PLATE, "steel"),
    ];
    let all = Assigned::new(&[], &model, &build);
    assert_eq!(seen(&all, &library, PLATE, None), ("blue".to_string(), Origin::Body, Some(By::Model)));
    assert_eq!(all.material(&library, PLATE).unwrap().unwrap().material.head.id, "steel");
}

#[test]
fn an_id_that_the_library_does_not_have_is_an_error() {
    let build = built();
    let library = small();
    let looks = [with_look(On::Body, PLATE, "gone"), with_look(On::Component, "box", "shiny")];
    let all = Assigned::new(&looks, &[], &build);
    assert_eq!(all.look(&library, PLATE, None).unwrap_err().to_string(), "there is no look \"gone\"");
    let materials = [with_material(On::Body, SHELL, "gone"), with_material(On::Component, "box", "metal-a")];
    let all = Assigned::new(&materials, &[], &build);
    assert_eq!(all.material(&library, SHELL).unwrap_err().to_string(), "there is no material \"gone\"");
    assert_eq!(all.look(&library, SHELL, None).unwrap_err().to_string(), "there is no material \"gone\"");
}

#[test]
fn lists_the_faces_with_a_look_of_their_own() {
    let build = built();
    let library = library(&["red", "blue", "green"], &[]);
    let model = [on_face(PLATE, 1.5, "red"), on_face(PLATE, 4.5, "red"), on_face(SHELL, 0.5, "red")];
    let faces = |user: &[Assignment]| {
        let all = Assigned::new(user, &model, &build);
        let faces = all.faces(&library, PLATE).unwrap();
        faces.iter().map(|(face, shown)| (*face, shown.look.head.id.clone(), shown.by.unwrap())).collect::<Vec<_>>()
    };
    let (red, blue) = ("red".to_string(), "blue".to_string());
    assert_eq!(faces(&[]), [(1, red.clone(), By::Model), (4, red.clone(), By::Model)]);
    let one = on_face(PLATE, 4.1, "blue");
    assert_eq!(faces(&[one.clone()]), [(1, red, By::Model), (4, blue.clone(), By::User)]);
    // The user's look on the body goes before the model's on a face.
    assert_eq!(faces(&[with_look(On::Body, PLATE, "green"), one]), [(4, blue, By::User)]);
}

#[test]
fn assigns_and_clears() {
    let build = built();
    let library = library(&["red", "blue"], &["steel"]);
    let assign = |list: &[Assignment], new: Assignment| Assigned::new(list, &[], &build).assign(&library, new).unwrap();
    let parts = [
        with_look(On::Component, "lid", "red"),
        with_look(On::Occurrence, "box:1", "red"),
        with_look(On::Body, PANEL, "red"),
        on_face(PANEL, 2.5, "red"),
        on_face(PANEL, 3.5, "red"),
    ];
    let mut all = Vec::new();
    for part in &parts {
        all = assign(&all, part.clone());
    }
    assert_eq!(all, parts);
    for (at, part) in parts.iter().enumerate() {
        // Another look takes the place of the first on this part alone.
        let blue = Assignment { look: Some("blue".to_string()), ..part.clone() };
        let mut expected = parts.to_vec();
        expected.remove(at);
        assert_eq!(assign(&all, Assignment { look: None, ..part.clone() }), expected);
        expected.push(blue.clone());
        assert_eq!(assign(&all, blue), expected);
    }
    // Another point on the same face means the same part.
    let list = assign(&all, on_face(PANEL, 2.9, "blue"));
    assert_eq!((list.len(), &list[4]), (5, &on_face(PANEL, 2.9, "blue")));
    // One assignment has both, so a new one with a look alone takes the material away.
    let both = on(On::Body, PLATE, Some("steel"), Some("red"));
    assert_eq!(assign(&assign(&[], both), with_look(On::Body, PLATE, "blue")), [with_look(On::Body, PLATE, "blue")]);
    // Nothing is there to clear.
    assert_eq!(assign(&all, on(On::Body, PLATE, None, None)), all);
}

#[test]
fn refuses_what_the_library_does_not_have() {
    let build = built();
    let library = small();
    let all = Assigned::new(&[], &[], &build);
    let look = all.assign(&library, with_look(On::Body, PLATE, "gone")).unwrap_err();
    assert_eq!((look.to_string().as_str(), code(&look)), ("there is no look \"gone\"", (422, "api/look".to_string())));
    let material = all.assign(&library, with_material(On::Body, PLATE, "gone")).unwrap_err();
    assert_eq!(material.to_string(), "there is no material \"gone\"");
    assert_eq!(code(&material), (422, "api/material".to_string()));
    assert_eq!(code(&Assignment::read("{}").unwrap_err()), (400, "api/args".to_string()));
    assert_eq!(code(&Assignment::read("{").unwrap_err()), (400, "api/json".to_string()));
}

/// A part can go with one build and come back with another. Its assignment waits.
#[test]
fn says_what_the_last_build_does_not_have() {
    let library = library(&["red"], &[]);
    let user = [
        with_look(On::Component, "lid", "red"),
        with_look(On::Occurrence, "lid:2", "red"),
        with_look(On::Body, SECOND, "red"),
        on_face(PLATE, 5.5, "red"),
        on_face(PLATE, 1.5, "red"),
    ];
    let build = built();
    let lost = |build: &Built, user: &[Assignment]| {
        Assigned::new(user, &[], build).user().iter().map(|one| one.lost).collect::<Vec<_>>()
    };
    assert_eq!(lost(&build, &user), [false; 5]);
    let mut smaller = built();
    smaller.occurrences.pop();
    smaller.bodies.pop();
    smaller.faces = 5;
    assert_eq!(lost(&smaller, &user), [false, true, true, true, false]);
    let marked = Assigned::new(&user, &[], &smaller).user();
    assert_eq!(lost(&build, &marked), [false; 5]);
    smaller.occurrences.clear();
    assert_eq!(lost(&smaller, &user), [true, true, true, true, false]);
    // One that waits can be cleared, and a new one says nothing about the last build.
    let all = Assigned::new(&marked, &[], &smaller);
    assert_eq!(all.assign(&library, on(On::Body, SECOND, None, None)).unwrap().len(), 4);
    let list = all.assign(&library, marked[2].clone()).unwrap();
    assert_eq!(list.last(), Some(&user[2]));
}

/// Where every body and every face of the build has which look.
fn all_seen(user: &[Assignment], model: &[Assignment], library: &Library, build: &Built) -> Vec<String> {
    let all = Assigned::new(user, model, build);
    let faces = |body: &Body| {
        let faces = [None].into_iter().chain((0..build.faces).map(Some));
        faces.map(|face| seen(&all, library, &body.id, face).0).collect::<Vec<_>>()
    };
    build.bodies.iter().flat_map(faces).collect()
}

#[test]
fn replaces_a_look_everywhere() {
    let build = built();
    let library = library(&["old", "new", "red"], &["steel"]);
    let mut old_steel = library.materials.find("steel").unwrap().clone();
    old_steel.look = Some("old".to_string());
    let mut library = library;
    library.change_material(old_steel).unwrap();
    // The user has it on a body and on a part that is not there, the model on a body, on two faces and, through the
    // material, on a component.
    let user = [with_look(On::Body, SECOND, "old"), with_look(On::Body, "gone", "old"), on_face(PANEL, 0.5, "red")];
    let model = [
        with_look(On::Body, SHELL, "old"),
        on_face(SHELL, 3.5, "old"),
        on_face(SHELL, 4.5, "red"),
        with_look(On::Body, PLATE, "red"),
        on_face(PLATE, 1.5, "old"),
        on_face(PLATE, 1.7, "old"),
        with_material(On::Component, "lid", "steel"),
    ];
    let before = all_seen(&user, &model, &library, &build);
    let next = Assigned::new(&user, &model, &build).replace_look(&library, "old", "new").unwrap();
    let after: Vec<String> = before.iter().map(|look| look.replace("old", "new")).collect();
    assert!(before != after && before.contains(&"red".to_string()));
    assert_eq!(all_seen(&next, &model, &library, &build), after);
    let expected = [
        with_look(On::Body, SECOND, "new"),
        with_look(On::Body, "gone", "new"),
        on_face(PANEL, 0.5, "red"),
        with_look(On::Body, PANEL, "new"),
        with_look(On::Body, SHELL, "new"),
        on_face(SHELL, 4.5, "red"),
        on_face(PLATE, 1.5, "new"),
    ];
    assert_eq!(next, expected);
    // The former list is as it was, so one step back brings all of it back.
    assert_eq!(all_seen(&user, &model, &library, &build), before);

    let all = Assigned::new(&next, &model, &build);
    for (old, new, fault) in [
        ("old", "new", "no part has the look \"old\" to replace"),
        ("new", "new", "no part has the look \"new\" to replace"),
        ("none", "new", "no part has the look \"none\" to replace"),
        ("new", "gone", "there is no look \"gone\""),
    ] {
        let error = all.replace_look(&library, old, new).unwrap_err();
        assert_eq!((error.to_string().as_str(), code(&error)), (fault, (422, "api/look".to_string())));
    }
}

/// Numbers that look like chance and are the same in every run.
struct Chance(u64);

impl Chance {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % end as u64) as usize
    }

    fn one_of<T: Clone>(&mut self, list: &[T]) -> T {
        list[self.below(list.len())].clone()
    }

    /// Up to six assignments on parts of the build and on one that is not there.
    fn assignments(&mut self, build: &Built, library: &Library) -> Vec<Assignment> {
        let mut list = Vec::new();
        for _ in 0..self.below(7) {
            let look = self.one_of(&["old", "old", "new", "red", "none"]);
            let material = self.one_of(&["with-old", "with-red", "without"]);
            let body = self.one_of(&[PANEL, SHELL, PLATE, SECOND, "gone"]);
            let new = match self.below(5) {
                0 => on_face(body, self.below(3) as f64 + 0.25 * self.below(4) as f64, look),
                1 => with_look(On::Body, body, look),
                2 => with_look(On::Occurrence, self.one_of(&["box:1", "box:1/lid:1", "lid:2"]), look),
                3 => with_look(On::Component, self.one_of(&["box", "lid"]), look),
                _ if self.below(2) == 0 => with_material(On::Body, body, material),
                _ => with_material(On::Component, self.one_of(&["box", "lid"]), material),
            };
            list = Assigned::new(&list, &[], build).assign(library, new).unwrap();
        }
        list
    }
}

/// A build with fewer faces, and a library with materials that bring the looks along.
fn for_chance() -> (Built, Library) {
    let mut library = library(&["old", "new", "red"], &["with-old", "with-red", "without"]);
    for (material, look) in [("with-old", Some("old")), ("with-red", Some("red")), ("without", None)] {
        let mut changed = library.materials.find(material).unwrap().clone();
        changed.look = look.map(String::from);
        library.change_material(changed).unwrap();
    }
    (Built { faces: 3, ..built() }, library)
}

/// Whatever is set, the new look is seen exactly where the old one was, and everything else looks as before.
#[test]
fn replacing_a_look_changes_nothing_else() {
    let (build, library) = for_chance();
    let (mut chance, mut refused) = (Chance(7), 0);
    for _ in 0..3000 {
        let (user, model) = (chance.assignments(&build, &library), chance.assignments(&build, &library));
        let before = all_seen(&user, &model, &library, &build);
        let is_named = user.iter().any(|one| one.look.as_deref() == Some("old"));
        match Assigned::new(&user, &model, &build).replace_look(&library, "old", "new") {
            Ok(next) => {
                let expected: Vec<&str> = before.iter().map(|look| if look == "old" { "new" } else { look }).collect();
                assert_eq!(all_seen(&next, &model, &library, &build), expected, "{user:?}\n{model:?}\n{next:?}");
                assert!(next.iter().all(|one| one.look.as_deref() != Some("old")));
            }
            Err(_) => {
                assert!(!is_named && !before.contains(&"old".to_string()), "{user:?}\n{model:?}");
                refused += 1;
            }
        }
    }
    assert!((100..2900).contains(&refused), "{refused}");
}

#[test]
fn replacing_a_material_changes_no_other_material() {
    let (build, library) = for_chance();
    let (mut chance, mut refused) = (Chance(8), 0);
    for _ in 0..3000 {
        let (user, model) = (chance.assignments(&build, &library), chance.assignments(&build, &library));
        let materials = |user: &[Assignment]| {
            let all = Assigned::new(user, &model, &build);
            let of = |body: &str| all.material(&library, body).unwrap().map(|found| found.material.head.id.clone());
            [PANEL, SHELL, PLATE, SECOND].map(of)
        };
        let before = materials(&user);
        let is_old = |id: &Option<String>| id.as_deref() == Some("with-old");
        match Assigned::new(&user, &model, &build).replace_material(&library, "with-old", "with-red") {
            Ok(next) => {
                let expected = before.map(|id| if is_old(&id) { Some("with-red".to_string()) } else { id });
                assert_eq!(materials(&next), expected, "{user:?}\n{model:?}\n{next:?}");
                assert!(!next.iter().any(|one| is_old(&one.material)));
            }
            Err(_) => {
                assert!(!before.iter().any(is_old) && !user.iter().any(|one| is_old(&one.material)));
                refused += 1;
            }
        }
    }
    assert!((100..2900).contains(&refused), "{refused}");
}

#[test]
fn replaces_a_material_everywhere() {
    let build = built();
    let library = library(&["red"], &["old", "new"]);
    let user = [on(On::Component, "box", Some("old"), Some("red")), with_look(On::Body, PLATE, "red")];
    let model = [
        with_material(On::Body, PLATE, "old"),
        with_material(On::Component, "lid", "old"),
        with_material(On::Body, SHELL, "old"),
    ];
    let materials = |user: &[Assignment]| {
        let all = Assigned::new(user, &model, &build);
        [PANEL, SHELL, PLATE, SECOND]
            .map(|body| all.material(&library, body).unwrap().unwrap().material.head.id.clone())
    };
    assert_eq!(materials(&user), ["old"; 4]);
    let next = Assigned::new(&user, &model, &build).replace_material(&library, "old", "new").unwrap();
    assert_eq!(materials(&next), ["new"; 4]);
    // The looks that the user has set stay, and the plate still has one assignment.
    let expected = [
        on(On::Component, "box", Some("new"), Some("red")),
        on(On::Body, PLATE, Some("new"), Some("red")),
        with_material(On::Body, SECOND, "new"),
    ];
    assert_eq!(next, expected);
    assert_eq!(materials(&user), ["old"; 4]);

    let all = Assigned::new(&next, &model, &build);
    let error = all.replace_material(&library, "old", "new").unwrap_err();
    assert_eq!(error.to_string(), "no part has the material \"old\" to replace");
    assert_eq!(code(&error), (422, "api/material".to_string()));
    let error = all.replace_material(&library, "new", "gone").unwrap_err();
    assert_eq!(code(&error), (422, "api/material".to_string()));
}

/// An entry that has gone from the library can still be replaced.
#[test]
fn replaces_what_the_library_no_longer_has() {
    let build = built();
    let library = library(&["new"], &[]);
    let user = [with_look(On::Body, PLATE, "gone")];
    let next = Assigned::new(&user, &[], &build).replace_look(&library, "gone", "new").unwrap();
    assert_eq!(next, [with_look(On::Body, PLATE, "new")]);
}

/// A sequence of edits as a document does it: it keeps the former lists.
#[test]
fn every_edit_can_be_taken_back() {
    let build = built();
    let library = library(&["red", "blue"], &["steel"]);
    let model = [with_look(On::Body, SHELL, "red")];
    let mut lists: Vec<Vec<Assignment>> = vec![Vec::new()];
    let edits: [&dyn Fn(&Assigned<'_, Built>) -> Vec<Assignment>; 5] = [
        &|all| all.assign(&library, with_look(On::Component, "lid", "red")).unwrap(),
        &|all| all.assign(&library, with_material(On::Body, PLATE, "steel")).unwrap(),
        &|all| all.assign(&library, on_face(PLATE, 2.5, "red")).unwrap(),
        &|all| all.replace_look(&library, "red", "blue").unwrap(),
        &|all| all.assign(&library, on(On::Component, "lid", None, None)).unwrap(),
    ];
    let mut seen = vec![all_seen(&[], &model, &library, &build)];
    for edit in edits {
        let next = edit(&Assigned::new(lists.last().unwrap(), &model, &build));
        seen.push(all_seen(&next, &model, &library, &build));
        assert_ne!(seen[seen.len() - 1], seen[seen.len() - 2]);
        lists.push(next);
    }
    while let Some(list) = lists.pop() {
        assert_eq!(Some(all_seen(&list, &model, &library, &build)), seen.pop());
    }
}

fn weighed<'a>(body: &'a str, mass: Result<Sourced<f64>, String>, centroid: Option<[f64; 3]>) -> Weighed<'a> {
    Weighed { body, mass, centroid }
}

#[test]
fn a_mass_is_volume_times_density() {
    let library = small();
    let metal = library.materials.find("metal-a").unwrap();
    // 4 g/cm3 times 1.5e30 mm3 are 6e27 g, the mass of the earth. More is refused, so a sum is always finite.
    assert_eq!(mass(Some(1.5e30), Some(metal)).unwrap().value, Some(6e27));
    for volume in [1.6e30, f64::MAX] {
        let fault = "with the density of Metal A it would be heavier than the earth";
        assert_eq!(mass(Some(volume), Some(metal)).unwrap_err(), fault);
    }
    // 4 g/cm3 and a cube of 10 x 10 x 15 mm.
    let known = mass(Some(1500.0), Some(metal)).unwrap();
    assert_eq!((known.value, known.status), (Some(6.0), Status::Derived));
    assert_eq!(known.source.as_deref(), Some("volume times density of Metal A: page 1"));
    assert_eq!(known.note.as_deref(), Some("bar"));
    let mut unsure = metal.clone();
    let density = Quantity { status: Status::Provisional, ..metal.get(Property::Density).clone() };
    unsure.set(Property::Density, density);
    assert_eq!(mass(Some(1500.0), Some(&unsure)).unwrap().status, Status::Provisional);

    let plastic = library.materials.find("plastic-b").unwrap();
    for (volume, material, reason) in [
        (Some(1500.0), None, "it has no material"),
        (Some(1500.0), Some(plastic), "the density of Plastic B is unknown"),
        (None, Some(metal), "it has no closed volume"),
        (Some(0.0), Some(metal), "it has no closed volume"),
        (Some(-1.0), Some(metal), "it has no closed volume"),
        (Some(f64::NAN), Some(metal), "it has no closed volume"),
        (Some(f64::INFINITY), Some(metal), "it has no closed volume"),
    ] {
        assert_eq!(mass(volume, material).unwrap_err(), reason);
    }
}

#[test]
fn the_total_is_unknown_as_soon_as_one_mass_is() {
    let library = small();
    let metal = library.materials.find("metal-a").unwrap();
    let of = |volume: f64| mass(Some(volume), Some(metal));
    // 1 g at x = 0 and 3 g at x = 8: the centre is at 6.
    let light = weighed("light", of(250.0), Some([0.0, 0.0, 4.0]));
    let heavy = weighed("heavy", of(750.0), Some([8.0, 0.0, 4.0]));
    let both = Total::of(&[light.clone(), heavy.clone()]);
    let total = both.total.clone().unwrap();
    assert_eq!((total.value, total.status, both.center), (Some(4.0), Status::Derived, Some([6.0, 0.0, 4.0])));
    assert_eq!(total.source.as_deref(), Some("sum of the masses of 2 bodies"));
    assert!(both.unknown.is_empty());

    let one = Total::of(&[heavy.clone()]);
    assert_eq!((one.total, one.center), (Some(of(750.0).unwrap()), Some([8.0, 0.0, 4.0])));

    let unknown = weighed("other", mass(Some(1.0), library.materials.find("plastic-b").ok()), Some([0.0; 3]));
    let three = Total::of(&[light.clone(), unknown, heavy.clone()]);
    let reason = "the density of Plastic B is unknown".to_string();
    assert_eq!(three, Total { total: None, center: None, unknown: vec![("other".to_string(), reason)] });

    // A value that says itself that it is unknown is not left out of the sum either.
    let empty = Total::of(&[light.clone(), weighed("other", Ok(Sourced::unknown()), None)]);
    assert_eq!((empty.total, empty.unknown.len()), (None, 1));

    // Without the place of one body there is a mass, but no centre.
    let nowhere = Total::of(&[light.clone(), Weighed { centroid: None, ..heavy.clone() }]);
    assert_eq!((nowhere.total.unwrap().value, nowhere.center), (Some(4.0), None));
    let nothing = Total::of(&[]);
    assert_eq!(nothing, Total { total: None, center: None, unknown: Vec::new() });

    // One provisional density makes the sum provisional.
    let mut unsure = heavy.clone();
    unsure.mass.as_mut().unwrap().status = Status::Provisional;
    let sum = Total::of(&[light, unsure]);
    assert_eq!(sum.total.clone().unwrap().status, Status::Provisional);
}
