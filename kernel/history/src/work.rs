// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a step gets and what it gives back.

use crate::changes::changes;
use crate::names::{Mark, Naming, copied};
use crate::{Changes, Drawn, Named, Quantity, Shown, Use, Value};
use body::{Body, Shapes};
use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The bench at which the function of a step stands: its settings, worked out, the bodies that it asked for, and room for
/// what it makes. It sees nothing else of the design, so it is built again exactly when one of these changes.
#[derive(Debug)]
pub struct Work {
    /// The surfaces of all bodies here. What the step makes goes on them, too.
    pub shapes: Shapes,
    pub(crate) step: u32,
    pub(crate) values: BTreeMap<String, Value>,
    pub(crate) bodies: BTreeMap<String, (Arc<Named>, Use)>,
    pub(crate) drawn: BTreeMap<String, Arc<Drawn>>,
    /// Bodies that are not on `shapes` yet: only when the step is really built they are put there.
    pub(crate) waiting: Vec<(String, Arc<Shown>, Use)>,
    out: Vec<(String, Named)>,
    made: Made,
}

/// What a step has made.
#[derive(Clone, Debug, Default)]
pub struct Made {
    /// The bodies, new ones and changed ones.
    pub bodies: Vec<(String, Arc<Shown>)>,
    /// The names of bodies that are not there any more.
    pub gone: Vec<String>,
    /// Sketches.
    pub sketches: Vec<(String, Arc<Drawn>)>,
    /// Values, for formulas of later steps.
    pub values: Vec<(String, Quantity)>,
    /// What became of the faces and edges.
    pub changes: Changes,
}

impl Made {
    /// Whether a body or sketch has this name.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.bodies.iter().any(|(own, _)| own == name) || self.sketches.iter().any(|(own, _)| own == name)
    }

    /// The same with another name for a body or sketch.
    pub(crate) fn renamed(&self, old: &str, new: &str) -> Made {
        let mut made = self.clone();
        let bodies = made.bodies.iter_mut().map(|(name, _)| name).chain(made.sketches.iter_mut().map(|(name, _)| name));
        for name in bodies.chain(&mut made.changes.after).filter(|name| *name == old) {
            *name = new.into();
        }
        made
    }
}

impl Work {
    pub(crate) fn new(step: u32, values: BTreeMap<String, Value>) -> Work {
        Work {
            shapes: Shapes::default(),
            step,
            values,
            bodies: BTreeMap::new(),
            drawn: BTreeMap::new(),
            waiting: Vec::new(),
            out: Vec::new(),
            made: Made::default(),
        }
    }

    /// Puts the bodies that the step asked for on its shapes.
    pub(crate) fn unpack(&mut self) -> Result<()> {
        for (name, body, way) in std::mem::take(&mut self.waiting) {
            let named = body.put_on(&mut self.shapes)?;
            self.bodies.insert(name, (Arc::new(named), way));
        }
        Ok(())
    }

    fn value_of(&self, key: &str) -> Result<&Value> {
        self.values.get(key).ok_or_else(|| Error::name(format!("this step has no setting {key}")))
    }

    fn wrong<T>(&self, key: &str, what: &str) -> Result<T> {
        Err(Error::argument(format!("the setting {key} is no {what}")))
    }

    /// A length in millimetres, an angle in radians or a plain number.
    pub fn number(&self, key: &str) -> Result<f64> {
        if let Value::Number(value) = self.value_of(key)? { Ok(*value) } else { self.wrong(key, "number") }
    }

    /// A whole number.
    pub fn count(&self, key: &str) -> Result<u32> {
        if let Value::Count(count) = self.value_of(key)? { Ok(*count) } else { self.wrong(key, "whole number") }
    }

    /// Whether a switch is on.
    pub fn is_on(&self, key: &str) -> Result<bool> {
        if let Value::Switch(is) = self.value_of(key)? { Ok(*is) } else { self.wrong(key, "switch") }
    }

    /// A text, a word that was chosen, or the name for something new.
    pub fn text(&self, key: &str) -> Result<&str> {
        if let Value::Text(text) = self.value_of(key)? { Ok(text) } else { self.wrong(key, "text") }
    }

    /// The lines of a table: the key of each and its numbers.
    pub fn rows(&self, key: &str) -> Result<&[(u32, Vec<f64>)]> {
        if let Value::Rows(rows) = self.value_of(key)? { Ok(rows) } else { self.wrong(key, "table") }
    }

    /// The names in a setting for bodies or sketches.
    pub fn names(&self, key: &str) -> Result<&[String]> {
        if let Value::Names(names) = self.value_of(key)? { Ok(names) } else { self.wrong(key, "list of names") }
    }

    /// The bodies of a setting, with their names.
    pub fn bodies(&self, key: &str) -> Result<Vec<(String, Arc<Named>)>> {
        self.names(key)?.iter().map(|name| Ok((name.clone(), self.called(name)?))).collect()
    }

    /// The one body of a setting, with its name.
    pub fn body(&self, key: &str) -> Result<(String, Arc<Named>)> {
        let mut all = self.bodies(key)?;
        if all.len() == 1 { Ok(all.swap_remove(0)) } else { self.wrong(key, "one body") }
    }

    fn called(&self, name: &str) -> Result<Arc<Named>> {
        let found = self.bodies.get(name).map(|(body, _)| body.clone());
        found.ok_or_else(|| Error::name(format!("this step did not ask for a body {name}")))
    }

    /// The sketches of a setting, with their names.
    pub fn sketches(&self, key: &str) -> Result<Vec<(String, Arc<Drawn>)>> {
        let find = |name: &String| {
            let found = self.drawn.get(name).cloned();
            Ok((name.clone(), found.ok_or_else(|| Error::name(format!("this step did not ask for a sketch {name}")))?))
        };
        self.names(key)?.iter().map(find).collect()
    }

    /// Faces that were chosen: each with its body and its number there.
    pub fn faces(&self, key: &str) -> Result<Vec<(Arc<Named>, u32)>> {
        let Value::Faces(faces) = self.value_of(key)? else { return self.wrong(key, "choice of faces") };
        faces.iter().map(|(body, face)| Ok((self.called(body)?, *face))).collect()
    }

    /// The numbers of the chosen faces of one body. Refused when a face belongs to another one.
    pub fn faces_of(&self, key: &str, body: &str) -> Result<Vec<u32>> {
        let Value::Faces(faces) = self.value_of(key)? else { return self.wrong(key, "choice of faces") };
        of_one(faces, key, body)
    }

    /// The numbers of the chosen edges of one body. Refused when an edge belongs to another one.
    pub fn edges_of(&self, key: &str, body: &str) -> Result<Vec<u32>> {
        let Value::Edges(edges) = self.value_of(key)? else { return self.wrong(key, "choice of edges") };
        of_one(edges, key, body)
    }

    /// Names the faces of a body that the step has made from nothing. Faces without a mark are called after their
    /// neighbours, or after their number when no face has a mark.
    pub fn fresh(&self, body: Body, marks: &[Mark]) -> Result<Named> {
        self.after(body, &[], marks)
    }

    /// Names the faces of a body that the step has made out of others, such as a cut: what still lies on a face of theirs
    /// keeps its name.
    pub fn after(&self, body: Body, from: &[&Named], marks: &[Mark]) -> Result<Named> {
        self.named(body, from, marks, &[], &|_| String::new())
    }

    /// As [`after`](Work::after) for a step that works on edges of a body: what lies where an edge was is called after it.
    pub fn after_edges(&self, body: Body, (name, from): (&str, &Named), edges: &[u32]) -> Result<Named> {
        let edges: Vec<_> = edges.iter().map(|edge| (0, name.to_string(), *edge)).collect();
        self.named(body, &[from], &[], &edges, &|_| String::new())
    }

    /// As [`after`](Work::after) with a word before the names of new faces that depends on their place: "hole 2 ".
    pub fn after_parts(
        &self,
        body: Body,
        from: &Named,
        marks: &[Mark],
        part: &dyn Fn(Vec3) -> String,
    ) -> Result<Named> {
        self.named(body, &[from], marks, &[], part)
    }

    fn named(
        &self,
        body: Body,
        from: &[&Named],
        marks: &[Mark],
        edges: &[(usize, String, u32)],
        part: &dyn Fn(Vec3) -> String,
    ) -> Result<Named> {
        Naming { step: self.step, shapes: &self.shapes, from, marks, edges, part }.name(body)
    }

    /// The same body at another place: its faces keep their names.
    pub fn moved(&mut self, one: &Named, matrix: &Matrix) -> Result<Named> {
        let body = feature::moved(&mut self.shapes, &one.body, matrix)?;
        copied(&self.shapes, one, body, None)
    }

    /// A copy of a body at another place: the names of its faces say that they belong to this copy.
    pub fn copy(&mut self, one: &Named, matrix: &Matrix, copy: &str) -> Result<Named> {
        let body = feature::moved(&mut self.shapes, &one.body, matrix)?;
        copied(&self.shapes, one, body, Some((self.step, copy.into())))
    }

    /// Gives a body back: a new one, or a new shape for one that the step asked for to change it. Refused when it is empty
    /// or not closed, and when there is one with this name that the step did not ask for.
    pub fn put(&mut self, name: &str, body: Named) -> Result<()> {
        if name.trim().is_empty() {
            return Err(Error::argument("a body needs a name"));
        }
        if body.body.mesh.triangles.is_empty() {
            return Err(Error::refused(format!("nothing is left of {name}")));
        }
        if body.body.solid {
            body.body.mesh.check().map_err(|what| Error::broken(format!("{name} is no closed solid: {what}")))?;
        }
        if self.out.iter().any(|(other, _)| other == name) {
            return Err(Error::argument(format!("the step makes two bodies {name}")));
        }
        self.out.push((name.into(), body));
        Ok(())
    }

    /// Gives a sketch back.
    pub fn draw(&mut self, name: &str, sketch: Drawn) -> Result<()> {
        if name.trim().is_empty() || self.made.sketches.iter().any(|(other, _)| other == name) {
            return Err(Error::argument(format!("a sketch needs a name of its own, not {name}")));
        }
        self.made.sketches.push((name.into(), Arc::new(sketch)));
        Ok(())
    }

    /// Gives a value back. Later steps use it as `'name of the step'.name`.
    pub fn value(&mut self, name: &str, value: Quantity) -> Result<()> {
        if self.made.values.iter().any(|(other, _)| other == name) {
            return Err(Error::argument(format!("the step gives two values {name}")));
        }
        self.made.values.push((name.into(), value));
        Ok(())
    }

    /// Compares what went in with what came out, and gives each body its own surfaces.
    pub(crate) fn finish(mut self) -> Result<Made> {
        let is_used = |(name, (_, way)): &(&String, &(Arc<Named>, Use))| match way {
            Use::Read => false,
            Use::Take => true,
            Use::Change => self.out.iter().any(|(other, _)| other == *name),
        };
        let used: Vec<(&str, &Named)> =
            self.bodies.iter().filter(is_used).map(|(name, (body, _))| (name.as_str(), &**body)).collect();
        for (name, (_, way)) in &self.bodies {
            let is_back = self.out.iter().any(|(other, _)| other == name);
            if *way == Use::Read && is_back {
                return Err(Error::argument(format!("the step changes {name}, but asked for it only to look at it")));
            }
            if *way == Use::Take && !is_back {
                self.made.gone.push(name.clone());
            }
        }
        let out: Vec<(&str, &Named)> = self.out.iter().map(|(name, body)| (name.as_str(), body)).collect();
        self.made.changes = changes(&self.shapes, &used, &out)?;
        for (name, body) in self.out {
            self.made.bodies.push((name, Arc::new(body.shown(&self.shapes)?)));
        }
        Ok(self.made)
    }
}

fn of_one(chosen: &[(String, u32)], key: &str, body: &str) -> Result<Vec<u32>> {
    if let Some((other, _)) = chosen.iter().find(|(name, _)| name != body) {
        return Err(Error::argument(format!("{key}: this step works on {body}, and one of them belongs to {other}")));
    }
    let mut numbers: Vec<u32> = chosen.iter().map(|(_, number)| *number).collect();
    numbers.sort_unstable();
    numbers.dedup();
    Ok(numbers)
}
