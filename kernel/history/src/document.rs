// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A design that somebody works on: changes that can be taken back, and that are refused when they break what stood before.

use crate::linked::{Look, look, no_circle, path_of, read};
use crate::store::{checksum, write};
use crate::{Built, Design, Entry, FaceRef, Kept, NewStep, Origins, Shown, State, Workshop, store};
use crate::{EdgeRef, Made};
use body::{Body, Shapes};
use num::{Error, Result};
use std::collections::BTreeSet;
use std::sync::Arc;

/// So many changes can be taken back.
const MOST: usize = 1000;

/// A design, its workshop, what was built last, and the changes that can be taken back.
pub struct Document {
    design: Design,
    workshop: Workshop,
    built: Built,
    /// The design before each change, with the name of the change; the last one at the end.
    past: Vec<(String, Design)>,
    /// What was taken back.
    future: Vec<(String, Design)>,
    /// The checksum of the file when the design was stored last.
    stored: Option<String>,
}

impl Document {
    /// Begins to work on a design.
    pub fn new(design: Design, workshop: Workshop) -> Document {
        let mut document =
            Document { built: Built::nothing(), design, workshop, past: Vec::new(), future: Vec::new(), stored: None };
        document.build();
        document
    }

    /// Opens the file at this path, counted from the folder of the workshop's files.
    pub fn open(path: &str, workshop: Workshop) -> Result<Document> {
        let path = path_of("", path)?;
        let told = |error: Error| Error { text: format!("{path}: {}", error.text), ..error };
        let mut design = store::read(&read(&*workshop.files, &path)?).map_err(told)?;
        design.path.clone_from(&path);
        let stored = Some(checksum(&write(&design)?));
        Ok(Document { stored, ..Document::new(design, workshop) })
    }

    /// The design as it is written.
    pub fn design(&self) -> &Design {
        &self.design
    }

    /// The design as it was built last.
    pub fn built(&self) -> &Built {
        &self.built
    }

    /// The workshop, for its library and its files.
    pub fn workshop(&mut self) -> &mut Workshop {
        &mut self.workshop
    }

    /// Builds what has changed, such as after another library or other files came into the workshop.
    pub fn build(&mut self) -> &Built {
        self.built = self.workshop.build(&self.design);
        // Links, own steps and bodies from outside keep what they have for the file. An old result never takes the place
        // of the copy
        for outcome in self.built.outcomes.iter().filter(|outcome| outcome.state == State::Built) {
            let Ok(step) = self.design.step(outcome.step) else { continue };
            let keeps = self.workshop.library.find(&step.operation).is_ok_and(|operation| operation.keeps);
            if let (true, Some(made)) = (keeps && step.operation != "given", &outcome.made) {
                let kept = Kept { key: outcome.key.clone(), made: made.clone() };
                self.design.kept.insert(outcome.step, Arc::new(kept));
            }
        }
        &self.built
    }

    /// Changes the design as a whole: when `change` ends in an error, nothing has happened. Then builds it. Steps that fail
    /// now say so in [`built`](Document::built).
    pub fn edit<T>(&mut self, name: &str, change: impl FnOnce(&mut Design) -> Result<T>) -> Result<T> {
        let mut design = self.design.clone();
        let value = change(&mut design)?;
        self.accept(name, design);
        self.build();
        Ok(value)
    }

    /// As [`edit`](Document::edit), and refused with nothing changed when a step that was built before is not built any
    /// more: the error names each such step and why.
    pub fn edit_safely<T>(&mut self, name: &str, change: impl FnOnce(&mut Design) -> Result<T>) -> Result<T> {
        let mut design = self.design.clone();
        let value = change(&mut design)?;
        let built = self.workshop.build(&design);
        let broken = self.broken_in(&built);
        if !broken.is_empty() {
            let one = |step: &u32| -> Result<String> {
                let why = built.outcome(*step)?.error.as_ref().map_or("", |error| &error.text);
                Ok(format!("'{}': {why}", design.step(*step)?.name))
            };
            let all = broken.iter().map(one).collect::<Result<Vec<_>>>()?;
            return Err(Error::refused(format!("{name} breaks {}", all.join("; "))));
        }
        self.accept(name, design);
        self.build();
        Ok(value)
    }

    /// The steps that were built and are not in another build, although they are on there.
    fn broken_in(&self, built: &Built) -> Vec<u32> {
        let was = |step: u32| self.built.outcome(step).is_ok_and(|outcome| outcome.state == State::Built);
        let is_broken = |state| matches!(state, State::Failed | State::Waits | State::Old);
        built.outcomes.iter().filter(|one| is_broken(one.state) && was(one.step)).map(|one| one.step).collect()
    }

    fn accept(&mut self, name: &str, design: Design) {
        self.past.push((name.into(), std::mem::replace(&mut self.design, design)));
        self.future.clear();
        if self.past.len() > MOST {
            self.past.remove(0);
        }
    }

    /// Puts a step at another place, see [`Design::move_step`]. Refused when it, or one that needs it, would not find its
    /// bodies, faces or edges there.
    pub fn move_step(&mut self, step: u32, place: usize) -> Result<()> {
        self.edit_safely("Move step", |design| design.move_step(step, place))
    }

    /// Puts a group at another place, see [`Design::move_group`]. Refused as [`move_step`](Document::move_step) is.
    pub fn move_group(&mut self, group: u32, place: usize) -> Result<()> {
        self.edit_safely("Move group", |design| design.move_group(group, place))
    }

    /// Takes a step out. Refused when others need it; the error names them.
    pub fn remove(&mut self, step: u32) -> Result<()> {
        self.edit_safely("Remove step", |design| design.remove(step))
    }

    /// Takes a step out, and all others that cannot be built without it. Gives their names, in the order of the list.
    pub fn remove_with_all(&mut self, step: u32) -> Result<Vec<String>> {
        let mut design = self.design.clone();
        let mut gone = BTreeSet::from([step]);
        design.remove(step)?;
        // Each round takes out at least one step
        loop {
            let built = self.workshop.build(&design);
            let broken = self.broken_in(&built);
            if broken.is_empty() {
                break;
            }
            for step in broken {
                gone.insert(step);
                design.remove(step)?;
            }
        }
        let names = self.design.steps().iter().filter(|step| gone.contains(&step.id)).map(|step| step.name.clone());
        let names = names.collect();
        self.accept("Remove steps", design);
        self.build();
        Ok(names)
    }

    /// Takes the last change back, and gives its name. `None` when there is none.
    pub fn undo(&mut self) -> Option<String> {
        let (name, design) = self.past.pop()?;
        self.future.push((name.clone(), std::mem::replace(&mut self.design, design)));
        self.build();
        Some(name)
    }

    /// Makes the change again that was taken back last, and gives its name.
    pub fn redo(&mut self) -> Option<String> {
        let (name, design) = self.future.pop()?;
        self.past.push((name.clone(), std::mem::replace(&mut self.design, design)));
        self.build();
        Some(name)
    }

    /// The names of the changes that can be taken back, the last one at the end.
    pub fn past(&self) -> impl Iterator<Item = &str> {
        self.past.iter().map(|(name, _)| name.as_str())
    }

    /// The names of the changes that can be made again, the next one at the end.
    pub fn future(&self) -> impl Iterator<Item = &str> {
        self.future.iter().map(|(name, _)| name.as_str())
    }

    /// A face of a body as it is before a step, by its number there, for a setting of this step.
    pub fn face(&self, step: u32, body: &str, face: u32) -> Result<FaceRef> {
        FaceRef::of(body, self.built.body_before(step, body)?, face)
    }

    /// An edge of a body as it is before a step, by its number there, for a setting of this step.
    pub fn edge(&self, step: u32, body: &str, edge: u32) -> Result<EdgeRef> {
        EdgeRef::of(body, self.built.body_before(step, body)?, edge)
    }

    /// The design in every variant of its table, each built on its own. The design stays as it is.
    pub fn variants(&mut self) -> Result<Vec<(String, Built)>> {
        let names: Vec<String> = self.design.variants.names().map(Into::into).collect();
        let mut all = Vec::new();
        for name in names {
            let mut design = self.design.clone();
            design.variants.choose(Some(&name))?;
            all.push((name, self.workshop.build(&design)));
        }
        Ok(all)
    }

    /// Puts a body from outside into the design as a step, and gives the number of the step. `names` are the names of its
    /// faces, when it has some; otherwise they are called after their numbers.
    pub fn give(
        &mut self,
        step: &str,
        name: &str,
        shapes: &Shapes,
        body: &Body,
        names: Option<Vec<Origins>>,
    ) -> Result<u32> {
        if body.mesh.triangles.is_empty() || name.trim().is_empty() {
            return Err(Error::argument("a body from outside needs a name and faces"));
        }
        if body.solid {
            body.mesh.check().map_err(|what| Error::refused(format!("{name} is no closed solid: {what}")))?;
        }
        let topology = body::topology(shapes, body)?;
        let mut design = self.design.clone();
        let id = design.add(NewStep::new("given", step))?;
        let count = topology.faces.len();
        let names = names.unwrap_or_else(|| (1..=count).map(|i| vec![format!("face {i} of {count}")]).collect());
        if names.len() != count {
            return Err(Error::argument(format!("{name} has {count} faces, and there are names for {}", names.len())));
        }
        let own =
            |origins: Origins| origins.into_iter().map(|name| format!("#{id}.{}", name.replace('#', "§"))).collect();
        let names = names.into_iter().map(own).collect();
        let named = crate::Named { body: body.clone(), topology, names, grown: Vec::new() };
        let bodies: Vec<(String, Arc<Shown>)> = vec![(name.into(), Arc::new(named.shown(shapes)?))];
        let changes = crate::changes::all_new(&bodies);
        let made = Arc::new(Made { bodies, changes, ..Made::default() });
        design.kept.insert(id, Arc::new(Kept { key: String::new(), made }));
        self.accept("Body from outside", design);
        self.build();
        if let Some(error) = self.built.outcome(id)?.error.clone() {
            self.undo();
            self.future.pop();
            return Err(error);
        }
        Ok(id)
    }

    /// Links parts of another design: a step `linked` with its settings, except for `version` and `checksum`, which are
    /// those of the file as it is now. Gives the number of the step.
    pub fn link(&mut self, step: NewStep) -> Result<u32> {
        let mut design = self.design.clone();
        let id = design.add(step)?;
        self.taken(&mut design, id)?;
        self.accept("Link", design);
        self.build();
        Ok(id)
    }

    /// Takes the version of a linked design that is in its file now. When something goes wrong with it, nothing changes.
    /// What stands on the bodies of the link is built again; whether all of it still finds its faces says
    /// [`built`](Document::built).
    pub fn update(&mut self, step: u32) -> Result<()> {
        let mut design = self.design.clone();
        self.taken(&mut design, step)?;
        self.accept("Update link", design);
        self.build();
        Ok(())
    }

    /// Writes the version and the checksum of the file into a link, and makes sure that it can be built.
    fn taken(&mut self, design: &mut Design, id: u32) -> Result<()> {
        let step = design.step(id)?;
        if step.operation != "linked" {
            return Err(Error::argument(format!("the step {} is no link", step.name)));
        }
        let Some(Entry::Written(file)) = step.settings.get("file") else {
            return Err(Error::argument("a link needs the path of a file"));
        };
        let path = path_of(&design.path, file)?;
        let bytes = read(&*self.workshop.files, &path)?;
        let own = if design.path.is_empty() { format!("'{}'", design.name) } else { design.path.clone() };
        no_circle(&*self.workshop.files, &mut vec![own], &path, &mut BTreeSet::new())?;
        let there = store::read(&bytes).map_err(|error| Error { text: format!("{path}: {}", error.text), ..error })?;
        design.set(id, "version", there.version)?;
        design.set(id, "checksum", checksum(&bytes))?;
        design.kept.remove(&id);
        let built = self.workshop.build(design);
        match &built.outcome(id)?.error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }

    /// How the files of all links stand to what the design has of them. Nothing is taken.
    pub fn links(&self) -> Vec<(u32, Look)> {
        let links = self.design.steps().iter().filter(|step| step.operation == "linked");
        let look = |step: u32| look(&*self.workshop.files, &self.design, step).unwrap_or_else(Look::Wrong);
        links.map(|step| (step.id, look(step.id))).collect()
    }

    /// Forgets the file of a link: its bodies stay as they are, as bodies from outside, with all names of their faces.
    pub fn unlink(&mut self, step: u32) -> Result<()> {
        self.edit("Unlink", |design| {
            let place = design.place(step)?;
            let own = &design.steps[place];
            if own.operation != "linked" {
                return Err(Error::argument(format!("the step {} is no link", own.name)));
            }
            if !design.kept.contains_key(&step) {
                return Err(Error::refused(format!("the step {} has no bodies to keep", own.name)));
            }
            design.steps[place].operation = "given".into();
            design.steps[place].settings.clear();
            Ok(())
        })
    }

    /// The file of the design. Its version counts up when something was changed since it was stored last.
    pub fn store(&mut self) -> Result<Vec<u8>> {
        let file = write(&self.design)?;
        if self.stored.as_ref() == Some(&checksum(&file)) {
            return Ok(file);
        }
        self.design.version += 1;
        let file = write(&self.design)?;
        self.stored = Some(checksum(&file));
        Ok(file)
    }

    /// Says at which path the file of the design lies, so that its links count from there. Refused when one of them leads
    /// back to this path.
    pub fn lies_at(&mut self, path: &str) -> Result<()> {
        let path = path_of("", path)?;
        let mut seen = BTreeSet::new();
        for step in self.design.steps().iter().filter(|step| step.operation == "linked") {
            if let Some(Entry::Written(file)) = step.settings.get("file") {
                no_circle(&*self.workshop.files, &mut vec![path.clone()], &path_of(&path, file)?, &mut seen)?;
            }
        }
        self.design.path = path;
        self.build();
        Ok(())
    }

    /// How many steps were really built since the beginning: all others were there already.
    pub fn worked(&self) -> usize {
        self.workshop.worked
    }
}
