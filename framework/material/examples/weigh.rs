// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a lamp weighs and how it looks: a printed foot, a metal rod and a wooden shade. Then the shade is made of a
//! material whose density nobody has looked up.
//!
//! The first word is the folder of a library. Without it, it is the small one of this crate.

use material::{
    Assigned, Assignment, Body, Error, Library, Occurrence, On, Parts, Property, Spot, Total, Weighed, mass,
};
use std::path::Path;

/// The components and bodies of the lamp. A CAD program answers these questions from its last build.
struct Lamp {
    occurrences: Vec<Occurrence>,
    bodies: Vec<Body>,
}

impl Parts for Lamp {
    fn occurrences(&self) -> &[Occurrence] {
        &self.occurrences
    }

    fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    fn face(&self, _body: &str, _spot: &Spot) -> Option<usize> {
        None
    }
}

/// Each part with its volume in cubic millimetres and its centre in millimetres.
const PARTS: [(&str, f64, [f64; 3]); 3] = [
    ("foot", 90_000.0, [0.0, 0.0, 10.0]),
    ("rod", 15_000.0, [0.0, 0.0, 160.0]),
    ("shade", 60_000.0, [0.0, 0.0, 300.0]),
];

pub fn main() -> Result<(), Error> {
    let library = match std::env::args().nth(1) {
        // The last two are the texts of the user's own files.
        Some(folder) => Library::open(Path::new(&folder), None, None)?,
        None => Library::plain()?,
    };

    let place = |name: &str| Occurrence { path: format!("{name}:1"), component: name.to_string(), parent: None };
    let body = |name: &str| Body { id: name.to_string(), path: format!("{name}:1") };
    let names = PARTS.map(|(name, _, _)| name);
    let lamp = Lamp { occurrences: names.map(place).to_vec(), bodies: names.map(body).to_vec() };

    // What the program that builds the lamp has set.
    let on = |name: &str, material: Option<&str>, look: Option<&str>| Assignment {
        on: On::Component,
        id: name.to_string(),
        face: None,
        material: material.map(str::to_string),
        look: look.map(str::to_string),
        lost: false,
    };
    let model =
        [on("foot", Some("petg"), None), on("rod", Some("brass-c26000"), None), on("shade", Some("maple-hard"), None)];

    // The user has changed nothing, then the look of the foot, then the material of the shade.
    let mut user = Vec::new();
    show(&library, &Assigned::new(&user, &model, &lamp))?;
    user = Assigned::new(&user, &model, &lamp).assign(&library, on("foot", None, Some("metal-satin")))?;
    user = Assigned::new(&user, &model, &lamp).assign(&library, on("shade", Some("plywood"), None))?;
    show(&library, &Assigned::new(&user, &model, &lamp))
}

fn show(library: &Library, assigned: &Assigned<'_, Lamp>) -> Result<(), Error> {
    let mut bodies = Vec::new();
    for (body, volume, centroid) in PARTS {
        let chosen = assigned.material(library, body)?;
        let shown = assigned.look(library, body, None)?;
        if let Some(chosen) = &chosen {
            let density = chosen.material.get(Property::Density);
            print!("{body}: {}, ", chosen.material.head.name);
            match (density.value, &density.source) {
                (Some(value), Some(source)) => println!("{value} {} according to {source}", Property::Density.unit()),
                _ => println!("density unknown"),
            }
        }
        println!("  looks like {}, {}", shown.look.head.name, shown.look.colour.write());
        let mass = mass(Some(volume), chosen.map(|chosen| chosen.material));
        bodies.push(Weighed { body, mass, centroid: Some(centroid) });
    }
    println!("{}", Total::of(&bodies).write());
    Ok(())
}
