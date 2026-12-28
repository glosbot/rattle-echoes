// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::Made;
use super::scene::bodies_on;
use crate::exact::{Instance, Model, Product};
use crate::{Assembly, Error, Scene};
use body::Topology;

/// A scene with its components as a model for `write`: a product for each component, with its bodies and the components in
/// it. A product comes behind those that stand in it, so the document is the last one.
///
/// A component that stands in several places is one product, unless something in it is different there: then `parts` of the
/// scene has the body twice, once for each look.
///
/// `topologies` are the faces and edges of each part, from `body::topology`. Where they are `None` they are looked for,
/// and the bodies come out as from `model`. Of faces that are given nobody checks that their edges are not astray: ask
/// `body::topology_and_astray` when you make them.
pub fn assembly(scene: &Scene, topologies: &[Option<&Topology>], assembly: &Assembly) -> Result<Made, Error> {
    scene.check()?;
    assembly.check(scene)?;
    if topologies.len() != scene.parts.len() {
        let message = format!("{} bodies, and faces for {}", scene.parts.len(), topologies.len());
        return Err(Error::new(scene.name, message));
    }
    let uses = &assembly.uses;
    let (mut inside, mut parts) = (vec![Vec::new(); uses.len()], vec![Vec::new(); uses.len()]);
    for (number, one) in uses.iter().enumerate() {
        one.around.into_iter().for_each(|around| inside[around].push(number));
    }
    for (item, number) in scene.items.iter().zip(&assembly.items) {
        parts[*number].push(item.part);
    }
    // Each one before those inside it and the last of these first, so that backwards it is the order of the products
    let (mut order, mut open) = (Vec::with_capacity(uses.len()), vec![0]);
    while let Some(number) = open.pop() {
        order.push(number);
        open.extend(&inside[number]);
    }

    let mut made = Made { model: Model::default(), notes: Vec::new() };
    let mut bodies = vec![None; scene.parts.len()];
    // The product of each use, the products of each component, and the use from which each product was made
    let mut product_of = vec![0; uses.len()];
    let mut known = vec![Vec::new(); assembly.components.len()];
    let mut made_from: Vec<usize> = Vec::new();
    for number in order.into_iter().rev() {
        let component = uses[number].component;
        let instance = |other: &usize| Instance {
            name: uses[*other].name.clone(),
            product: product_of[*other],
            place: uses[*other].place,
        };
        let mut product = Product {
            name: assembly.components[component].clone(),
            bodies: Vec::new(),
            parts: inside[number].iter().map(instance).collect(),
        };
        let products = &mut made.model.products;
        let is_same =
            |other: &&usize| parts[made_from[**other]] == parts[number] && products[**other].parts == product.parts;
        if let Some(same) = known[component].iter().find(is_same) {
            product_of[number] = *same;
            continue;
        }
        for &part in &parts[number] {
            if bodies[part].is_none() {
                let (found, note) = bodies_on(scene.shapes, &scene.parts[part], topologies[part], &scene.looks)?;
                made.notes.extend(note);
                bodies[part] = Some(found);
            }
            product.bodies.extend(bodies[part].iter().flatten().cloned());
        }
        product_of[number] = products.len();
        known[component].push(products.len());
        made_from.push(number);
        products.push(product);
    }
    made.model.roots = vec![made.model.products.len() - 1];
    Ok(made)
}
