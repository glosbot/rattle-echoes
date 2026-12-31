// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The ways to a body when several could fit: which neighbours stay, which vanish, and roundings that are made again.

use super::parts::Parts;
use super::strips;
use super::tweak::{Changes, tweak};
use super::{gap, rounds, whole};
use body::{Body, Shapes, measure};
use geom::Surface;
use num::{Error, Fault, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The first of several ways that gives a sound body.
pub(super) fn first(shapes: &mut Shapes, found: Vec<Parts>, why: Option<Error>) -> Result<Body> {
    let mut why = why;
    for parts in found {
        match parts.body(shapes) {
            Ok(body) => return Ok(body),
            Err(error) => {
                why.get_or_insert(error);
            }
        }
    }
    Err(why.unwrap_or_else(|| Error::refused("the neighbours do not close the gap")))
}

/// The body without a set of faces.
pub(super) fn closed(shapes: &mut Shapes, parts: &Parts, own: &BTreeSet<usize>) -> Result<Body> {
    // A tiny face that was noise is gone already
    let own = &own.iter().copied().filter(|face| parts.faces.get(*face).is_none_or(Option::is_some)).collect();
    let why = match each_closed(shapes, parts, own) {
        Ok(body) => return Ok(body),
        Err(why) => why,
    };
    undivided(shapes, parts, own).ok_or(why)
}

/// Roundings that run into each other can divide a face into pieces that have no other neighbours any more, and leave
/// small pieces of its plane that look the other way. Then none of them closes its own gap. The pieces become one face
/// again that closes the gap of all roundings beside it at once, and the rest of the set goes afterwards.
fn undivided(shapes: &mut Shapes, parts: &Parts, own: &BTreeSet<usize>) -> Option<Body> {
    let islands = islands(parts, own);
    let size = |set: &BTreeSet<usize>| -> f64 {
        let faces = set.iter().filter_map(|face| parts.faces[*face].as_ref());
        faces.filter_map(|face| parts.area(face)).map(f64::abs).sum()
    };
    let mut divided: Vec<&BTreeSet<usize>> = islands.iter().filter(|set| set.len() > 1).collect();
    divided.sort_by(|a, b| size(b).total_cmp(&size(a)));
    let corners = |face: usize| -> BTreeSet<usize> {
        parts.faces[face].iter().flat_map(|face| face.loops.iter().flatten()).map(|side| parts.from(*side)).collect()
    };
    let owners = parts.owners();
    for set in divided {
        let around: BTreeSet<usize> = set.iter().flat_map(|face| corners(*face)).collect();
        let mut group: BTreeSet<usize> =
            own.iter().copied().filter(|face| !corners(*face).is_disjoint(&around)).collect();
        for other in islands.iter().filter(|other| *other != set).flatten() {
            let sides = parts.faces[*other].iter().flat_map(|face| face.loops.iter().flatten());
            if sides.into_iter().all(|side| owners.get(&side.back()).is_some_and(|beside| group.contains(&beside.0))) {
                group.insert(*other);
            }
        }
        group.extend(set.iter().copied());
        let Ok((found, _)) = gap::close(parts, &group, set.first().copied()) else { continue };
        for parts in found {
            let mut table = shapes.clone();
            let Ok(body) = parts.body(&mut table) else { continue };
            let rest: BTreeSet<usize> = own.difference(&group).copied().collect();
            let done = if rest.is_empty() { Ok(body) } else { closed(&mut table, &parts, &rest) };
            if let Ok(body) = done {
                *shapes = table;
                return Some(body);
            }
        }
    }
    None
}

/// Takes one group after the other away, each by itself.
fn each_closed(shapes: &mut Shapes, parts: &Parts, own: &BTreeSet<usize>) -> Result<Body> {
    let mut parts = parts.clone();
    let groups = gap::groups(&parts, own);
    // Holes and bosses in one face each need no search: all at once
    let mut simple = parts.clone();
    let mut all = true;
    for group in &groups {
        match gap::close(&simple, group, None) {
            Ok((mut found, _)) if found.len() == 1 => simple = found.remove(0),
            _ => {
                all = false;
                break;
            }
        }
    }
    if all && let Ok(body) = simple.body(shapes) {
        return Ok(body);
    }
    let last = groups.len() - 1;
    for (i, group) in groups.iter().enumerate() {
        let (next, body) = without(shapes, &parts, group)?;
        if i == last {
            return Ok(body);
        }
        parts = next;
    }
    Err(Error::argument("no face is named"))
}

/// Takes one group of faces away that hang together.
fn without(shapes: &mut Shapes, parts: &Parts, group: &BTreeSet<usize>) -> Result<(Parts, Body)> {
    let mut why: Option<Error> = None;
    let mut best: Option<(f64, Parts, Body, Shapes)> = None;
    let before = parts.volume;
    let look = |found: Vec<Parts>, why: &mut Option<Error>, best: &mut Option<(f64, Parts, Body, Shapes)>| {
        for parts in found {
            let mut table = shapes.clone();
            let made = parts.body(&mut table).and_then(|body| Ok((measure(&table, &body)?.volume, body)));
            match made {
                Ok((volume, body)) => {
                    let parts = Parts { volume, ..parts };
                    let change = (volume - before).abs();
                    if best.as_ref().is_none_or(|(least, ..)| change < least * (1.0 - 1e-9)) {
                        *best = Some((change, parts, body, table));
                    }
                }
                Err(error) => {
                    why.get_or_insert(error);
                }
            }
        }
    };
    match gap::close(parts, group, None) {
        Ok((found, error)) => {
            why = why.or(error);
            look(found, &mut why, &mut best);
        }
        Err(error) => why = why.or(Some(error)),
    }
    if best.is_none() {
        match strips::close(parts, group) {
            Ok((found, error)) => {
                look(found.into_iter().map(|(parts, _)| parts).collect(), &mut why, &mut best);
                why = why.or(error);
            }
            Err(error) => why = why.or(Some(error)),
        }
    }
    if let Some((_, parts, body, table)) = best {
        *shapes = table;
        return Ok((parts, body));
    }
    // One after the other: a bevel in two steps
    if group.len() > 1 && group.len() <= 12 {
        for face in group {
            if let Ok((parts, _)) = without(shapes, parts, &BTreeSet::from([*face])) {
                let mut rest = group.clone();
                rest.remove(face);
                rest.retain(|face| parts.faces[*face].is_some());
                let mut trial = shapes.clone();
                if let Ok(done) = without(&mut trial, &parts, &rest) {
                    *shapes = trial;
                    return Ok(done);
                }
            }
        }
    }
    Err(why.unwrap_or_else(|| Error::refused("the neighbours do not close the gap")))
}

/// Faces that have no neighbours but those of a group, in sets that lie on one surface and look to the same side.
fn islands(parts: &Parts, group: &BTreeSet<usize>) -> Vec<BTreeSet<usize>> {
    let owners = parts.owners();
    let mut found: Vec<BTreeSet<usize>> = Vec::new();
    for (number, face) in parts.faces.iter().enumerate() {
        let Some(face) = face.as_ref().filter(|_| !group.contains(&number)) else { continue };
        let mut sides = face.loops.iter().flatten().peekable();
        let alone = sides.peek().is_some()
            && sides.all(|side| owners.get(&side.back()).is_some_and(|(other, ..)| group.contains(other)));
        if !alone {
            continue;
        }
        let on = face.loops.iter().flatten().next().map(|side| parts.corners[parts.from(*side)]);
        let same = |set: &&mut BTreeSet<usize>| {
            let Some((first, on)) = set.first().copied().zip(on) else { return false };
            let normals = parts.outwards(first, on).zip(parts.outwards(number, on));
            parts.faces[first].as_ref().is_some_and(|other| other.surface.same(&face.surface).is_some())
                && normals.is_some_and(|(one, two)| one.dot(two) > 0.0)
        };
        match found.iter_mut().find(same) {
            Some(set) => {
                set.insert(number);
            }
            None => found.push(BTreeSet::from([number])),
        }
    }
    found
}

/// Gives faces other surfaces, in the first of these ways that fits: all neighbours stay; the edges of a face vanish; a
/// neighbour vanishes; the face goes through other parts of the body.
pub(super) fn change(
    shapes: &mut Shapes,
    body: &Body,
    parts: &Parts,
    changes: &Changes,
    radii: &BTreeMap<usize, f64>,
) -> Result<Body> {
    if changes.is_empty() && radii.is_empty() {
        return Ok(body.clone());
    }
    let own: BTreeSet<usize> = changes.keys().copied().collect();
    let beside: BTreeSet<usize> =
        own.iter().flat_map(|face| rounds::smooth(parts, *face)).filter(|face| !own.contains(face)).collect();
    if !beside.is_empty() || !radii.is_empty() {
        return with_roundings(shapes, parts, changes, radii, &beside);
    }
    let made = tweak(parts, changes);
    let why = match &made {
        Ok(parts) => match parts.body(shapes) {
            Ok(body) => return Ok(body),
            Err(error) => error,
        },
        Err(error) => error.clone(),
    };
    if let [face] = own.iter().copied().collect::<Vec<_>>()[..] {
        let mut new = parts.clone();
        let change = &changes[&face];
        let part = new.face_mut(face)?;
        part.surface = change.surface.clone();
        part.flipped ^= change.turned;
        if let Ok(body) = whole::capped(shapes, &new, &own, face) {
            return Ok(body);
        }
    }
    if let [face] = own.iter().copied().collect::<Vec<_>>()[..]
        && only_touches(parts, face, &changes[&face].surface)
        && let Ok(body) = closed(shapes, parts, &own)
    {
        return Ok(body);
    }
    if let Ok(made) = &made
        && let Some(body) = vanishing(shapes, parts, made, changes)
    {
        return Ok(body);
    }
    if let [face] = own.iter().copied().collect::<Vec<_>>()[..]
        && let Ok(body) = whole::swept(shapes, body, parts, face, changes)
    {
        return Ok(body);
    }
    whole::alone(shapes, body, parts, changes).map_err(|_| why)
}

/// Does the new plane of a face only touch the round face that it cut before? Then nothing is left of it.
fn only_touches(parts: &Parts, face: usize, surface: &Surface) -> bool {
    let Surface::Plane { frame: plane } = surface else { return false };
    let owners = parts.owners();
    let sides = parts.faces[face].iter().flat_map(|face| face.loops.iter().flatten());
    sides.filter_map(|side| owners.get(&side.back())).filter_map(|owner| parts.faces[owner.0].as_ref()).any(|other| {
        let gap = |centre: Vec3, radius: f64| ((centre - plane.origin).dot(plane.z).abs() - radius).abs() <= 1e-6;
        match &other.surface {
            Surface::Cylinder { frame, radius } => frame.z.dot(plane.z).abs() < 1e-9 && gap(frame.origin, *radius),
            Surface::Sphere { frame, radius } => gap(frame.origin, *radius),
            _ => false,
        }
    })
}

/// Neighbours that are turned inside out by a change have vanished on the way: the body without them is changed.
fn vanishing(shapes: &mut Shapes, parts: &Parts, made: &Parts, changes: &Changes) -> Option<Body> {
    let turned = |number: &usize| {
        let Some(Some(face)) = made.faces.get(*number) else { return false };
        !changes.contains_key(number) && made.area(face).is_some_and(|area| (area < 0.0) != face.flipped)
    };
    let gone: BTreeSet<usize> = made.changed.iter().copied().filter(turned).collect();
    if gone.is_empty() {
        return None;
    }
    let mut table = shapes.clone();
    let mut left = parts.clone();
    for group in gap::groups(parts, &gone) {
        left = without(&mut table, &left, &group).ok()?.0;
    }
    if changes.keys().any(|face| left.faces[*face].is_none()) {
        return None;
    }
    let body = tweak(&left, changes).and_then(|parts| parts.body(&mut table)).ok()?;
    *shapes = table;
    Some(body)
}

/// Changes faces with roundings beside them, and the radius of roundings, both at once: without the roundings first, which
/// come back at the end. `new` holds the other radii. All roundings that go on from these are made again as they were.
fn with_roundings(
    shapes: &mut Shapes,
    parts: &Parts,
    changes: &Changes,
    new: &BTreeMap<usize, f64>,
    beside: &BTreeSet<usize>,
) -> Result<Body> {
    if let Some(face) = beside.iter().find(|face| !rounds::is_rounding(parts, **face)) {
        return Err(Error::refused(format!(
            "face {face} passes smoothly into a face that changes and is no rounding: it has to change with it"
        )));
    }
    if let Some((face, radius)) = new.iter().find(|(_, radius)| **radius < -1e-9) {
        return Err(Error::refused(format!("face {face}: the rounding would have a radius of {radius:.3}")));
    }
    let from = beside.iter().chain(new.keys()).copied().collect();
    let group = rounds::whole(parts, &from, &changes.keys().copied().collect());
    let mut radii = BTreeMap::new();
    for face in &group {
        let old = rounds::radius(&parts.face(*face)?.surface).unwrap_or(0.0);
        let radius = new.get(face).copied().unwrap_or(old);
        radii.insert(*face, if radius < 1e-6 { 0.0 } else { radius });
    }
    unrounded(
        shapes,
        parts,
        &group,
        &radii,
        |parts| {
            if changes.is_empty() { Ok(parts.clone()) } else { tweak(parts, changes) }
        },
    )
}

/// A step on the body without a group of roundings, which are made again afterwards.
fn unrounded(
    shapes: &mut Shapes,
    parts: &Parts,
    group: &BTreeSet<usize>,
    radii: &BTreeMap<usize, f64>,
    step: impl Fn(&Parts) -> Result<Parts>,
) -> Result<Body> {
    let (mut found, mut why) = (vec![(parts.clone(), Vec::new())], None);
    for group in gap::groups(parts, group) {
        let mut next = Vec::new();
        for (parts, seams) in found {
            match strips::close(&parts, &group) {
                Ok((ways, error)) => {
                    why = why.or(error);
                    next.extend(ways.into_iter().map(|(parts, more)| (parts, [seams.clone(), more].concat())));
                }
                Err(error) => {
                    why.get_or_insert(error);
                }
            }
        }
        next.truncate(8);
        found = next;
    }
    let mut missing: Option<Error> = None;
    for (sharp, seams) in found {
        let mut table = shapes.clone();
        // Without the roundings the body has to be sound before and after the change
        let made = sharp.body(&mut table.clone()).and_then(|_| step(&sharp));
        let made = made.and_then(|parts| Ok((parts.body(&mut table)?, parts)));
        match made.and_then(|(body, parts)| rounds::again(&mut table, &body, &parts, &seams, radii)) {
            Ok(body) => {
                *shapes = table;
                return Ok(body);
            }
            Err(error) if error.fault == Fault::Missing => missing = missing.or(Some(error)),
            Err(error) => {
                why.get_or_insert(error);
            }
        }
    }
    Err(missing.or(why).unwrap_or_else(|| Error::refused("the roundings beside the face do not close")))
}
