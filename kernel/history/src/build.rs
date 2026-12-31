// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Builds a design: step by step, and only the steps that a change touches.
//!
//! What a step makes depends on its kind, its settings and the bodies and sketches that it asks for, and on nothing else.
//! All this has a checksum, its key. A step whose key was there before is not built again; its result is taken from the
//! store. So a design that was changed a hundred times gives the same bytes as one that is built anew.

use crate::names::readable;
use crate::operation::Doing;
use crate::scope::{Scope, within};
use crate::{Changes, Design, Drawn, Entry, Files, InMemory, Kept, Kind, Library, Made, Named, Operation, Quantity};
use crate::{Shown, Step, Use, Value, Work, linked};
use body::Shapes;
use num::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// So many triangles are kept in results that the last build did not use, to take back a change at once.
const MOST_KEPT: usize = 4_000_000;

/// Builds designs, and remembers what it has built.
pub struct Workshop {
    /// The kinds of steps that it knows.
    pub library: Library,
    /// Where linked designs come from.
    pub files: Box<dyn Files>,
    known: BTreeMap<String, (u64, Arc<Made>)>,
    /// Counts the builds.
    turn: u64,
    /// How many steps were really built, over all builds.
    pub(crate) worked: usize,
}

/// What came out of a step.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The number of the step.
    pub step: u32,
    /// Whether it worked.
    pub state: State,
    /// Why not, for `Old`, `Failed` and `Waits`.
    pub error: Option<Error>,
    /// What a person should know although it worked, such as a newer version of a linked design.
    pub notes: Vec<String>,
    /// What it made. Nothing for a step that failed, waits or is off.
    pub made: Option<Arc<Made>>,
    /// The steps with an old result that this one stands on, itself included.
    pub old: BTreeSet<u32>,
    /// Whether it was built in this build; otherwise the result was there already.
    pub is_fresh: bool,
    /// The step where it began, for `Waits`: it failed or is off.
    pub waits_for: Option<u32>,
    pub(crate) key: String,
}

/// How a step ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// It has a result for the design as it is.
    Built,
    /// It could not be built. Its last result is still there and counts on, marked as old.
    Old,
    /// It could not be built. What it makes or changes is not there.
    Failed,
    /// Something that it needs is not there, because another step failed or is off.
    Waits,
    /// It is switched off.
    Off,
    /// It lies behind the end of the design.
    Behind,
}

/// A design as it was built.
#[derive(Clone, Debug)]
pub struct Built {
    /// One for each step, in their order.
    pub outcomes: Vec<Outcome>,
    /// The parameters with their values, or why they have none.
    pub parameters: Vec<(String, Result<Quantity>)>,
    /// What was there before the first step, and after each.
    states: Vec<Table>,
    values: BTreeMap<(String, String), Quantity>,
    names: BTreeMap<u32, String>,
}

type Table = BTreeMap<String, Slot>;

#[derive(Clone, Debug)]
enum Slot {
    Body(Arc<Shown>, BTreeSet<u32>),
    Sketch(Arc<Drawn>, BTreeSet<u32>),
    /// A step should have made or changed it, and did not.
    Lost {
        step: u32,
        is_missed: bool,
    },
}

impl Workshop {
    /// A workshop that knows these kinds of steps and has no files.
    pub fn new(library: Library) -> Workshop {
        Workshop { library, files: Box::new(InMemory::default()), known: BTreeMap::new(), turn: 0, worked: 0 }
    }

    /// The same with files.
    pub fn with_files(mut self, files: impl Files + 'static) -> Workshop {
        self.files = Box::new(files);
        self
    }

    /// Forgets all results, so that everything is built anew.
    pub fn forget(&mut self) {
        self.known.clear();
    }

    /// Builds a design. What goes wrong stands in the outcome of its step.
    pub fn build(&mut self, design: &Design) -> Built {
        self.turn += 1;
        let built = self.run(design, &mut Vec::new());
        self.tidy();
        built
    }

    /// As `build`, inside of the building of other designs, whose paths are `around`.
    pub(crate) fn run(&mut self, design: &Design, around: &mut Vec<String>) -> Built {
        let names = design.steps().iter().map(|step| (step.id, format!("'{}'", step.name))).collect();
        let mut built = Built {
            outcomes: Vec::new(),
            parameters: Vec::new(),
            states: vec![Table::new()],
            values: BTreeMap::new(),
            names,
        };
        for (place, step) in design.steps().iter().enumerate() {
            let mut table = built.states[place].clone();
            let outcome = if place >= design.end() {
                Outcome::without(step, State::Behind, None)
            } else {
                self.step(design, step, &built, &mut table, around)
            };
            for (name, value) in outcome.made.iter().flat_map(|made| &made.values) {
                built.values.insert((step.name.clone(), name.clone()), *value);
            }
            built.outcomes.push(outcome);
            built.states.push(table);
        }
        let scope = Scope { design, library: &self.library, given: &built.values };
        let one = |parameter: &crate::Parameter| {
            (parameter.name.clone(), scope.parameter(&parameter.name, &mut vec![parameter.name.clone()]))
        };
        built.parameters = design.parameters.iter().map(one).collect();
        built
    }

    fn step(
        &mut self,
        design: &Design,
        step: &Step,
        built: &Built,
        table: &mut Table,
        around: &mut Vec<String>,
    ) -> Outcome {
        let kept = design.kept.get(&step.id).cloned();
        let operation = self.library.find(&step.operation).cloned();
        let scope = Scope { design, library: &self.library, given: &built.values };
        let outcome = match (scope.is_on(step), operation) {
            (Ok(false), operation) => {
                let outcome = Outcome::without(step, State::Off, None);
                // What it would have made is missing for a reason that can be told
                for name in operation.iter().flat_map(|operation| made_by(step, operation, false)) {
                    table.entry(name).or_insert(Slot::Lost { step: step.id, is_missed: false });
                }
                return outcome;
            }
            (Err(error), _) => Outcome::without(step, State::Failed, Some(error)),
            (_, Err(error)) => Outcome::without(step, State::Failed, Some(error)),
            (Ok(true), Ok(operation)) => match self.prepared(design, step, &operation, built, table) {
                Err(outcome) => *outcome,
                Ok((work, key, old)) => {
                    let result = self.made(design, step, &operation, work, &key, kept.as_deref(), around);
                    match result {
                        Err(error) => Outcome { key, ..Outcome::without(step, State::Failed, Some(error)) },
                        Ok((made, is_fresh, notes)) => Outcome {
                            step: step.id,
                            state: State::Built,
                            error: None,
                            notes,
                            made: Some(made),
                            old,
                            is_fresh,
                            waits_for: None,
                            key,
                        },
                    }
                }
            },
        };
        let outcome = match (outcome.state, kept) {
            // Only what was kept on purpose counts on: anything else would be a silent substitute
            (State::Failed, Some(kept)) => {
                Outcome { state: State::Old, made: Some(kept.made.clone()), old: BTreeSet::from([step.id]), ..outcome }
            }
            _ => outcome,
        };
        match self.placed(step, &outcome, table) {
            Ok(()) => outcome,
            Err(error) => {
                self.lose(step, step.id, table);
                Outcome { made: None, ..Outcome::without(step, State::Failed, Some(error)) }
            }
        }
    }

    /// Puts what a step has made into the table, or marks there what is missing now.
    fn placed(&self, step: &Step, outcome: &Outcome, table: &mut Table) -> Result<()> {
        let Some(made) = &outcome.made else {
            self.lose(step, outcome.waits_for.unwrap_or(step.id), table);
            return Ok(());
        };
        let asked =
            self.library.find(&step.operation).map(|operation| made_by(step, operation, true)).unwrap_or_default();
        let fits = |name: &String| match table.get(name) {
            Some(Slot::Body(..)) if made.bodies.iter().any(|(own, _)| own == name) => {
                // Kept results come without their function: what they changed was there, too
                outcome.state == State::Old || asked.contains(name)
            }
            Some(Slot::Body(..) | Slot::Sketch(..)) => false,
            Some(Slot::Lost { .. }) | None => true,
        };
        let new = made.bodies.iter().map(|(name, _)| name).chain(made.sketches.iter().map(|(name, _)| name));
        if let Some(name) = new.clone().find(|name| !fits(name)) {
            return Err(Error::argument(format!("there is a body or sketch {name} already")));
        }
        for name in &made.gone {
            table.remove(name);
        }
        for (name, body) in &made.bodies {
            table.insert(name.clone(), Slot::Body(body.clone(), outcome.old.clone()));
        }
        for (name, sketch) in &made.sketches {
            table.insert(name.clone(), Slot::Sketch(sketch.clone(), outcome.old.clone()));
        }
        Ok(())
    }

    /// What a step should have made or changed is not there: nobody gets the body from before for it.
    /// `cause` is the step where it began.
    fn lose(&self, step: &Step, cause: u32, table: &mut Table) {
        let lost = || Slot::Lost { step: cause, is_missed: true };
        let Ok(operation) = self.library.find(&step.operation) else {
            // Nobody knows what this step does with the bodies that it names, so none of them can be trusted
            for entry in step.settings.values() {
                let names: Vec<&String> = match entry {
                    Entry::Written(name) => vec![name],
                    Entry::Names(names) => names.iter().collect(),
                    _ => Vec::new(),
                };
                for name in names {
                    if let Some(slot) = table.get_mut(name) {
                        *slot = lost();
                    }
                }
            }
            return;
        };
        for name in made_by(step, operation, true) {
            table.insert(name, lost());
        }
        for name in made_by(step, operation, false) {
            table.entry(name).or_insert_with(lost);
        }
    }

    /// The bench for a step, with its key and the old results that it stands on.
    fn prepared(
        &self,
        design: &Design,
        step: &Step,
        operation: &Operation,
        built: &Built,
        table: &Table,
    ) -> std::result::Result<(Work, String, BTreeSet<u32>), Box<Outcome>> {
        let failed = |error: Error| Box::new(Outcome::without(step, State::Failed, Some(error)));
        let scope = Scope { design, library: &self.library, given: &built.values };
        let (mut values, chosen) = scope.settings(step, operation).map_err(failed)?;

        // Which bodies and sketches it asks for, and what for: the strongest use counts
        let mut asked: BTreeMap<String, Option<Use>> = BTreeMap::new();
        for setting in &operation.settings {
            if let Some(Value::Names(names)) = values.get(&setting.key) {
                let way = match setting.kind {
                    Kind::Body(way) | Kind::Bodies(way) => Some(way),
                    Kind::Sketches => None,
                    _ => continue,
                };
                for name in names {
                    if asked
                        .insert(name.clone(), way)
                        .flatten()
                        .is_some_and(|other| way != Some(Use::Read) || other != Use::Read)
                    {
                        return Err(failed(Error::argument(format!("it asks for {name} twice"))));
                    }
                }
            }
        }
        for (_, entry) in &chosen {
            let bodies: Vec<&String> = match entry {
                Entry::Faces(faces) => faces.iter().map(|face| &face.body).collect(),
                Entry::Edges(edges) => edges.iter().map(|edge| &edge.body).collect(),
                _ => Vec::new(),
            };
            for body in bodies {
                asked.entry(body.clone()).or_insert(Some(Use::Read));
            }
        }

        let mut old: BTreeSet<u32> = BTreeSet::new();
        let mut bodies: Vec<(String, Arc<Shown>, Use)> = Vec::new();
        let mut drawn = BTreeMap::new();
        for (name, way) in asked {
            match (table.get(&name), way) {
                (Some(Slot::Lost { step: cause, .. }), _) => {
                    let outcome = Outcome::without(step, State::Waits, Some(built.lost(&name, *cause)));
                    return Err(Box::new(Outcome { waits_for: Some(*cause), ..outcome }));
                }
                (Some(Slot::Body(body, from)), Some(way)) => {
                    old.extend(from.iter().copied());
                    bodies.push((name, body.clone(), way));
                }
                (Some(Slot::Sketch(sketch, from)), None) => {
                    old.extend(from.iter().copied());
                    drawn.insert(name, sketch.clone());
                }
                (None, _) => {
                    let later = design.steps().iter().skip(design.place(step.id).unwrap_or(0) + 1).find(|other| {
                        self.library
                            .find(&other.operation)
                            .is_ok_and(|kind| made_by(other, kind, false).contains(&name))
                    });
                    let error = match later {
                        Some(later) => format!("{name} is made by the step '{}', which comes later", later.name),
                        None => format!("there is no body or sketch {name} here"),
                    };
                    return Err(failed(Error::name(error)));
                }
                (Some(Slot::Body(..)), None) => return Err(failed(Error::argument(format!("{name} is no sketch")))),
                (Some(Slot::Sketch(..)), _) => return Err(failed(Error::argument(format!("{name} is no body")))),
            }
        }

        for (key, entry) in chosen {
            let value = self.found(&entry, built, &bodies);
            values.insert(key.clone(), value.map_err(|error| failed(within(&format!("setting {key}"), error)))?);
        }

        let mut key = io::Sha256::new();
        let mut put = |text: &str| {
            key.update(&(text.len() as u64).to_le_bytes());
            key.update(text.as_bytes());
        };
        put(&format!("{} {} {}", operation.key, operation.version, step.id));
        put(&format!("{values:?}"));
        bodies.iter().for_each(|(name, body, way)| put(&format!("{name} {way:?} {}", body.hash)));
        drawn.iter().for_each(|(name, sketch)| put(&format!("{name} {sketch:?}")));
        let key = key.hex();

        let mut work = Work::new(step.id, values);
        // The body that the step changes comes first: its surfaces stay as they are
        bodies.sort_by_key(|(_, _, way)| *way != Use::Change);
        for (name, body, way) in bodies {
            work.waiting.push((name, body, way));
        }
        work.drawn = drawn;
        Ok((work, key, old))
    }

    /// The numbers of chosen faces and edges in the bodies as they are now.
    fn found(&self, entry: &Entry, built: &Built, bodies: &[(String, Arc<Shown>, Use)]) -> Result<Value> {
        let body = |name: &str| bodies.iter().find(|(own, ..)| own == name).map(|(_, body, _)| &**body);
        let gone = |error: Error, name: &str, was_there: &dyn Fn(&Shown) -> bool| {
            let last = (0..built.outcomes.len())
                .rev()
                .find(|place| matches!(built.states[*place].get(name), Some(Slot::Body(body, _)) if was_there(body)));
            let error = Error { text: readable(&error.text, &built.names), ..error };
            match last {
                Some(place) => {
                    let step = built.name(built.outcomes[place].step);
                    Error { text: format!("{}; it was there before the step {step}", error.text), ..error }
                }
                None => error,
            }
        };
        let none = |name: &str| Error::name(format!("there is no body {name} here"));
        let mut all = Vec::new();
        match entry {
            Entry::Faces(faces) => {
                for face in faces {
                    let numbers = face.find(body(&face.body).ok_or_else(|| none(&face.body))?);
                    let numbers = numbers.map_err(|error| gone(error, &face.body, &|old| face.find(old).is_ok()))?;
                    all.extend(numbers.into_iter().map(|number| (face.body.clone(), number)));
                }
                Ok(Value::Faces(sorted(all)))
            }
            Entry::Edges(edges) => {
                for edge in edges {
                    let numbers = edge.find(body(&edge.body).ok_or_else(|| none(&edge.body))?);
                    let numbers = numbers.map_err(|error| gone(error, &edge.body, &|old| edge.find(old).is_ok()))?;
                    all.extend(numbers.into_iter().map(|number| (edge.body.clone(), number)));
                }
                Ok(Value::Edges(sorted(all)))
            }
            _ => Err(Error::argument("these are neither faces nor edges")),
        }
    }

    #[allow(clippy::too_many_arguments)] // All of it belongs to one step
    fn made(
        &mut self,
        design: &Design,
        step: &Step,
        operation: &Operation,
        mut work: Work,
        key: &str,
        kept: Option<&Kept>,
        around: &mut Vec<String>,
    ) -> Result<(Arc<Made>, bool, Vec<String>)> {
        let make = match &operation.make {
            Doing::Linked => return linked::made(self, design, step.id, &work.values, key, kept, around),
            Doing::Given => {
                let kept = kept.ok_or_else(|| Error::refused("the bodies from outside are missing in the design"))?;
                return Ok((kept.made.clone(), false, Vec::new()));
            }
            Doing::Function(make) => make.clone(),
        };
        if let Some((turn, made)) = self.known.get_mut(key) {
            *turn = self.turn;
            return Ok((made.clone(), false, Vec::new()));
        }
        if let Some(kept) = kept.filter(|kept| kept.key == key) {
            self.known.insert(key.into(), (self.turn, kept.made.clone()));
            return Ok((kept.made.clone(), false, Vec::new()));
        }
        self.worked += 1;
        work.unpack()?;
        make(&mut work)?;
        let made = Arc::new(work.finish()?);
        self.known.insert(key.into(), (self.turn, made.clone()));
        Ok((made, true, Vec::new()))
    }

    /// Lets go of the oldest results when there are too many.
    fn tidy(&mut self) {
        let size =
            |made: &Made| 1000 + made.bodies.iter().map(|(_, body)| body.body.mesh.triangles.len()).sum::<usize>();
        let mut waiting: Vec<(u64, String, usize)> = self
            .known
            .iter()
            .filter(|(_, (turn, _))| *turn < self.turn)
            .map(|(key, (turn, made))| (*turn, key.clone(), size(made)))
            .collect();
        waiting.sort_unstable();
        let mut room = MOST_KEPT;
        for (_, key, size) in waiting.into_iter().rev() {
            if size > room {
                self.known.remove(&key);
            }
            room = room.saturating_sub(size);
        }
    }
}

fn sorted(mut all: Vec<(String, u32)>) -> Vec<(String, u32)> {
    all.sort_unstable();
    all.dedup();
    all
}

/// The names of the bodies and sketches that a step makes, or of those that it changes or uses up, as they are written.
fn made_by(step: &Step, operation: &Operation, changed: bool) -> Vec<String> {
    let mut names = Vec::new();
    for setting in &operation.settings {
        let wanted = match setting.kind {
            Kind::New => !changed,
            Kind::Elsewhere => !changed && setting.key != "values",
            Kind::Body(way) | Kind::Bodies(way) => changed && way != Use::Read,
            _ => false,
        };
        let prefix = match (&setting.kind, step.settings.get("prefix")) {
            (Kind::Elsewhere, Some(Entry::Written(prefix))) => prefix.as_str(),
            _ => "",
        };
        match step.settings.get(&setting.key).or(setting.default.as_ref()) {
            Some(Entry::Written(name)) if wanted && !name.is_empty() => names.push(format!("{prefix}{name}")),
            Some(Entry::Names(all)) if wanted => names.extend(all.iter().map(|name| format!("{prefix}{name}"))),
            _ => {}
        }
    }
    names
}

impl Outcome {
    fn without(step: &Step, state: State, error: Option<Error>) -> Outcome {
        Outcome {
            step: step.id,
            state,
            error,
            notes: Vec::new(),
            made: None,
            old: BTreeSet::new(),
            is_fresh: false,
            waits_for: None,
            key: String::new(),
        }
    }
}

impl Built {
    /// The design without anything in it.
    pub(crate) fn nothing() -> Built {
        Built {
            outcomes: Vec::new(),
            parameters: Vec::new(),
            states: vec![Table::new()],
            values: BTreeMap::new(),
            names: BTreeMap::new(),
        }
    }

    fn name(&self, step: u32) -> String {
        self.names.get(&step).cloned().unwrap_or_else(|| format!("number {step}"))
    }

    /// What became of a step.
    pub fn outcome(&self, step: u32) -> Result<&Outcome> {
        let found = self.outcomes.iter().find(|outcome| outcome.step == step);
        found.ok_or_else(|| Error::name(format!("there is no step with the number {step}")))
    }

    /// Whether every step that is on and before the end has a result for the design as it is.
    pub fn is_whole(&self) -> bool {
        self.outcomes.iter().all(|outcome| matches!(outcome.state, State::Built | State::Off | State::Behind))
    }

    /// The first error of a step, with the name of the step. Nothing when all steps are built.
    pub fn check(&self) -> Result<()> {
        for outcome in &self.outcomes {
            if let Some(error) = &outcome.error {
                return Err(within(&format!("step {}", self.name(outcome.step)), error.clone()));
            }
        }
        Ok(())
    }

    /// The names of all bodies at the end.
    pub fn bodies(&self) -> Vec<&str> {
        let last = self.states.last().into_iter().flatten();
        last.filter(|(_, slot)| matches!(slot, Slot::Body(..))).map(|(name, _)| name.as_str()).collect()
    }

    /// The names of all sketches at the end.
    pub fn sketches(&self) -> Vec<&str> {
        let last = self.states.last().into_iter().flatten();
        last.filter(|(_, slot)| matches!(slot, Slot::Sketch(..))).map(|(name, _)| name.as_str()).collect()
    }

    /// A body at the end of the design. Refused when a step that should have made or changed it did not; the error says
    /// which. Whether it stands on an old result says [`old`](Built::old).
    pub fn body(&self, name: &str) -> Result<&Arc<Shown>> {
        self.body_in(self.states.len() - 1, name)
    }

    /// A body as it was before a step: there faces and edges are chosen for the settings of this step.
    pub fn body_before(&self, step: u32, name: &str) -> Result<&Arc<Shown>> {
        self.body_in(self.place(step)?, name)
    }

    /// A body as it was after a step.
    pub fn body_after(&self, step: u32, name: &str) -> Result<&Arc<Shown>> {
        self.body_in(self.place(step)? + 1, name)
    }

    /// The steps with an old result on which a body at the end stands. None: it fits the design as it is.
    pub fn old(&self, name: &str) -> BTreeSet<u32> {
        match self.states.last().and_then(|table| table.get(name)) {
            Some(Slot::Body(_, old) | Slot::Sketch(_, old)) => old.clone(),
            _ => BTreeSet::new(),
        }
    }

    /// A sketch at the end of the design.
    pub fn sketch(&self, name: &str) -> Result<&Arc<Drawn>> {
        match self.states.last().and_then(|table| table.get(name)) {
            Some(Slot::Sketch(sketch, _)) => Ok(sketch),
            Some(Slot::Lost { step, .. }) => Err(self.lost(name, *step)),
            _ => Err(Error::name(format!("there is no sketch {name}"))),
        }
    }

    /// A value that a step has given, such as the volume of a body.
    pub fn value(&self, step: &str, name: &str) -> Result<Quantity> {
        let value = self.values.get(&(step.to_string(), name.to_string())).copied();
        value.ok_or_else(|| Error::name(format!("the step {step} gives no value {name}")))
    }

    /// Which faces and edges a step made, changed and took away, by number.
    pub fn changes(&self, step: u32) -> Result<&Changes> {
        let outcome = self.outcome(step)?;
        let made = outcome.made.as_ref();
        made.map(|made| &made.changes)
            .ok_or_else(|| Error::refused(format!("the step {} has no result", self.name(step))))
    }

    /// A name of a face with the names of the steps in it, for a person to read.
    pub fn readable(&self, name: &str) -> String {
        readable(name, &self.names)
    }

    /// All bodies at the end on the same surfaces, for a file or to measure between them. Refused as
    /// [`body`](Built::body) is, when one is missing.
    pub fn together(&self) -> Result<(Shapes, Vec<(String, Named)>)> {
        let mut shapes = Shapes::default();
        let mut all = Vec::new();
        for (name, slot) in self.states.last().into_iter().flatten() {
            match slot {
                Slot::Body(body, _) => all.push((name.clone(), body.put_on(&mut shapes)?)),
                Slot::Lost { step, is_missed: true } => return Err(self.lost(name, *step)),
                Slot::Lost { .. } | Slot::Sketch(..) => {}
            }
        }
        Ok((shapes, all))
    }

    fn place(&self, step: u32) -> Result<usize> {
        let place = self.outcomes.iter().position(|outcome| outcome.step == step);
        place.ok_or_else(|| Error::name(format!("there is no step with the number {step}")))
    }

    fn body_in(&self, place: usize, name: &str) -> Result<&Arc<Shown>> {
        match self.states[place].get(name) {
            Some(Slot::Body(body, _)) => Ok(body),
            Some(Slot::Lost { step, .. }) => Err(self.lost(name, *step)),
            _ => Err(Error::name(format!("there is no body {name}"))),
        }
    }

    fn lost(&self, name: &str, step: u32) -> Error {
        let outcome = self.outcomes.iter().find(|outcome| outcome.step == step);
        let why = match outcome.map(|outcome| (outcome.state, &outcome.error)) {
            Some((_, Some(error))) => format!(": {}", error.text),
            Some((State::Off, _)) => ", which is off".into(),
            _ => String::new(),
        };
        Error::refused(format!("{name} is not there, because of the step {}{why}", self.name(step)))
    }

    /// The SHA-256 of all bodies, sketches and values at the end. Two builds with the same one gave the same, bit for bit.
    pub fn hash(&self) -> String {
        let mut hash = io::Sha256::new();
        for (name, slot) in self.states.last().into_iter().flatten() {
            let text = match slot {
                Slot::Body(body, _) => format!("{name} {}", body.hash),
                Slot::Sketch(sketch, _) => format!("{name} {sketch:?}"),
                Slot::Lost { step, .. } => format!("{name} lost {step}"),
            };
            hash.update(text.as_bytes());
        }
        hash.update(format!("{:?}", self.values).as_bytes());
        hash.hex()
    }
}
