// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies with the components around them, as a STEP file has them.

use crate::bodies::*;
use body::{Shapes, topology};
use io::exact::{Color, Instance, Model};
use io::step::{Made, assembly, bodies};
use io::store::{Dressed, Stored, StoredItem, StoredPart, Worn};
use io::{Assembly, Look, Use};
use num::Matrix;

fn at(x: f64) -> Matrix {
    Matrix { origin: v(x, 0.0, 0.0), ..Matrix::IDENTITY }
}

fn used(name: &str, component: usize, around: Option<usize>, x: f64) -> Use {
    Use { name: name.into(), component, around, place: at(x) }
}

/// A desk with a plate and the same drawer at 100 and at 200 mm. In the drawer are a side, a knob with a grip at 7 mm, and
/// a component without bodies, with another one in it.
fn desk() -> Stored {
    let mut shapes = Shapes::default();
    let made = [("plate", plate(&mut shapes)), ("side", bar(&mut shapes, 2.0, 0.0, 5.0)), ("grip", knob(&mut shapes))];
    let part = |(name, body): (&str, body::Body)| StoredPart {
        name: name.into(),
        topology: Some(topology(&shapes, &body).unwrap()),
        body,
        look: None,
        faces: Vec::new(),
    };
    let parts: Vec<_> = made.into_iter().map(part).collect();
    let item = |name: &str, part, x: f64| StoredItem { name: name.into(), part, place: (x != 0.0).then(|| at(x)) };
    Stored {
        name: "desk.step".into(),
        program: "test".into(),
        looks: Vec::new(),
        items: vec![
            item("plate", 0, 0.0),
            item("drawer:1/side", 1, 100.0),
            item("drawer:1+knob:1/grip", 2, 107.0),
            item("drawer:2/side", 1, 200.0),
            item("drawer:2+knob:1/grip", 2, 207.0),
        ],
        assembly: Some(Assembly {
            components: ["desk", "drawer", "knob", "empty", "foot"].map(String::from).into(),
            uses: vec![
                used("nobody reads this", 0, None, 0.0),
                used("drawer:1", 1, Some(0), 100.0),
                used("knob:1", 2, Some(1), 7.0),
                used("empty:1", 3, Some(1), 1.0),
                used("foot:1", 4, Some(3), 2.0),
                used("drawer:2", 1, Some(0), 200.0),
                used("knob:1", 2, Some(5), 7.0),
                used("empty:1", 3, Some(5), 1.0),
                used("foot:1", 4, Some(7), 2.0),
            ],
            items: vec![0, 1, 2, 5, 6],
        }),
        parts,
        shapes,
    }
}

fn model(Dressed { scene, topologies, assembly: tree }: &Dressed) -> Model {
    let Made { model, notes } = assembly(scene, topologies, tree.as_ref().unwrap()).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    model
}

/// Each product with its bodies and what stands in it.
fn outline(model: &Model) -> Vec<String> {
    let one = |product: &io::exact::Product| {
        let bodies: Vec<_> = product.bodies.iter().map(|body| body.name.as_str()).collect();
        let part = |Instance { name, product, place }: &Instance| format!("{name}={product} at {}", place.origin.x);
        let parts: Vec<_> = product.parts.iter().map(part).collect();
        format!("{}: {} | {}", product.name, bodies.join(", "), parts.join(", "))
    };
    model.products.iter().map(one).collect()
}

fn plain(stored: &Stored) -> Vec<Option<Worn>> {
    vec![Some(Worn::default()); stored.items.len()]
}

#[test]
fn every_component_is_one_product_with_its_bodies_and_what_stands_in_it() {
    let stored = desk();
    let made = model(&stored.dressed(Vec::new(), &plain(&stored)).unwrap());
    let expected = [
        "knob: grip | ",
        "foot:  | ",
        "empty:  | foot:1=1 at 2",
        "drawer: side | knob:1=0 at 7, empty:1=2 at 1",
        "desk: plate | drawer:1=3 at 100, drawer:2=3 at 200",
    ];
    assert_eq!(outline(&made), expected);
    assert_eq!(made.roots, [4]);
    // The bodies are those that `bodies` finds without the faces of the store
    for (product, part) in [(4, 0), (3, 1), (0, 2)] {
        let scene = stored.scene();
        assert_eq!(made.products[product].bodies, bodies(&stored.shapes, &scene.parts[part], &[]).unwrap().0);
    }
    let paths = made.placed(22).unwrap().iter().map(|one| one.path.join("/")).collect::<Vec<_>>();
    assert_eq!(paths[2], "desk/drawer:1/drawer/knob:1/knob");
    // And they come the same when the faces have to be looked for
    let tree = stored.assembly.as_ref().unwrap();
    assert_eq!(assembly(&stored.scene(), &[None; 3], tree).unwrap().model, made);
}

#[test]
fn a_component_with_two_looks_is_two_products_and_so_is_all_around_it() {
    let stored = desk();
    let look = |name: &str| Look {
        color: Color { name: name.into(), rgb: [1.0, 0.0, 0.0], opacity: 1.0 },
        metalness: 0.0,
        roughness: 1.0,
    };
    let mut worn = plain(&stored);
    for (place, look) in [(0, 0), (2, 0), (4, 1)] {
        worn[place] = Some(Worn { look: Some(look), faces: Vec::new() });
    }
    // One face of the second side
    worn[3] = Some(Worn { look: None, faces: vec![(1, 1)] });
    let dressed = stored.dressed(vec![look("red"), look("gold")], &worn).unwrap();
    assert_eq!(dressed.scene.items.iter().map(|item| item.part).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    let made = model(&dressed);
    let names = [
        "knob: grip | ",
        "foot:  | ",
        "empty:  | foot:1=1 at 2",
        "drawer: side | knob:1=0 at 7, empty:1=2 at 1",
        "knob: grip | ",
        "drawer: side | knob:1=4 at 7, empty:1=2 at 1",
        "desk: plate | drawer:1=3 at 100, drawer:2=5 at 200",
    ];
    assert_eq!(outline(&made), names);
    let color = |product: usize| made.products[product].bodies[0].color.as_ref().map(|color| color.name.as_str());
    assert_eq!([color(0), color(4), color(6), color(3)], [Some("red"), Some("gold"), Some("red"), None]);
    let face = |product: usize, face: usize| made.products[product].bodies[0].faces[face].color.is_some();
    assert_eq!([face(5, 1), face(5, 0), face(3, 1)], [true, false, false]);

    // The same looks everywhere are one part for all places
    worn = vec![worn[0].clone(); 5];
    let dressed = stored.dressed(vec![look("red")], &worn).unwrap();
    assert_eq!(dressed.scene.parts.len(), 3);
    assert_eq!(model(&dressed).products.len(), 5);
}

#[test]
fn what_is_left_out_takes_the_components_along_that_are_empty_without_it() {
    let stored = desk();
    let without = |places: &[usize]| {
        let mut worn = plain(&stored);
        places.iter().for_each(|place| worn[*place] = None);
        let dressed = stored.dressed(Vec::new(), &worn).unwrap();
        assert_eq!(dressed.scene.items.len(), 5 - places.len());
        outline(&model(&dressed))
    };
    // The empty component was empty before, but it stands in a drawer that is gone
    let expected = [
        "knob: grip | ",
        "foot:  | ",
        "empty:  | foot:1=1 at 2",
        "drawer: side | knob:1=0 at 7, empty:1=2 at 1",
        "desk: plate | drawer:2=3 at 200",
    ];
    assert_eq!(without(&[1, 2]), expected);
    // Only the knob is gone in the first drawer, and only the side in the second one
    let expected = [
        "foot:  | ",
        "empty:  | foot:1=0 at 2",
        "drawer: side | empty:1=1 at 1",
        "knob: grip | ",
        "drawer:  | knob:1=3 at 7, empty:1=1 at 1",
        "desk: plate | drawer:1=2 at 100, drawer:2=4 at 200",
    ];
    assert_eq!(without(&[2, 3]), expected);
    assert_eq!(without(&[1, 2, 3, 4]), ["desk: plate | "]);
}

#[test]
fn what_does_not_fit_together_is_refused() {
    let stored = desk();
    let said = stored.dressed(Vec::new(), &plain(&stored)[1..]).unwrap_err().to_string();
    assert!(said.contains("5 places, and looks for 4"), "{said}");
    let tree = stored.assembly.as_ref().unwrap();
    let said = |scene: &io::Scene, count: usize, tree: &Assembly| {
        assembly(scene, &vec![None; count], tree).unwrap_err().to_string()
    };
    assert!(said(&stored.scene(), 2, tree).contains("3 bodies, and faces for 2"));
    assert!(said(&stored.scene(), 3, &Assembly::default()).contains("5 places, and components for 0"));
    let nothing = io::Scene { items: Vec::new(), ..stored.scene() };
    assert!(said(&nothing, 3, &Assembly::default()).contains("nothing to write"));
    let mut broken = desk();
    broken.items[0].part = 3;
    assert!(broken.dressed(Vec::new(), &plain(&stored)).unwrap_err().to_string().contains("names a body"));
}
