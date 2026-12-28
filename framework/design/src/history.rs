// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The history of the design: everything that was made, in order, and how to take it back.

use crate::{BodyId, ComponentId, FeatureId, FeatureNode, Health, OccurrenceId, Session, Thing};
use body::Body;
use num::{Error, Result};
use std::rc::Rc;

/// A group of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GroupId(pub u32);

/// Neighbours in the history that are shown as one.
#[derive(Clone, Debug)]
pub struct Group {
    /// Empty until somebody names it.
    pub name: String,
    /// Shown as one mark instead of one for each entry.
    pub collapsed: bool,
}

/// One place in the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What was made here.
    pub thing: Thing,
    /// The group that it is in.
    pub group: Option<GroupId>,
}

/// What a step did to one body: its shape and version before and after. Nothing stands for a body that is not there.
#[derive(Clone, Debug)]
pub(crate) struct Change {
    body: BodyId,
    before: Option<(Rc<Body>, u32)>,
    after: Option<(Rc<Body>, u32)>,
}

impl Session {
    /// All that was made and not deleted, in order. `Session::marker` says how much of it is done.
    pub fn history(&self) -> &[Entry] {
        &self.history
    }

    /// The place of a thing in the history. Components, bodies and what belongs to an origin have none.
    pub fn entry(&self, thing: Thing) -> Option<&Entry> {
        self.history.iter().find(|entry| entry.thing == thing)
    }

    /// Whether there is a history. Bodies then come from its steps. Otherwise the design is direct: the bodies are only
    /// what they are now, and can be put in without a step.
    pub fn is_parametric(&self) -> bool {
        self.parametric
    }

    /// Starts or stops keeping a history. When it stops, all that was made stays as it is now, but the steps are gone.
    /// Refused while something comes after the marker: it would be lost. When it starts, what is there already has no
    /// entry.
    pub fn set_parametric(&mut self, parametric: bool) -> Result<()> {
        if self.parametric == parametric {
            return Ok(());
        }
        if self.marker < self.history.len() {
            return Err(Error::refused("the history can only be thrown away when all of it is done"));
        }
        self.close_step();
        self.parametric = parametric;
        if !parametric {
            self.history.clear();
            self.marker = 0;
            self.moved.clear();
            self.snapshots.iter_mut().for_each(|snapshot| snapshot.alive = false);
            (0..self.features.len() as u32).for_each(|id| self.forget_step(FeatureId(id)));
        }
        Ok(())
    }

    /// The step has done its work, and nothing will ask for it again.
    fn forget_step(&mut self, id: FeatureId) {
        self.put(Thing::Feature(id), false);
        self.features[id.0 as usize].changes = Vec::new();
    }

    /// Writes it behind what is done, and closes the step before. Between two entries of one group it joins them.
    pub(crate) fn enter_history(&mut self, thing: Thing) {
        self.close_step();
        if !self.parametric {
            return;
        }
        let (done, later) = self.history.split_at(self.marker);
        let group = |entry: Option<&Entry>| entry.and_then(|entry| entry.group);
        let group = group(done.last()).filter(|own| group(later.first()) == Some(*own));
        self.history.insert(self.marker, Entry { thing, group });
        self.marker += 1;
    }

    pub(crate) fn leave_history(&mut self, thing: Thing) {
        if let Some(place) = self.history.iter().position(|entry| entry.thing == thing) {
            self.history.remove(place);
            self.marker -= usize::from(place < self.marker);
        }
    }

    /// Takes out what was deleted, but not what can come back: with its component, or because it is only further on.
    pub(crate) fn leave_history_if_gone(&mut self) {
        let (done, later) = self.history.split_at(self.marker);
        let around = |thing: Thing| &self.components[self.home(thing).0 as usize];
        let waits = |entry: &&Entry| !around(entry.thing).alive && !around(entry.thing).lost;
        let done: Vec<Entry> = done.iter().filter(|e| self.is_alive(e.thing) || waits(e)).copied().collect();
        let comes = |id: &OccurrenceId| {
            let thing = Thing::Occurrence(*id);
            !around(thing).lost
                && (around(thing).occurrences.contains(id) || later.iter().any(|entry| entry.thing == thing))
        };
        let stays = |entry: &&Entry| match entry.thing {
            Thing::Joint(id) => self.joints[id.0 as usize].paths.iter().flatten().all(comes),
            thing => !around(thing).lost,
        };
        let later: Vec<Entry> = later.iter().filter(stays).copied().collect();
        self.marker = done.len();
        self.history = [done, later].concat();
    }

    /// Puts the entries from `first` to `last` into a group. An entry can be in one group only.
    pub fn add_group(&mut self, first: usize, last: usize) -> Result<GroupId> {
        let id = GroupId(self.groups.len() as u32);
        match self.history.get_mut(first..last.saturating_add(1)) {
            Some(entries) if !entries.is_empty() && entries.iter().all(|entry| entry.group.is_none()) => {
                entries.iter_mut().for_each(|entry| entry.group = Some(id));
            }
            _ => return Err(Error::refused("these entries of the history cannot be grouped")),
        }
        self.groups.push(Group { name: String::new(), collapsed: false });
        Ok(id)
    }

    /// All groups that still hold something.
    pub fn groups(&self) -> Vec<GroupId> {
        let used = |id: &GroupId| self.history.iter().any(|entry| entry.group == Some(*id));
        (0..self.groups.len() as u32).map(GroupId).filter(used).collect()
    }

    /// A group, also one that holds nothing any more.
    pub fn group(&self, id: GroupId) -> Result<&Group> {
        self.groups.get(id.0 as usize).ok_or_else(|| Error::broken("there is no such group"))
    }

    /// The same to name or to collapse it.
    pub fn group_mut(&mut self, id: GroupId) -> Result<&mut Group> {
        self.groups.get_mut(id.0 as usize).ok_or_else(|| Error::broken("there is no such group"))
    }

    /// Writes a step into the history and lets `change` do its work. When that fails, nothing of it stays, and the next
    /// step of its kind gets its number: after a `Combine4` that failed comes another `Combine4`. A step that was kept
    /// and deleted later does not give its number back. A direct design keeps only what the step has done: the step
    /// itself is deleted at its end.
    pub fn step(
        &mut self,
        component: ComponentId,
        word: &str,
        change: impl FnOnce(&mut Session, FeatureId) -> Result<()>,
    ) -> Result<FeatureId> {
        let count = self.component(component)?.counts.get(word).copied().unwrap_or(0);
        let lost_faces = self.lost_faces;
        let id = self.add_feature(component, word)?;
        if let Err(error) = change(self, id) {
            self.undo(id)?;
            self.lost_faces = lost_faces;
            self.component_mut(component)?.counts.insert(word.to_string(), count);
            return Err(error);
        }
        self.close_step();
        Ok(id)
    }

    /// Writes a step into the history, called `Extrude1`, `Extrude2`, ... Until something else is added, all changes of
    /// bodies belong to it. `step` also cleans up after an error. What was moved by hand goes back first, see `undo_moves`.
    pub fn add_feature(&mut self, component: ComponentId, word: &str) -> Result<FeatureId> {
        self.component(component)?;
        self.undo_moves()?;
        let id = FeatureId(self.features.len() as u32);
        let mut name = self.next_name(component, word)?;
        while self.component(component)?.features.iter().any(|f| self.feature(*f).is_ok_and(|f| f.name == name)) {
            name = self.next_name(component, word)?;
        }
        self.component_mut(component)?.features.push(id);
        self.features.push(FeatureNode {
            component,
            word: word.to_string(),
            name,
            bodies: Vec::new(),
            health: Health::Healthy,
            message: String::new(),
            suppressed: false,
            alive: true,
            changes: Vec::new(),
        });
        self.enter_history(Thing::Feature(id));
        self.open = Some(id);
        Ok(id)
    }

    /// Goes on with a step that is in the history already: a base feature that gets one more body. Refused while the
    /// step is suppressed.
    pub fn reopen_step(&mut self, id: FeatureId) -> Result<()> {
        let feature = self.feature(id)?;
        if feature.suppressed {
            return Err(Error::refused(format!("{} is suppressed", feature.name)));
        }
        self.open = Some(id);
        Ok(())
    }

    /// The changes of bodies after this belong to no step.
    pub fn close_step(&mut self) {
        if let Some(id) = self.open.take()
            && !self.parametric
        {
            self.forget_step(id);
        }
    }

    /// The bodies of a step that are still there. A suppressed step has none.
    pub fn feature_bodies(&self, id: FeatureId) -> Result<Vec<BodyId>> {
        let feature = self.feature(id)?;
        let bodies = feature.bodies.iter().copied().filter(|body| !feature.suppressed && self.body(*body).is_ok());
        Ok(bodies.collect())
    }

    /// Takes back what a step has done, or does it again. It keeps its place in the history. When its bodies were
    /// changed after it, the later steps would have to be worked out again, and nothing happens.
    pub fn suppress(&mut self, id: FeatureId, suppressed: bool) -> Result<()> {
        let feature = self.feature(id)?;
        if feature.suppressed == suppressed {
            return Ok(());
        }
        if suppressed && let Some(body) = self.changed_after(id).first() {
            let (name, body) = (&feature.name, self.body_name(*body));
            return Err(Error::missing(
                &format!("working out again what comes after {name}, which changed {body}"),
                "design",
            ));
        }
        self.close_step();
        if suppressed {
            self.take_shapes_back(id);
        } else {
            self.bring_shapes_back(id)?;
        }
        self.features[id.0 as usize].suppressed = suppressed;
        Ok(())
    }

    /// The bodies of a step that are not as it has left them.
    fn changed_after(&self, id: FeatureId) -> Vec<BodyId> {
        let changes = self.features[id.0 as usize].changes.iter();
        changes.filter(|c| version(&self.shape_now(c.body)) != version(&c.after)).map(|c| c.body).collect()
    }

    /// The steps of one kind in a component, in order.
    pub fn features_of(&self, component: ComponentId, word: &str) -> Result<Vec<FeatureId>> {
        let features = self.component(component)?.features.iter().copied();
        Ok(features.filter(|id| self.feature(*id).is_ok_and(|f| f.word == word)).collect())
    }

    /// Keeps how a body was before the open step changed it, and how it is now.
    pub(crate) fn note_change(&mut self, body: BodyId, before: Option<(Rc<Body>, u32)>) {
        let after = self.shape_now(body);
        let Some(FeatureId(step)) = self.open else { return };
        let changes = &mut self.features[step as usize].changes;
        match changes.iter_mut().find(|change| change.body == body) {
            Some(change) => change.after = after,
            None => changes.push(Change { body, before, after }),
        }
    }

    /// Puts the bodies back to how they were before a step, which is the last one that has changed them. What was changed
    /// later without a step goes with this one.
    pub(crate) fn take_shapes_back(&mut self, id: FeatureId) {
        for number in 0..self.features[id.0 as usize].changes.len() {
            let Change { body, before, .. } = self.features[id.0 as usize].changes[number].clone();
            self.features[id.0 as usize].changes[number].after = self.shape_now(body);
            self.put_back(body, before);
        }
    }

    /// Gives the bodies the shapes again that they had after a step. They must be as the step has found them then.
    pub(crate) fn bring_shapes_back(&mut self, id: FeatureId) -> Result<()> {
        let feature = &self.features[id.0 as usize];
        let changed = |change: &&Change| version(&self.shape_now(change.body)) != version(&change.before);
        if let Some(change) = feature.changes.iter().find(changed) {
            let (name, body) = (&feature.name, self.body_name(change.body));
            return Err(Error::missing(
                &format!("working out {name} again, before which {body} was changed"),
                "design",
            ));
        }
        feature.changes.clone().into_iter().for_each(|change| self.put_back(change.body, change.after));
        Ok(())
    }

    /// Takes a step back and out of the history. `Missing` when something changed the same bodies later: the later steps
    /// would have to be worked out again.
    pub(crate) fn undo(&mut self, id: FeatureId) -> Result<()> {
        let feature = self.feature(id)?;
        if !feature.suppressed {
            let late: Vec<&str> = self.changed_after(id).into_iter().map(|body| self.body_name(body)).collect();
            if !late.is_empty() {
                let (name, late) = (&feature.name, late.join(", "));
                return Err(Error::missing(&format!("deleting {name}, after which {late} was changed"), "design"));
            }
            feature.changes.clone().into_iter().for_each(|change| self.put_back(change.body, change.before));
        }
        self.close_step();
        self.put(Thing::Feature(id), false);
        self.leave_history(Thing::Feature(id));
        Ok(())
    }

    /// The step that goes with a body when it is deleted: the one that made it, if it did nothing else and nothing has
    /// changed the body since. Later steps that only used the body, as a split uses its surface, keep what they did.
    ///
    /// The logs of Fusion show it: in five builds that split plates along two or three surfaces and then delete these,
    /// the history has one step fewer for each than it would have with the extrusions of the surfaces,
    /// and in two builds without a split none. What Fusion does with the step of a body that is not all of its work, or
    /// that was changed later, nobody has counted. Here the step stays then, and the report says so.
    pub(crate) fn goes_with(&mut self, body: BodyId) -> Option<FeatureId> {
        let made = |feature: &FeatureNode| {
            !feature.suppressed && feature.changes.iter().any(|change| change.body == body && change.before.is_none())
        };
        let step = (0..self.features.len() as u32).rev().map(FeatureId).find(|id| self.feature(*id).is_ok_and(made))?;
        if self.features[step.0 as usize].changes.len() == 1 && self.changed_after(step).is_empty() {
            return Some(step);
        }
        let (body, step) = (self.body_name(body), &self.features[step.0 as usize].name);
        let rule = format!("{step}, which made '{body}', stays when this body is deleted");
        self.report.assume(rule);
        None
    }

    /// Also of a body that is gone.
    fn body_name(&self, id: BodyId) -> &str {
        &self.bodies[id.0 as usize].name
    }
}

fn version(state: &Option<(Rc<Body>, u32)>) -> Option<u32> {
    state.as_ref().map(|(_, version)| *version)
}
