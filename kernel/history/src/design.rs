// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A design: parameters, a list of steps with their settings, groups and variants. It holds only what somebody has written;
//! what comes out of it is worked out by a [`Workshop`](crate::Workshop).

use crate::formula::{Name, is_word, renamed};
use crate::{Entry, Kept, Kind, Library, Table, Varied};
use num::{Error, Result};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A design as it was written down.
#[derive(Clone, Debug, Default)]
pub struct Design {
    /// What the design is called.
    pub name: String,
    /// Where its file lies, from the folder of the [`Workshop`](crate::Workshop): links in it count from there. Empty while
    /// it has no file. It does not stand in the file.
    pub path: String,
    /// Counts the versions that were stored: [`Document::store`](crate::Document::store) raises it when something changed.
    pub version: u32,
    /// Values that formulas can use, in the order in which a person sees them.
    pub parameters: Vec<Parameter>,
    pub(crate) steps: Vec<Step>,
    pub(crate) groups: Vec<Group>,
    /// How many steps from the beginning are built. `None`: all, also those that are added later.
    pub(crate) end: Option<usize>,
    /// The table of variants.
    pub variants: Table,
    /// The number for the next step or group. Numbers are never used again.
    pub(crate) next: u32,
    /// The last results of steps that files keep: own steps, links and bodies from outside.
    pub(crate) kept: BTreeMap<u32, Arc<Kept>>,
}

/// A value with a name.
#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    /// By this name formulas know it.
    pub name: String,
    /// A number with its unit, or a formula of other parameters: `2 * wall + 1 mm`.
    pub formula: String,
    /// What it is for.
    pub about: String,
}

/// A step of a design.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// Its own for ever; names of faces speak of it.
    pub id: u32,
    /// What a person calls it. No two steps have the same name.
    pub name: String,
    /// The key of its [`Operation`](crate::Operation).
    pub operation: String,
    /// What was written into its settings. What is not here has its default.
    pub settings: BTreeMap<String, Entry>,
    /// A step that is off does nothing, and neither do those that need what it makes.
    pub is_on: bool,
    /// A formula: the step is off when it gives 0. Empty: it counts always.
    pub only_if: String,
    /// The number of its group.
    pub group: Option<u32>,
}

/// Steps that follow each other and are moved, switched and shown together.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Its own among all steps and groups.
    pub id: u32,
    /// What a person calls it.
    pub name: String,
}

/// A step before it is put into a design.
#[derive(Clone, Debug, PartialEq)]
pub struct NewStep {
    name: String,
    operation: String,
    settings: BTreeMap<String, Entry>,
}

impl NewStep {
    /// A step of this kind with nothing written into its settings.
    pub fn new(operation: &str, name: &str) -> NewStep {
        NewStep { name: name.into(), operation: operation.into(), settings: BTreeMap::new() }
    }

    /// The same with something written into a setting.
    pub fn with(mut self, setting: &str, entry: impl Into<Entry>) -> NewStep {
        self.settings.insert(setting.into(), entry.into());
        self
    }
}

impl Design {
    /// A design without steps.
    pub fn new(name: &str) -> Design {
        Design { name: name.into(), next: 1, ..Design::default() }
    }

    /// The steps in their order, also those that are off or behind the end.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The groups.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// The step with this number.
    pub fn step(&self, id: u32) -> Result<&Step> {
        Ok(&self.steps[self.place(id)?])
    }

    /// The number of the step with this name.
    pub fn find(&self, name: &str) -> Result<u32> {
        let found = self.steps.iter().find(|step| step.name == name);
        found.map(|step| step.id).ok_or_else(|| Error::name(format!("there is no step {name}")))
    }

    /// The place of a step in the list, from 0.
    pub fn place(&self, id: u32) -> Result<usize> {
        let place = self.steps.iter().position(|step| step.id == id);
        place.ok_or_else(|| Error::name(format!("there is no step with the number {id}")))
    }

    /// What a step calls a face that it makes, for [`FaceRef::named`](crate::FaceRef::named): the role as the page of the
    /// step says it, such as "top" or "side 2".
    pub fn face(&self, step: &str, role: &str) -> Result<String> {
        Ok(format!("#{}.{role}", self.find(step)?))
    }

    /// Puts a step at the end, or where the list ends for now, and gives its number.
    pub fn add(&mut self, step: NewStep) -> Result<u32> {
        self.insert(self.end.unwrap_or(self.steps.len()), step)
    }

    /// Puts a step at a place in the list, from 0. Between two steps of one group it belongs to the group.
    pub fn insert(&mut self, place: usize, step: NewStep) -> Result<u32> {
        if place > self.steps.len() {
            return Err(Error::argument(format!("there are only {} steps", self.steps.len())));
        }
        self.check_step_name(&step.name, None)?;
        let id = self.number();
        let around = place.checked_sub(1).and_then(|before| self.steps[before].group);
        let group = around.filter(|group| self.steps.get(place).is_some_and(|next| next.group == Some(*group)));
        let NewStep { name, operation, settings } = step;
        let step = Step { id, name, operation, settings, is_on: true, only_if: String::new(), group };
        self.steps.insert(place, step);
        if let Some(end) = &mut self.end
            && place <= *end
        {
            *end += 1;
        }
        Ok(id)
    }

    /// Writes something into a setting.
    pub fn set(&mut self, step: u32, setting: &str, entry: impl Into<Entry>) -> Result<()> {
        let place = self.place(step)?;
        self.steps[place].settings.insert(setting.into(), entry.into());
        Ok(())
    }

    /// Changes what stands in a setting, such as one line of a table. Refused when nothing stands there.
    pub fn change(&mut self, step: u32, setting: &str, change: impl FnOnce(&mut Entry) -> Result<()>) -> Result<()> {
        let place = self.place(step)?;
        let entry = self.steps[place].settings.get_mut(setting);
        change(entry.ok_or_else(|| Error::name(format!("nothing is written into {setting}")))?)
    }

    /// Takes a step out. Those that need it say so when the design is built; [`Document`](crate::Document) asks before.
    pub fn remove(&mut self, step: u32) -> Result<()> {
        let place = self.place(step)?;
        self.steps.remove(place);
        self.kept.remove(&step);
        self.variants.forget_step(step);
        if let Some(end) = &mut self.end
            && place < *end
        {
            *end -= 1;
        }
        self.drop_empty_groups();
        Ok(())
    }

    /// Puts a step at another place, counted without the step itself: 0 makes it the first one. It leaves its group, and
    /// joins the one into whose middle it comes.
    pub fn move_step(&mut self, step: u32, place: usize) -> Result<()> {
        let from = self.place(step)?;
        if place >= self.steps.len() {
            return Err(Error::argument(format!("there are only {} steps", self.steps.len())));
        }
        let mut moved = self.steps.remove(from);
        let before = place.checked_sub(1).and_then(|before| self.steps[before].group);
        moved.group = before.filter(|group| self.steps.get(place).is_some_and(|next| next.group == Some(*group)));
        self.steps.insert(place, moved);
        self.drop_empty_groups();
        Ok(())
    }

    /// Switches a step on or off.
    pub fn switch(&mut self, step: u32, is_on: bool) -> Result<()> {
        let place = self.place(step)?;
        self.steps[place].is_on = is_on;
        Ok(())
    }

    /// Gives a step a formula that switches it: it is off when the formula gives 0. The empty text takes it away.
    pub fn only_if(&mut self, step: u32, formula: &str) -> Result<()> {
        let place = self.place(step)?;
        self.steps[place].only_if = formula.into();
        Ok(())
    }

    /// Ends the design behind so many steps for now: the others wait. `None` builds all of them.
    pub fn roll_to(&mut self, end: Option<usize>) -> Result<()> {
        if end.is_some_and(|end| end > self.steps.len()) {
            return Err(Error::argument(format!("there are only {} steps", self.steps.len())));
        }
        self.end = end.filter(|end| *end < self.steps.len());
        Ok(())
    }

    /// Behind how many steps the design ends for now.
    pub fn end(&self) -> usize {
        self.end.unwrap_or(self.steps.len())
    }

    /// Makes a group of steps that follow each other, and gives its number. Refused when one of them is in a group.
    pub fn group(&mut self, name: &str, steps: &[u32]) -> Result<u32> {
        let mut places = steps.iter().map(|step| self.place(*step)).collect::<Result<Vec<_>>>()?;
        places.sort_unstable();
        places.dedup();
        if places.is_empty() || places.windows(2).any(|two| two[1] != two[0] + 1) {
            return Err(Error::argument("a group is made of steps that follow each other"));
        }
        if let Some(place) = places.iter().find(|place| self.steps[**place].group.is_some()) {
            return Err(Error::argument(format!("the step {} is in a group already", self.steps[*place].name)));
        }
        let id = self.number();
        self.groups.push(Group { id, name: name.into() });
        places.into_iter().for_each(|place| self.steps[place].group = Some(id));
        Ok(id)
    }

    /// Takes a group apart. Its steps stay.
    pub fn ungroup(&mut self, group: u32) -> Result<()> {
        self.members(group)?;
        self.steps.iter_mut().filter(|step| step.group == Some(group)).for_each(|step| step.group = None);
        self.drop_empty_groups();
        Ok(())
    }

    /// The steps of a group in their order.
    pub fn members(&self, group: u32) -> Result<Vec<u32>> {
        let all: Vec<u32> = self.steps.iter().filter(|step| step.group == Some(group)).map(|step| step.id).collect();
        if all.is_empty() { Err(Error::name(format!("there is no group with the number {group}"))) } else { Ok(all) }
    }

    /// Switches all steps of a group.
    pub fn switch_group(&mut self, group: u32, is_on: bool) -> Result<()> {
        self.members(group)?.into_iter().try_for_each(|step| self.switch(step, is_on))
    }

    /// Puts a whole group at another place, counted without its own steps. Refused inside of another group.
    pub fn move_group(&mut self, group: u32, place: usize) -> Result<()> {
        let count = self.members(group)?.len();
        let (own, mut others): (Vec<Step>, Vec<Step>) =
            self.steps.iter().cloned().partition(|step| step.group == Some(group));
        if place > others.len() {
            return Err(Error::argument(format!("there are only {} steps beside these {count}", others.len())));
        }
        let before = place.checked_sub(1).and_then(|before| others[before].group);
        if before.is_some() && others.get(place).is_some_and(|next| next.group == before) {
            return Err(Error::argument("this place is inside of another group"));
        }
        others.splice(place..place, own);
        self.steps = others;
        Ok(())
    }

    /// Adds a parameter. Its name has only letters, digits and `_`, and no digit at the beginning, and is no unit or word of
    /// the formulas.
    pub fn parameter(&mut self, name: &str, formula: &str, about: &str) -> Result<()> {
        self.check_parameter_name(name)?;
        self.parameters.push(Parameter { name: name.into(), formula: formula.into(), about: about.into() });
        Ok(())
    }

    /// Writes another formula into a parameter.
    pub fn set_parameter(&mut self, name: &str, formula: &str) -> Result<()> {
        let parameter = self.parameters.iter_mut().find(|parameter| parameter.name == name);
        let parameter = parameter.ok_or_else(|| Error::name(format!("there is no parameter {name}")))?;
        parameter.formula = formula.into();
        Ok(())
    }

    /// Takes a parameter out. Refused while a formula uses it: the error names where.
    pub fn remove_parameter(&mut self, library: &Library, name: &str) -> Result<()> {
        if !self.parameters.iter().any(|parameter| parameter.name == name) {
            return Err(Error::name(format!("there is no parameter {name}")));
        }
        let mut users = Vec::new();
        self.each_formula(library, &mut |place, text| {
            if crate::formula::names(text)
                .is_ok_and(|names| names.iter().any(|one| one.step.is_none() && one.name == name))
            {
                users.push(place.to_string());
            }
            Ok(())
        })?;
        if !users.is_empty() {
            return Err(Error::refused(format!("{name} is used by {}", users.join(", "))));
        }
        self.parameters.retain(|parameter| parameter.name != name);
        self.variants.forget_parameter(name);
        Ok(())
    }

    /// Gives a parameter another name, in all formulas, too.
    pub fn rename_parameter(&mut self, library: &Library, old: &str, new: &str) -> Result<()> {
        if !self.parameters.iter().any(|parameter| parameter.name == old) {
            return Err(Error::name(format!("there is no parameter {old}")));
        }
        self.check_parameter_name(new)?;
        let change =
            |name: &Name| (name.step.is_none() && name.name == old).then(|| Name { step: None, name: new.into() });
        self.each_formula(library, &mut |_, text| {
            *text = renamed(text, &change)?;
            Ok(())
        })?;
        self.parameters.iter_mut().filter(|one| one.name == old).for_each(|one| one.name = new.into());
        self.variants.rename_parameter(old, new);
        Ok(())
    }

    /// Gives a step another name, in all formulas, too.
    pub fn rename_step(&mut self, library: &Library, step: u32, new: &str) -> Result<()> {
        let place = self.place(step)?;
        self.check_step_name(new, Some(step))?;
        let old = self.steps[place].name.clone();
        let change = |name: &Name| {
            (name.step.as_ref() == Some(&old)).then(|| Name { step: Some(new.into()), name: name.name.clone() })
        };
        self.each_formula(library, &mut |_, text| {
            *text = renamed(text, &change)?;
            Ok(())
        })?;
        self.steps[place].name = new.into();
        Ok(())
    }

    /// Gives a body or sketch another name, wherever a step makes it, asks for it or has chosen a face of it. Refused when
    /// something has the new name already, and for what a link brings: there the prefix of the link says the name.
    pub fn rename_body(&mut self, library: &Library, old: &str, new: &str) -> Result<()> {
        let mut found = false;
        let mut taken = new.trim().is_empty();
        let mut steps = self.steps.clone();
        for step in &mut steps {
            let operation = library.find(&step.operation)?;
            for setting in &operation.settings {
                if let (Kind::New, None) = (&setting.kind, step.settings.get(&setting.key))
                    && let Some(entry) = &setting.default
                {
                    step.settings.insert(setting.key.clone(), entry.clone());
                }
            }
            for (key, entry) in &mut step.settings {
                let kind = operation.setting(key).map(|setting| &setting.kind);
                let mut one = |name: &mut String| {
                    taken |= name == new;
                    if name == old {
                        found = true;
                        *name = new.into();
                    }
                };
                match (entry, kind) {
                    (Entry::Written(name), Some(Kind::New | Kind::Body(_) | Kind::Bodies(_) | Kind::Sketches)) => {
                        one(name)
                    }
                    (Entry::Names(_), Some(Kind::Elsewhere)) => {}
                    (Entry::Names(names), _) => names.iter_mut().for_each(one),
                    (Entry::Faces(faces), _) => faces.iter_mut().for_each(|face| one(&mut face.body)),
                    (Entry::Edges(edges), _) => edges.iter_mut().for_each(|edge| one(&mut edge.body)),
                    _ => {}
                }
            }
        }
        // Bodies from outside have their names in what the design keeps
        let mut kept = self.kept.clone();
        for step in &steps {
            let Some(own) = kept.get_mut(&step.id).filter(|_| step.operation == "given" || step.operation == "linked")
            else {
                continue;
            };
            taken |= own.made.has(new);
            if own.made.has(old) {
                if step.operation == "linked" {
                    let why = format!("{old} has its name from the link '{}': change the prefix there", step.name);
                    return Err(Error::refused(why));
                }
                found = true;
                *own = Arc::new(Kept { key: own.key.clone(), made: Arc::new(own.made.renamed(old, new)) });
            }
        }
        if taken {
            return Err(Error::argument(format!("the name {new} is taken or empty")));
        }
        if !found {
            return Err(Error::name(format!("no step speaks of {old}")));
        }
        self.steps = steps;
        self.kept = kept;
        Ok(())
    }

    /// Goes through all formulas of the design with a word for their place. Refused when a step is not in the library: then
    /// nobody knows which of its texts are formulas.
    fn each_formula(&mut self, library: &Library, each: &mut dyn FnMut(&str, &mut String) -> Result<()>) -> Result<()> {
        let mut copy = self.clone();
        for parameter in &mut copy.parameters {
            each(&parameter.name, &mut parameter.formula)?;
        }
        for step in &mut copy.steps {
            let operation = library.find(&step.operation)?;
            if !step.only_if.is_empty() {
                each(&step.name, &mut step.only_if)?;
            }
            for (key, entry) in &mut step.settings {
                let place = format!("{}.{key}", step.name);
                match (entry, operation.setting(key).map(|setting| &setting.kind)) {
                    (Entry::Written(text), Some(kind)) if kind.is_formula() => each(&place, text)?,
                    (Entry::Rows(rows), _) => {
                        rows.iter_mut().flat_map(|row| &mut row.cells).try_for_each(|text| each(&place, text))?;
                    }
                    _ => {}
                }
            }
        }
        let steps = &copy.steps;
        let is_formula = |column: &Varied| match column {
            Varied::Setting(id, key) => steps
                .iter()
                .find(|step| step.id == *id)
                .and_then(|step| library.find(&step.operation).ok()?.setting(key))
                .is_some_and(|setting| setting.kind.is_formula()),
            _ => true,
        };
        copy.variants.each_formula(&is_formula, each)?;
        *self = copy;
        Ok(())
    }

    fn check_parameter_name(&self, name: &str) -> Result<()> {
        let words = ["and", "or", "not", "yes", "no", "true", "false", "pi", "π"];
        if !is_word(name) || words.contains(&name) {
            return Err(Error::argument(format!(
                "{name} is no name for a parameter: it has letters, digits and _, begins with no digit, and is no word of the \
                 formulas"
            )));
        }
        if self.parameters.iter().any(|parameter| parameter.name == name) {
            return Err(Error::argument(format!("there is a parameter {name} already")));
        }
        Ok(())
    }

    fn check_step_name(&self, name: &str, own: Option<u32>) -> Result<()> {
        if name.trim().is_empty() || name.contains('\'') {
            return Err(Error::argument("a step needs a name, without a single quote in it"));
        }
        if self.steps.iter().any(|step| step.name == name && Some(step.id) != own) {
            return Err(Error::argument(format!("there is a step {name} already")));
        }
        Ok(())
    }

    fn number(&mut self) -> u32 {
        self.next = self.next.max(1) + 1;
        self.next - 1
    }

    fn drop_empty_groups(&mut self) {
        let steps = &self.steps;
        self.groups.retain(|group| steps.iter().any(|step| step.group == Some(group.id)));
    }
}
