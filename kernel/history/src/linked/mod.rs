// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts of another design. The step `linked` takes bodies, sketches and values out of the file of another design, in one
//! version with one checksum, and the design keeps a copy of them.
//!
//! - A newer version of the file is reported in the notes of the step and by [`look`], and never taken by itself.
//!   [`Document::update`](crate::Document::update) takes it.
//! - A file that is missing, is damaged or has another content under the same version is an error with its path. The copy
//!   stays and is marked as old.
//! - [`Document::unlink`](crate::Document::unlink) forgets the file and keeps the bodies.
//! - A design that needs itself, also through others, is refused with the whole chain.
//!
//! The faces of the bodies keep the names from their own design behind the number of the step: `#6>§1.top`. So what was
//! chosen on them is found again after an update.

use crate::build::{State, Workshop};
use crate::changes::all_new;
use crate::files::resolved;
use crate::operation::Doing;
use crate::store::{self, checksum};
use crate::{Design, Entry, Files, Kept, Kind, Made, Operation, Quantity, Setting, Shown, Value};
use num::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// So many designs may stand in each other.
const DEEPEST: usize = 64;

/// How the file of a link stands to what the design has of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// It is the one that was taken.
    Same,
    /// It has a higher version, this one.
    Newer(u32),
    /// It is not there, damaged, or another one under the same or a lower version.
    Wrong(Error),
}

pub(crate) fn all() -> Vec<Operation> {
    let elsewhere = |key, name| Setting::new(key, name, Kind::Elsewhere).or("");
    let mut linked = Operation::new("linked", "Bodies, sketches and values of another design.", |_| Ok(()))
        .with(Setting::new("file", "Its file, counted from the folder of this design", Kind::Text))
        .with(elsewhere("bodies", "Its bodies"))
        .with(elsewhere("sketches", "Its sketches"))
        .with(elsewhere("values", "Its parameters, and values of its steps as step.value"))
        .with(Setting::new("prefix", "Put before their names here", Kind::Text).or(""))
        .with(Setting::new("variant", "Its variant; empty is as it was stored", Kind::Text).or(""))
        .with(Setting::count("version", "The version that was taken", 0))
        .with(Setting::new("checksum", "The checksum of the file that was taken", Kind::Text).or(""));
    linked.make = Doing::Linked;
    linked.keeps = true;
    let mut given = Operation::new("given", "Bodies that came from outside; the design keeps them.", |_| Ok(()));
    given.make = Doing::Given;
    given.keeps = true;
    vec![linked, given]
}

fn text<'a>(values: &'a BTreeMap<String, Value>, key: &str) -> &'a str {
    if let Some(Value::Text(text)) = values.get(key) { text } else { "" }
}

fn names<'a>(values: &'a BTreeMap<String, Value>, key: &str) -> &'a [String] {
    if let Some(Value::Names(names)) = values.get(key) { names } else { &[] }
}

/// What the step gives. Its copy counts as long as the settings are those with which it was taken.
pub(crate) fn made(
    workshop: &mut Workshop,
    design: &Design,
    step: u32,
    values: &BTreeMap<String, Value>,
    key: &str,
    kept: Option<&Kept>,
    around: &mut Vec<String>,
) -> Result<(Arc<Made>, bool, Vec<String>)> {
    let kept = kept.filter(|kept| kept.key == key);
    let version = if let Some(Value::Count(version)) = values.get("version") { *version } else { 0 };
    let sum = text(values, "checksum");
    if sum.is_empty() {
        return Err(Error::argument("nothing was taken from the file yet: update the link"));
    }
    let path = path_of(&design.path, text(values, "file"))?;
    let bytes = read(&*workshop.files, &path)?;
    match compare(&path, &bytes, version, sum) {
        Look::Wrong(error) => Err(error),
        Look::Newer(newer) => {
            let there = format!("{path} has the version {newer}, and this design uses {version}");
            let kept = kept.ok_or_else(|| Error::refused(format!("{there}, of which it has no copy")))?;
            Ok((kept.made.clone(), false, vec![there]))
        }
        Look::Same => {
            if let Some(kept) = kept {
                return Ok((kept.made.clone(), false, Vec::new()));
            }
            // Designs that are being built around this one
            around.push(own_name(design));
            if around.contains(&path) || around.len() > DEEPEST {
                let chain = format!("{} > {path}", around.join(" > "));
                around.pop();
                return Err(Error::refused(format!("a design needs itself: {chain}")));
            }
            let made = take(workshop, step, &path, &bytes, values, around);
            around.pop();
            let (made, notes) = made?;
            workshop.worked += 1;
            Ok((Arc::new(made), true, notes))
        }
    }
}

fn own_name(design: &Design) -> String {
    if design.path.is_empty() { format!("'{}'", design.name) } else { design.path.clone() }
}

pub(crate) fn path_of(from: &str, file: &str) -> Result<String> {
    resolved(from, file)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| Error::argument(format!("{file}: this path leads out of the folder of the designs, or is none")))
}

pub(crate) fn read(files: &dyn Files, path: &str) -> Result<Vec<u8>> {
    files.read(path).map_err(|error| Error::refused(format!("{path}: {error}")))
}

fn compare(path: &str, bytes: &[u8], version: u32, sum: &str) -> Look {
    let there = match store::read(bytes) {
        Ok(design) => design.version,
        Err(error) => return Look::Wrong(Error { text: format!("{path}: {}", error.text), ..error }),
    };
    if checksum(bytes) == sum {
        return Look::Same;
    }
    if there > version {
        return Look::Newer(there);
    }
    let what =
        format!("{path}: its version {there} is not the version {version} that was taken: the checksum is another one");
    Look::Wrong(Error::refused(what))
}

/// How the file of a link stands to what the design has of it.
pub fn look(files: &dyn Files, design: &Design, step: u32) -> Result<Look> {
    let own = design.step(step)?;
    let written = |key: &str| match own.settings.get(key) {
        Some(Entry::Written(text)) => text.as_str(),
        _ => "",
    };
    if own.operation != "linked" {
        return Err(Error::argument(format!("the step {} is no link", own.name)));
    }
    let path = path_of(&design.path, written("file"))?;
    Ok(match read(files, &path) {
        Err(error) => Look::Wrong(error),
        Ok(bytes) => compare(&path, &bytes, written("version").parse().unwrap_or(0), written("checksum")),
    })
}

/// Follows the links of a file into their files, and those of these. Refused when one leads back to a design on the way: the
/// error has the whole chain. A file that is not there ends its branch, because whoever has a link to it has a copy.
pub(crate) fn no_circle(
    files: &dyn Files,
    chain: &mut Vec<String>,
    path: &str,
    seen: &mut BTreeSet<String>,
) -> Result<()> {
    if chain.iter().any(|other| other == path) || chain.len() > DEEPEST {
        return Err(Error::refused(format!("a design needs itself: {} > {path}", chain.join(" > "))));
    }
    if !seen.insert(path.into()) {
        return Ok(());
    }
    let Ok(design) = files.read(path).map_err(|_| ()).and_then(|bytes| store::read(&bytes).map_err(|_| ())) else {
        return Ok(());
    };
    chain.push(path.into());
    for step in design.steps().iter().filter(|step| step.operation == "linked") {
        if let Some(Entry::Written(file)) = step.settings.get("file")
            && let Ok(next) = path_of(path, file)
        {
            no_circle(files, chain, &next, seen)?;
        }
    }
    chain.pop();
    Ok(())
}

/// Builds the other design and takes out of it what was asked for.
fn take(
    workshop: &mut Workshop,
    step: u32,
    path: &str,
    bytes: &[u8],
    values: &BTreeMap<String, Value>,
    around: &mut Vec<String>,
) -> Result<(Made, Vec<String>)> {
    let mut other = store::read(bytes)?;
    other.path = path.into();
    let variant = text(values, "variant");
    if !variant.is_empty() {
        other
            .variants
            .choose(Some(variant))
            .map_err(|error| Error { text: format!("{path}: {}", error.text), ..error })?;
    }
    let built = workshop.run(&other, around);
    let told = |error: Error| Error { text: format!("{path}: {}", error.text), ..error };
    let prefix = text(values, "prefix");
    let mut made = Made::default();
    let mut notes = Vec::new();
    for name in names(values, "bodies") {
        let body = built.body(name).map_err(told)?;
        for old in built.old(name) {
            let why = built.outcome(old)?.error.as_ref().map_or(String::new(), |error| error.text.clone());
            notes.push(format!("{path}: {name} stands on an old result: {why}"));
        }
        let foreign = |name: &String| format!("#{step}>{}", name.replace('#', "§"));
        let names = body.names.iter().map(|origins| origins.iter().map(foreign).collect()).collect();
        let body = Shown::new(body.shapes.clone(), body.body.clone(), body.topology.clone(), names)?;
        made.bodies.push((format!("{prefix}{name}"), Arc::new(body)));
    }
    for name in names(values, "sketches") {
        made.sketches.push((format!("{prefix}{name}"), built.sketch(name).map_err(told)?.clone()));
    }
    for name in names(values, "values") {
        let value: Result<Quantity> = match name.rsplit_once('.') {
            Some((step, value)) => built.value(step.trim_matches('\''), value),
            None => match built.parameters.iter().find(|(own, _)| own == name) {
                Some((_, value)) => value.clone(),
                None => Err(Error::name(format!("there is no parameter {name}"))),
            },
        };
        let short = name.rsplit_once('.').map_or(name.as_str(), |(_, value)| value);
        made.values.push((format!("{prefix}{short}"), value.map_err(told)?));
    }
    if made.bodies.is_empty() && made.sketches.is_empty() && made.values.is_empty() {
        return Err(Error::argument("the link takes nothing: name bodies, sketches or values"));
    }
    if built.outcomes.iter().any(|outcome| outcome.state == State::Failed) {
        notes.push(format!("{path}: some of its steps have errors, but none for what is taken"));
    }
    made.changes = all_new(&made.bodies);
    Ok((made, notes))
}
