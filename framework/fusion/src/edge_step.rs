// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What chamfers and fillets have in common: they take groups of edges, change the bodies of these edges, and write one
//! step into the history. All bodies are worked out first, so an error leaves the design as it was.

use crate::apply::give;
use crate::{BRepEdge, BRepFace, Base, Collection, Error, Fault, Feature, Object, ObjectCollection, Result};
use ::body::{Body, Mesh, Topology};
use design::{BodyId, FeatureId, Session};
use std::collections::BTreeSet;
use std::rc::Rc;

/// Edges of a chamfer or a fillet that get the same size.
pub(crate) struct Group<S> {
    pub edges: ObjectCollection,
    /// Also the edges that run on smoothly from the given ones.
    pub chain: bool,
    pub size: S,
}

/// The edges of one body, by their numbers and each once, in groups with their sizes.
struct Task<S> {
    body: BodyId,
    topology: Rc<Topology>,
    groups: Vec<(Vec<u32>, S)>,
}

/// Changes the bodies of the edges. `features` is the list that gets the new feature, `word` is "Chamfer" or "Fillet",
/// and `work` changes one body.
pub(crate) fn add<S: Clone>(
    features: &Base,
    word: &str,
    groups: &[Group<S>],
    work: impl Fn(&mut Session, &Body, &Topology, &[(Vec<u32>, S)]) -> Result<Body>,
) -> Result<FeatureId> {
    let component = features.component_id()?;
    let tasks = tasks(features, word, groups)?;
    if tasks.is_empty() {
        return Err(Error::refused(format!("the {} has no edges", word.to_lowercase())));
    }
    let app = features.app()?;
    let (feature, made) = app.change(|session| {
        let (mut changes, mut made) = (Vec::new(), Vec::new());
        for Task { body: id, topology, groups } in &tasks {
            let node = session.body(*id)?;
            let (old, name) = (node.shape.clone(), node.name.clone());
            if node.component != component {
                // A size is the same in every component. Fusion was seen to build such a design, but only its outer sizes
                // were looked at.
                let rule = format!("a {} changes {name} in another component as in its own", word.to_lowercase());
                session.report.assume(rule);
            }
            let new =
                work(session, &old, topology, groups).map_err(|error| in_fusions_words(session, error, word, &name))?;
            made.push(new_faces(&old, &new));
            changes.push((*id, session.kernel.pieces(&new)?));
        }
        let feature = session.step(component, word, |session, feature| {
            let mut bodies = Vec::new();
            for (id, pieces) in changes {
                bodies.extend(give(session, id, pieces)?);
            }
            session.feature_mut(feature)?.bodies = bodies;
            Ok(())
        })?;
        Ok((feature, made))
    })?;
    app.keep_made(feature, made);
    Ok(feature)
}

/// Sorts the edges by their bodies. Chosen: an edge that is in two groups belongs to the first; not compared with Fusion.
fn tasks<S: Clone>(features: &Base, word: &str, groups: &[Group<S>]) -> Result<Vec<Task<S>>> {
    let mut tasks: Vec<Task<S>> = Vec::new();
    for group in groups {
        let mut given: Vec<(BodyId, Rc<Topology>, Vec<u32>)> = Vec::new();
        for entity in group.edges.all()? {
            let edge = edge(&entity, word)?;
            let (body, _, topology) = edge.shape()?;
            let number = edge.number()?;
            match given.iter_mut().find(|(id, ..)| *id == body) {
                Some((.., numbers)) => numbers.push(number),
                None => given.push((body, topology, vec![number])),
            }
        }
        for (body, topology, mut numbers) in given {
            if group.chain {
                let chain = |session: &Session| session.kernel.tangent_chain(&session.shapes, &topology, &numbers);
                numbers = features.app()?.read(chain)?;
            }
            let place = tasks.iter().position(|task| task.body == body).unwrap_or(tasks.len());
            if place == tasks.len() {
                tasks.push(Task { body, topology, groups: Vec::new() });
            }
            let mut taken: BTreeSet<u32> = tasks[place].groups.iter().flat_map(|(edges, _)| edges).copied().collect();
            numbers.retain(|number| taken.insert(*number));
            if !numbers.is_empty() {
                tasks[place].groups.push((numbers, group.size.clone()));
            }
        }
    }
    Ok(tasks)
}

fn edge(entity: &Base, word: &str) -> Result<BRepEdge> {
    if let Some(edge) = BRepEdge::cast(entity) {
        return Ok(edge);
    }
    let word = word.to_lowercase();
    if BRepFace::cast(entity).is_some() || Feature::cast(entity).is_some() {
        return Err(entity.missing(&format!("a {word} of all edges of a {}", entity.class().name), "feature"));
    }
    Err(Error::argument(format!("a {word} takes edges, not a {}", entity.class().name)))
}

/// A model that catches the refusal sees the text of the Python runtime. The reason that the kernel gives goes into the
/// report. What is not written yet stays what it is, so that no model takes it for an answer of Fusion.
fn in_fusions_words(session: &mut Session, error: Error, word: &str, body: &str) -> Error {
    if !matches!(error.fault, Fault::Refused | Fault::Argument) {
        return error;
    }
    session.report.note(&error);
    Error::refused(format!("a {} could not be created on {body}", word.to_lowercase()))
}

/// The faces on surfaces that the body did not have before, as an open mesh. `Feature.faces` looks them up later.
fn new_faces(old: &Body, new: &Body) -> Body {
    let known: BTreeSet<u32> = old.mesh.surfaces.iter().copied().collect();
    let mut mesh = Mesh { points: new.mesh.points.clone(), ..Mesh::default() };
    for (triangle, surface) in new.mesh.triangles.iter().zip(&new.mesh.surfaces) {
        if !known.contains(surface) {
            mesh.triangles.push(*triangle);
            mesh.surfaces.push(*surface);
        }
    }
    Body { mesh, solid: false }
}
