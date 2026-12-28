// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How a feature brings its new solids together with the bodies that are there: what it changes, and what the bodies
//! are called afterwards. The rules are Fusion's.

use crate::loft::assume;
use crate::reach::{Named, Target, meet, met, near, span, takes_others, targets};
use crate::{Error, FeatureOperations, Result};
use ::body::measure::{Bounds, Tree};
use ::body::{Body, Mesh};
use design::{BodyId, ComponentId, FeatureId, Health, Session, inverse};
use num::Matrix;
use std::borrow::Cow;
use std::rc::Rc;

/// By which share the volumes of equal pieces may differ.
pub(crate) const SAME_SIZE: f64 = 1e-9;

/// How far, in millimetres, a point that two bodies share may be away from the facets of one of them: they lie up to
/// 0.002 mm beside a curved surface.
pub(crate) const ON: f64 = 0.0021;

/// The new shape of a body in pieces, the largest first. Without pieces the body is gone; without a body every piece
/// is a new one.
type Change = (Option<BodyId>, Vec<Body>);

/// What the health of a feature says when it changes none of the bodies that it names.
const MISSED: &str = "No target body!";

/// The solids of a feature in the coordinates of a body; `place` takes these to those of the solids.
pub(crate) fn seen_from<'a>(session: &mut Session, place: &Matrix, solids: &'a [Body]) -> Result<Cow<'a, [Body]>> {
    if *place == Matrix::IDENTITY {
        return Ok(Cow::Borrowed(solids));
    }
    let (kernel, back) = (session.kernel.clone(), inverse(place)?);
    let seen = solids.iter().map(|solid| kernel.moved(&mut session.shapes, solid, &back));
    Ok(Cow::Owned(seen.collect::<Result<Vec<_>>>()?))
}

/// Writes a feature into the history and does what it does. `tools` are its solids, each in one piece, in the
/// coordinates of its component. When something fails, nothing is changed and there is no feature.
pub(crate) fn apply(
    session: &mut Session,
    component: ComponentId,
    word: &str,
    tools: &[Body],
    operation: FeatureOperations,
    participants: Option<&[Named]>,
) -> Result<FeatureId> {
    let changes = changes(session, component, word, tools, operation, participants)?;
    let missed = changes.is_empty() && participants.is_some();
    session.step(component, word, |session, feature| {
        let bodies = carry_out(session, component, changes)?;
        let done = session.feature_mut(feature)?;
        done.bodies = bodies;
        if missed {
            // Fusion raises nothing here: only the health of the feature tells it.
            done.health = Health::Error;
            done.message = MISSED.to_string();
        }
        Ok(())
    })
}

/// Solids and what becomes of them: the part of a feature that a pattern does again in another place.
pub(crate) struct Work {
    pub tools: Vec<Body>,
    pub operation: FeatureOperations,
    pub participants: Option<Vec<Named>>,
}

/// Does several works one after the other, all as one feature. That it is unhealthy when none of them changes a body
/// that it names is taken over from the single feature; nobody has seen it in Fusion.
pub(crate) fn apply_all(
    session: &mut Session,
    component: ComponentId,
    word: &str,
    works: &[Work],
) -> Result<FeatureId> {
    session.step(component, word, |session, feature| {
        let mut bodies: Vec<BodyId> = Vec::new();
        let mut missed = !works.is_empty();
        for Work { tools, operation, participants } in works {
            let changes = changes(session, component, word, tools, *operation, participants.as_deref())?;
            missed &= changes.is_empty() && participants.is_some();
            for id in carry_out(session, component, changes)? {
                if !bodies.contains(&id) {
                    bodies.push(id);
                }
            }
        }
        let done = session.feature_mut(feature)?;
        done.bodies = bodies;
        if missed {
            done.health = Health::Error;
            done.message = MISSED.to_string();
        }
        Ok(())
    })
}

/// Works out what the solids of a feature change. Nothing is done yet.
fn changes(
    session: &mut Session,
    component: ComponentId,
    word: &str,
    tools: &[Body],
    operation: FeatureOperations,
    participants: Option<&[Named]>,
) -> Result<Vec<Change>> {
    if tools.is_empty() {
        return Err(Error::refused(format!("the feature {word} has no volume")));
    }
    Ok(match operation {
        FeatureOperations::NewBodyFeatureOperation => tools.iter().map(|tool| (None, vec![tool.clone()])).collect(),
        FeatureOperations::NewComponentFeatureOperation => {
            return Err(Error::missing("a feature that makes a new component", "fusion"));
        }
        _ => {
            let targets = targets(session, component, participants)?;
            let mut changes = match operation {
                FeatureOperations::JoinFeatureOperation => join(session, &targets, tools)?,
                FeatureOperations::CutFeatureOperation => cut(session, &targets, tools)?,
                _ => intersect(session, &targets, tools)?,
            };
            if participants.is_none() && takes_others(operation) {
                changes.extend(change_others(session, component, tools, operation)?);
            }
            changes
        }
    })
}

/// Gives the bodies their new shapes, and returns those that the changes left or made.
fn carry_out(session: &mut Session, component: ComponentId, changes: Vec<Change>) -> Result<Vec<BodyId>> {
    let mut bodies = Vec::new();
    for (body, pieces) in changes {
        match body {
            Some(id) => bodies.extend(give(session, id, pieces)?),
            None => {
                for piece in pieces {
                    bodies.push(session.add_body(component, piece)?);
                }
            }
        }
    }
    Ok(bodies)
}

/// Writes down when the kernel found no exact border somewhere in a body that it made of others.
pub(crate) fn note_rough(session: &mut Session, parts: &[&Body], made: &Body) {
    if session.kernel.rough(&session.shapes, parts, made).is_some() {
        assume(
            session,
            "a border between faces that hardly cross, or lie on each other, runs as their triangles cross",
        );
    }
}

/// Joins a body with others, cuts them out of it, or leaves what it has in common with all of them together. `tools` are
/// their shapes in the coordinates of its component, and `used_up` are the same bodies again when they are gone
/// afterwards. A join that leaves pieces apart gives them names as a cut does. A piece that came from a tool stays that
/// body, which is assumed: only the names were seen in Fusion. Also says how many bodies are left of the target: a direct
/// design forgets the step at its end.
pub(crate) fn combine(
    session: &mut Session,
    component: ComponentId,
    target: BodyId,
    tools: &[Body],
    used_up: &[BodyId],
    operation: FeatureOperations,
) -> Result<(FeatureId, usize)> {
    let changes = match operation {
        FeatureOperations::JoinFeatureOperation => {
            let shape = shape(session, target)?;
            let all: Vec<&Body> = std::iter::once(&*shape).chain(tools).collect();
            let whole = session.kernel.join(&session.shapes, &all)?;
            note_rough(session, &all, &whole);
            vec![(Some(target), in_order(session.kernel.pieces(&whole)?, &all)?)]
        }
        FeatureOperations::CutFeatureOperation => cut(session, &[Target::at_home(target)], tools)?,
        FeatureOperations::IntersectFeatureOperation => intersect(session, &[Target::at_home(target)], tools)?,
        _ => return Err(Error::refused("a combine joins, cuts or intersects")),
    };
    let mut heirs = Vec::new();
    if let (FeatureOperations::JoinFeatureOperation, [(_, pieces)]) = (operation, &changes[..])
        && pieces.len() > 1
    {
        heirs = came_from(session, target, tools, used_up, &pieces[1..])?;
    }
    let left = changes.first().map_or(1, |(_, pieces)| pieces.len());
    let step = session.step(component, "Combine", |session, feature| {
        // First the tools: a piece may then take a name that one of them had.
        for id in used_up.iter().filter(|id| !heirs.contains(&Some(**id))) {
            session.use_up_body(*id)?;
        }
        let bodies = match changes.into_iter().next() {
            Some((_, pieces)) => hand_out(session, target, pieces, &heirs)?,
            None => vec![target],
        };
        session.feature_mut(feature)?.bodies = bodies;
        Ok(())
    })?;
    Ok((step, left))
}

/// For each piece the tool that it came from: the one that most of its corners lie on. None for a piece of the target,
/// and for a second piece of a tool. A tool of another component stays there and is used up.
fn came_from(
    session: &Session,
    target: BodyId,
    tools: &[Body],
    used_up: &[BodyId],
    pieces: &[Body],
) -> Result<Vec<Option<BodyId>>> {
    let home = session.component_of(target)?;
    let whole = shape(session, target)?;
    let solids = std::iter::once(&*whole).chain(tools);
    let trees = solids.map(|solid| Tree::new(&solid.mesh)).collect::<Result<Vec<_>>>()?;
    let mut heirs: Vec<Option<BodyId>> = Vec::new();
    for piece in pieces {
        let on = |tree: &Tree| piece.mesh.points.iter().filter(|point| tree.nearest(**point).distance <= ON).count();
        let most = trees.iter().map(on).enumerate().rev().max_by_key(|(_, count)| *count);
        let tool = most.and_then(|(solid, _)| used_up.get(solid.checked_sub(1)?)).copied();
        let is_free = |id: &BodyId| !heirs.contains(&Some(*id)) && session.component_of(*id) == Ok(home);
        let tool = tool.filter(is_free);
        heirs.push(tool);
    }
    Ok(heirs)
}

/// The largest piece first, and those of one size in the order of the solids that they touch. Without this the last
/// digits of their volumes would decide which of two equal parts is called `(1)`. `pieces` comes sorted by volume.
fn in_order(pieces: Vec<Body>, solids: &[&Body]) -> Result<Vec<Body>> {
    let sizes: Vec<f64> = pieces.iter().map(|piece| volume(&piece.mesh)).collect();
    let is_twin = |i: usize| {
        let same = |j: usize| sizes.get(j).is_some_and(|other| (other - sizes[i]).abs() <= SAME_SIZE * sizes[i]);
        same(i + 1) || i > 0 && same(i - 1)
    };
    if !(0..sizes.len()).any(is_twin) {
        return Ok(pieces);
    }
    let trees = solids.iter().map(|solid| Tree::new(&solid.mesh)).collect::<Result<Vec<_>>>()?;
    let first_touched = |mesh: &Mesh| {
        let touches = |tree: &Tree| {
            mesh.triangles.iter().flatten().any(|point| tree.nearest_within(mesh.points[*point as usize], ON).is_some())
        };
        trees.iter().position(touches)
    };
    let mut placed: Vec<(Option<usize>, Body)> = Vec::new();
    for (i, piece) in pieces.into_iter().enumerate() {
        placed.push((if is_twin(i) { first_touched(&piece.mesh) } else { None }, piece));
    }
    placed.sort_by_key(|(solid, _)| *solid);
    Ok(largest_first(placed.into_iter().map(|(_, piece)| piece).collect()))
}

/// Sorts pieces by their volume. Those of one size keep their order.
pub(crate) fn largest_first(pieces: Vec<Body>) -> Vec<Body> {
    let sized = pieces.into_iter().enumerate().map(|(place, piece)| (volume(&piece.mesh), place, piece));
    let mut sized: Vec<(f64, usize, Body)> = sized.collect();
    sized.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut rank, mut last) = (0, f64::INFINITY);
    let mut ranked = Vec::new();
    for (volume, place, piece) in sized {
        if last - volume > SAME_SIZE * last {
            rank += 1;
        }
        last = volume;
        ranked.push((rank, place, piece));
    }
    ranked.sort_by_key(|(rank, place, _)| (*rank, *place));
    ranked.into_iter().map(|(_, _, piece)| piece).collect()
}

/// Gives a body its new shape. The largest piece keeps the name and all references; the others are copies of the body
/// called `name (1)`, `name (2)` and so on.
pub(crate) fn give(session: &mut Session, id: BodyId, pieces: Vec<Body>) -> Result<Vec<BodyId>> {
    hand_out(session, id, pieces, &[])
}

/// As `give`. `heirs` names a body that is there already for the second piece, the third and so on: it gets the shape and
/// the name of the piece, and keeps its look and all references.
fn hand_out(session: &mut Session, id: BodyId, pieces: Vec<Body>, heirs: &[Option<BodyId>]) -> Result<Vec<BodyId>> {
    let mut pieces = pieces.into_iter();
    let Some(largest) = pieces.next() else {
        session.remove_body(id)?;
        return Ok(Vec::new());
    };
    let mut bodies = vec![id];
    for (i, piece) in pieces.enumerate() {
        let first = session.body(id)?;
        let (component, name, visible) = (first.component, first.name.clone(), first.visible);
        if let Some(Some(heir)) = heirs.get(i) {
            session.change_body(*heir, piece)?;
            session.rename_as_piece(*heir, &name)?;
            bodies.push(*heir);
            continue;
        }
        let new = session.add_named_body(component, &name, Rc::new(piece))?;
        session.body_mut(new)?.visible = visible;
        session.dress_like(new, id, false)?;
        bodies.push(new);
    }
    session.change_body(id, largest)?;
    Ok(bodies)
}

/// Puts those of the solids together that touch each other. One that touches none stays as it is.
pub(crate) fn united(session: &mut Session, solids: Vec<Body>) -> Result<Vec<Body>> {
    let mut groups: Vec<(Bounds, Body)> = Vec::new();
    for solid in solids {
        let mut whole = (span(&solid)?, solid);
        let mut place = groups.len();
        let mut i = 0;
        while i < groups.len() {
            let joined = if meet(&groups[i].0, &whole.0) { joined(session, &groups[i].1, &whole.1)? } else { None };
            match joined {
                Some(body) => {
                    whole = (span(&body)?, body);
                    groups.remove(i);
                    place = place.min(i);
                }
                None => i += 1,
            }
        }
        groups.insert(place.min(groups.len()), whole);
    }
    Ok(groups.into_iter().map(|(_, body)| body).collect())
}

/// What a cut or an intersection without named bodies does outside of its component. Fusion's definitions say that all
/// bodies take part "that are intersected by the feature", and name no component. That this means the bodies of all
/// components is assumed: nobody has seen it, so a design in which such a body really changes says so. An intersection
/// leaves alone what it does not meet. A body that is met in several places would be cut differently in each: missing.
fn change_others(
    session: &mut Session,
    component: ComponentId,
    tools: &[Body],
    operation: FeatureOperations,
) -> Result<Vec<Change>> {
    let met = met(session, component, tools)?;
    let (word, mut changes) = match operation {
        FeatureOperations::CutFeatureOperation => ("a cut", cut(session, &met, tools)?),
        _ => ("an intersection", intersect(session, &met, tools)?),
    };
    changes.retain(|(body, pieces)| {
        let old = body.and_then(|id| shape(session, id).ok()).map_or(0.0, |shape| volume(&shape.mesh));
        let new: f64 = pieces.iter().map(|piece| volume(&piece.mesh)).sum();
        let is_missed = pieces.is_empty() && operation == FeatureOperations::IntersectFeatureOperation;
        !is_missed && (new - old).abs() > SAME_SIZE * old
    });
    let mut names = Vec::new();
    for (i, (body, _)) in changes.iter().enumerate() {
        let id = body.ok_or_else(|| Error::broken("a cut of other components made a body"))?;
        let name = session.body(id)?.name.clone();
        if changes[..i].iter().any(|(other, _)| other == body) || session.place_of(component).is_err() {
            return Err(Error::missing(
                &format!("{word} that reaches {name} of another component in several places"),
                "fusion",
            ));
        }
        names.push(format!("'{name}'"));
    }
    if !names.is_empty() {
        session.report.assume(format!("{word} without named bodies reaches {} in another component", names.join(", ")));
    }
    Ok(changes)
}

fn cut(session: &mut Session, targets: &[Target], tools: &[Body]) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    for Target { body, place } in targets {
        let (target, tools) = (shape(session, *body)?, seen_from(session, place, tools)?);
        let near = near(&target, &tools)?;
        if near.is_empty() {
            continue;
        }
        let near: Vec<&Body> = near.into_iter().map(|i| &tools[i]).collect();
        let left = session.kernel.cut(&session.shapes, &target, &near)?;
        let old = volume(&target.mesh);
        if (volume(&left.mesh) - old).abs() > 1e-9 * old {
            let parts: Vec<&Body> = std::iter::once(&*target).chain(near.iter().copied()).collect();
            note_rough(session, &parts, &left);
            changes.push((Some(*body), in_order(session.kernel.pieces(&left)?, &near)?));
        }
    }
    Ok(changes)
}

/// A body that the tools do not reach has nothing in common with them, so it is gone afterwards.
fn intersect(session: &mut Session, targets: &[Target], tools: &[Body]) -> Result<Vec<Change>> {
    let kernel = session.kernel.clone();
    let all: Vec<&Body> = tools.iter().collect();
    let whole = if let [tool] = tools { tool.clone() } else { kernel.join(&session.shapes, &all)? };
    note_rough(session, &all, &whole);
    let whole = [whole];
    let mut changes = Vec::new();
    for Target { body, place } in targets {
        let (target, tools) = (shape(session, *body)?, seen_from(session, place, tools)?);
        let common = if near(&target, &tools)?.is_empty() {
            Vec::new()
        } else {
            let whole = seen_from(session, place, &whole)?;
            let common = kernel.intersect(&session.shapes, &target, &whole[0])?;
            note_rough(session, &[&target, &whole[0]], &common);
            in_order(kernel.pieces(&common)?, &tools.iter().collect::<Vec<_>>())?
        };
        changes.push((Some(*body), common));
    }
    Ok(changes)
}

/// Every tool becomes one with the bodies that it touches. All bodies that hang together through tools become the first
/// of them, and the others are gone. A tool that touches nothing becomes a new body.
fn join(session: &mut Session, targets: &[Target], tools: &[Body]) -> Result<Vec<Change>> {
    let tools = united(session, tools.to_vec())?;
    let mut touched: Vec<Vec<BodyId>> = vec![Vec::new(); tools.len()];
    let mut ready: Vec<(BodyId, Option<Body>)> = Vec::new();
    for Target { body, place } in targets {
        let (target, tools) = (shape(session, *body)?, seen_from(session, place, &tools)?);
        let (parts, whole) = touching(session, &target, &tools)?;
        ready.push((*body, whole));
        for tool in parts {
            touched[tool].push(*body);
        }
    }

    let mut groups: Vec<(Vec<BodyId>, Vec<usize>)> = Vec::new();
    for (tool, bodies) in touched.into_iter().enumerate() {
        let shared = |group: &(Vec<BodyId>, Vec<usize>)| group.0.iter().any(|body| bodies.contains(body));
        let (linked, others): (Vec<_>, Vec<_>) = groups.into_iter().partition(shared);
        let mut whole = (Vec::new(), Vec::new());
        for (members, parts) in linked.into_iter().chain([(bodies, vec![tool])]) {
            for body in members {
                if !whole.0.contains(&body) {
                    whole.0.push(body);
                }
            }
            whole.1.extend(parts);
        }
        groups = others;
        groups.push(whole);
    }

    let mut changes = Vec::new();
    for (bodies, parts) in groups {
        // A body that shares no tool with another one: the search for what it touches has joined it already.
        let alone = if let [id] = bodies[..] { ready.iter_mut().find(|(body, _)| *body == id) } else { None };
        let whole = match alone.and_then(|(_, whole)| whole.take()) {
            Some(whole) => whole,
            None => {
                // All in the coordinates of the body that stays, or in those of the feature if there is none.
                let place = |id: &BodyId| targets.iter().find(|target| target.body == *id).map(|target| target.place);
                let home = bodies.first().and_then(place).unwrap_or(Matrix::IDENTITY);
                let (tools, back) = (seen_from(session, &home, &tools)?, inverse(&home)?);
                let mut shapes: Vec<Rc<Body>> = Vec::new();
                for id in &bodies {
                    let there = place(id).filter(|place| *place != home).map(|place| place.then(&back));
                    shapes.push(session.shape_at(*id, &there.unwrap_or(Matrix::IDENTITY))?);
                }
                let parts = parts.iter().map(|i| &tools[*i]);
                let all: Vec<&Body> = shapes.iter().map(|body| &**body).chain(parts).collect();
                if let [tool] = all[..] {
                    tool.clone()
                } else {
                    let whole = session.kernel.join(&session.shapes, &all)?;
                    note_rough(session, &all, &whole);
                    whole
                }
            }
        };
        changes.push((bodies.first().copied(), session.kernel.pieces(&whole)?));
        changes.extend(bodies.iter().skip(1).map(|id| (Some(*id), Vec::new())));
    }
    Ok(changes)
}

/// The tools that touch a body, by their places, and all of it as one where that is known by then. Tools do not touch
/// each other.
fn touching(session: &mut Session, body: &Body, tools: &[Body]) -> Result<(Vec<usize>, Option<Body>)> {
    let near = near(body, tools)?;
    if near.len() > 1 {
        // Mostly all of them do. Then one join tells it.
        let all: Vec<&Body> = std::iter::once(body).chain(near.iter().map(|i| &tools[*i])).collect();
        let whole = session.kernel.join(&session.shapes, &all)?;
        if session.kernel.pieces(&whole)?.len() == 1 {
            note_rough(session, &all, &whole);
            return Ok((near, Some(whole)));
        }
    }
    let (mut touching, mut last) = (Vec::new(), None);
    for i in near {
        if let Some(whole) = joined(session, body, &tools[i])? {
            touching.push(i);
            last = Some(whole);
        }
    }
    let whole = if touching.len() == 1 { last } else { None };
    Ok((touching, whole))
}

/// Both as one body, if they touch. The second one is in one piece.
fn joined(session: &mut Session, first: &Body, second: &Body) -> Result<Option<Body>> {
    let whole = session.kernel.join(&session.shapes, &[first, second])?;
    if session.kernel.pieces(&whole)?.len() > session.kernel.pieces(first)?.len() {
        return Ok(None);
    }
    note_rough(session, &[first, second], &whole);
    Ok(Some(whole))
}

fn shape(session: &Session, id: BodyId) -> Result<Rc<Body>> {
    Ok(session.body(id)?.shape.clone())
}

/// The volume between the facets. It tells whether something was cut away without asking for the exact surfaces.
pub(crate) fn volume(mesh: &Mesh) -> f64 {
    let Some(base) = mesh.points.first().copied() else {
        return 0.0;
    };
    let six = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mesh.points[i as usize] - base);
        a.dot(b.cross(c))
    };
    mesh.triangles.iter().map(six).sum::<f64>() / 6.0
}
