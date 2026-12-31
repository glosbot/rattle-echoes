// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the reading does with a damaged file when it goes on behind faults (`Reading::keep_going`): units that cannot be
//! read, bodies that no representation holds, parts that hold each other and places that no part can have.

use super::Reader;
use super::shape::{self, BODIES};
use super::tree::add;
use super::unit::{Units, units};
use crate::Error;
use crate::exact::{Instance, Model, Product};
use num::Matrix;
use std::collections::BTreeSet;

/// The units of a context. Where they cannot be read and the reading goes on, those of another context of the file are
/// taken, or else millimetres and radians, and `Step::repairs` says so.
pub fn units_or_guess(reader: &mut Reader, context: Result<u64, Error>) -> Result<Units, Error> {
    let error = match context.and_then(|context| units(reader, context)) {
        Ok(units) => return Ok(units),
        Err(error) if !reader.want.keep_going => return Err(error),
        Err(error) => error,
    };
    let mut guess = None;
    // A file has few of them; do not try them without end
    for id in reader.file.with("GLOBAL_UNIT_ASSIGNED_CONTEXT").into_iter().take(20) {
        if let Ok(units) = units(reader, id) {
            guess = Some(units);
            break;
        }
    }
    let (units, taken) = match guess {
        Some(units) => (units, "those of another part of the file are taken"),
        None => (Units { length: 1.0, angle: Some(1.0), accuracy: 0.0 }, "millimetres and radians are taken"),
    };
    let message = format!("{}; {taken}", error.message);
    if !reader.repairs.iter().any(|known| known.message == message) {
        reader.repairs.push(Error::new(error.place, message));
    }
    Ok(units)
}

/// Takes away the uses by which a product would be inside itself, and places that stretch their parts, and says so.
pub fn mend_tree(reader: &mut Reader, model: &mut Model) {
    let lost = |reader: &mut Reader, part: &Instance, what: &str| {
        reader.repairs.push(Error::new(format!("the part {}", part.name), what));
    };
    // Depth first, without recursion: a use that leads back into the chain of products above it closes a circle
    let count = model.products.len();
    let mut done = vec![false; count];
    let mut above = vec![false; count];
    for root in 0..count {
        let mut chain = vec![(root, 0)];
        while let Some(&(product, next)) = chain.last() {
            if done[product] {
                chain.pop();
                continue;
            }
            above[product] = true;
            let Some(part) = model.products[product].parts.get_mut(next) else {
                (done[product], above[product]) = (true, false);
                chain.pop();
                continue;
            };
            if part.place.even_scale().is_none() {
                lost(reader, part, "its place stretches it or has no size; it is taken as unmoved");
                part.place = Matrix::IDENTITY;
            }
            let child = part.product;
            if above[child] {
                let part = model.products[product].parts.remove(next);
                lost(reader, &part, "a product is inside itself; this use of it is left out");
                continue;
            }
            if let Some(last) = chain.last_mut() {
                last.1 += 1;
            }
            if !done[child] {
                chain.push((child, 0));
            }
        }
    }
    let mut used = vec![false; count];
    for part in model.products.iter().flat_map(|product| &product.parts) {
        used[part.product] = true;
    }
    model.roots = (0..count).filter(|&product| !used[product]).collect();
}

/// The bodies that no representation holds, because it is lost or cut off: they become a part of their own.
pub fn orphans(reader: &mut Reader, model: &mut Model, read: &mut BTreeSet<u64>) -> Result<(), Error> {
    let mut found: Vec<u64> = BODIES.iter().flat_map(|kind| reader.file.with(kind)).collect();
    found.retain(|id| !read.contains(id));
    if found.is_empty() {
        return Ok(());
    }
    let number = model.products.len();
    let mut product = Product::default();
    for id in found {
        let units = units_or_guess(reader, Err(reader.file.error(id, "no shape holds this body, so it has no units")))?;
        match shape::bodies(reader, id, &units) {
            Ok(all) => all.into_iter().for_each(|one| add(reader, id, number, &mut product, one)),
            Err(error) => reader.excuse(error, "body")?,
        }
        read.insert(id);
    }
    if !product.bodies.is_empty() {
        model.roots.push(number);
        model.products.push(product);
    }
    Ok(())
}
