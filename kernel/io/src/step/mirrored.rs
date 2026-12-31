// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts whose place in the file mirrors or enlarges them. A place in a model only turns and moves, so such a part
//! becomes a product of its own whose bodies are mirrored or enlarged themselves.

use super::extra::{Extra, Shape, Single, Spot, Thing};
use super::pmi::Note;
use crate::Error;
use crate::exact::{Body, Edge, Face, Instance, Loop, Model, Product};
use geom::Frame;
use num::{Matrix, Vec3};
use std::collections::BTreeMap;

/// What happens to a product before it is turned and moved: its size grows, and a mirror turns x round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Change {
    mirrored: bool,
    /// The bits of the factor by which lengths grow.
    size: u64,
}

const NONE: Change = Change { mirrored: false, size: 1.0f64.to_bits() };

impl Change {
    /// The change that a place has in itself, and the place without it. `None` for one that stretches things.
    fn of(place: &Matrix) -> Option<(Change, Matrix)> {
        let scale = place.even_scale()?;
        // Numbers in a file are rounded: less than 1e-9 is no wish to make a part larger
        let size = if (scale.abs() - 1.0).abs() < 1e-9 { 1.0 } else { scale.abs() };
        let change = Change { mirrored: scale < 0.0, size: size.to_bits() };
        if change == NONE {
            return Some((NONE, *place));
        }
        let turn = if scale < 0.0 { -1.0 } else { 1.0 };
        Some((change, Matrix { x: place.x * (turn / size), y: place.y / size, z: place.z / size, ..*place }))
    }

    fn matrix(self) -> Matrix {
        let size = f64::from_bits(self.size);
        let x = Vec3::X * if self.mirrored { -size } else { size };
        Matrix { x, y: Vec3::Y * size, z: Vec3::Z * size, origin: Vec3::ZERO }
    }
}

/// Makes every place of the model one that only turns and moves: a part whose place mirrors or enlarges it becomes a
/// product of its own whose bodies are mirrored or enlarged themselves, and what `extra` holds goes along. `read` does this
/// itself; before `write` it makes a model fit for a file, which has no such places.
///
/// An error for a place that stretches its part in one direction.
pub fn unmirrored(model: &mut Model, extra: &mut Extra) -> Result<(), Error> {
    let changed = |part: &Instance| Change::of(&part.place).is_none_or(|(change, _)| change != NONE);
    if !model.products.iter().flat_map(|product| &product.parts).any(changed) {
        return Ok(());
    }
    // The product before, with the change that it needs, and its number in the new model
    let mut numbers: BTreeMap<(usize, Change), usize> = BTreeMap::new();
    let mut order: Vec<(usize, Change)> = Vec::new();
    let mut number = |key: (usize, Change), order: &mut Vec<(usize, Change)>| {
        *numbers.entry(key).or_insert_with(|| {
            order.push(key);
            order.len() - 1
        })
    };
    let roots: Vec<usize> = model.roots.iter().map(|&root| number((root, NONE), &mut order)).collect();
    let mut products = Vec::new();
    while let Some(&(old, change)) = order.get(products.len()) {
        let own = &model.products[old];
        let matrix = change.matrix();
        let mut parts = Vec::with_capacity(own.parts.len());
        for part in &own.parts {
            let place = part.place.then(&matrix);
            let Some((change, place)) = Change::of(&place) else {
                return Err(Error::new(
                    format!("the part {}", part.name),
                    "its place stretches it in one direction, which no exact shape can follow",
                ));
            };
            parts.push(Instance {
                name: part.name.clone(),
                product: number((part.product, change), &mut order),
                place,
            });
        }
        let lost = || Error::new(format!("the part {}", own.name), "it cannot be mirrored or enlarged");
        let bodies = if change == NONE {
            own.bodies.clone()
        } else {
            own.bodies.iter().map(|body| body_at(body, &matrix)).collect::<Option<_>>().ok_or_else(lost)?
        };
        products.push(Product { name: own.name.clone(), bodies, parts });
    }
    *model = Model { products, roots };
    follow(extra, &order)
}

/// A body where a matrix puts it, which may mirror it. `None` when the matrix stretches it.
pub fn body_at(body: &Body, matrix: &Matrix) -> Option<Body> {
    let scale = matrix.even_scale()?;
    let faces = body.faces.iter().map(|face| {
        let mut loops = face.loops.clone();
        if scale < 0.0 {
            // In a mirror left becomes right: every border runs the other way round
            for border in &mut loops {
                if let Loop::Edges(sides) = border {
                    sides.reverse();
                    sides.iter_mut().for_each(|side| side.forward = !side.forward);
                }
            }
        }
        Some(Face { surface: face.surface.moved(matrix)?, loops, ..face.clone() })
    });
    let edges = body.edges.iter().map(|edge| Some(Edge { curve: edge.curve.moved(matrix)?, ..edge.clone() }));
    Some(Body {
        faces: faces.collect::<Option<_>>()?,
        edges: edges.collect::<Option<_>>()?,
        corners: body.corners.iter().map(|p| matrix.point(*p)).collect(),
        gap: body.gap * scale.abs(),
        ..body.clone()
    })
}

/// Brings everything that names a product to the new products. What stood once and is there several times now, mirrored
/// or not, names all of them.
fn follow(extra: &mut Extra, order: &[(usize, Change)]) -> Result<(), Error> {
    let mut singles = Vec::new();
    // Of each curve and point: where it is now, by the number of the new product
    let mut places: Vec<BTreeMap<usize, usize>> = vec![BTreeMap::new(); extra.singles.len()];
    let homes = |product: usize| order.iter().enumerate().filter(move |(_, one)| one.0 == product);
    for (i, single) in extra.singles.iter().enumerate() {
        for (product, (_, change)) in homes(single.product) {
            let matrix = change.matrix();
            let shape = match &single.shape {
                Shape::Point(p) => Shape::Point(matrix.point(*p)),
                Shape::Curve(pieces) => Shape::Curve(
                    pieces
                        .iter()
                        .map(|piece| piece.moved(&matrix))
                        .collect::<Option<_>>()
                        .ok_or_else(|| Error::new("a single curve", "it cannot be mirrored or enlarged"))?,
                ),
            };
            places[i].insert(product, singles.len());
            singles.push(Single { product, shape, ..single.clone() });
        }
    }
    extra.singles = singles;
    let all = |spot: &Spot| -> Vec<Spot> {
        homes(spot.product)
            .filter_map(|(product, _)| {
                let thing = match spot.thing {
                    Thing::Single(i) => Thing::Single(*places.get(i)?.get(&product)?),
                    thing => thing,
                };
                Some(Spot { product, thing })
            })
            .collect()
    };
    let spread = |spots: &mut Vec<Spot>| *spots = spots.iter().flat_map(&all).collect();
    extra.layers.iter_mut().for_each(|layer| spread(&mut layer.on));
    extra.materials.iter_mut().for_each(|material| spread(&mut material.on));
    extra.documents.iter_mut().for_each(|document| spread(&mut document.on));
    spread(&mut extra.hidden);
    extra.properties = std::mem::take(&mut extra.properties)
        .into_iter()
        .flat_map(|one| all(&one.on).into_iter().map(move |on| super::extra::Property { on, ..one.clone() }))
        .collect();
    // A mirrored or enlarged surface has other parameters: the curves on it do not go along
    extra.traces = std::mem::take(&mut extra.traces)
        .into_iter()
        .filter_map(|trace| {
            let (product, _) = homes(trace.spot.product).find(|(_, (_, change))| *change == NONE)?;
            Some(super::extra::Trace { spot: Spot { product, ..trace.spot }, ..trace })
        })
        .collect();
    let mut notes = Vec::new();
    for note in &extra.pmi.notes {
        for (product, (_, change)) in homes(note.product) {
            let moved = note.lines.iter().map(|line| line.moved(&change.matrix())).collect::<Option<_>>();
            let lines = moved.ok_or_else(|| Error::new(&note.name, "it cannot be mirrored or enlarged"))?;
            let on = note.on.iter().flat_map(&all).filter(|spot| spot.product == product).collect();
            notes.push(Note { product, lines, on, ..note.clone() });
        }
    }
    extra.pmi.notes = notes;
    for target in extra.pmi.datums.iter_mut().flat_map(|datum| &mut datum.targets) {
        let change = target.on.first().and_then(|spot| homes(spot.product).next()).map(|(_, (_, change))| *change);
        if let Some(matrix) = change.map(Change::matrix) {
            let (z, x) = (matrix.vector(target.frame.z), matrix.vector(target.frame.x));
            target.frame = Frame::new(matrix.point(target.frame.origin), z, x).unwrap_or(target.frame);
        }
    }
    extra.pmi.spread(&all);
    Ok(())
}
