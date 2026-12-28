// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Every property that `field` and `set_field` name in the sources must be a row of the object's class, so that no
//! misspelt name can keep or read a value that nobody else sees. Names that begin with `_` are our own notes.

use fusion::table::{CLASSES, Class, Does};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// One `object.field("name")` or `object.set_field("name", ...)`.
#[derive(Debug)]
struct Use {
    place: String,
    class: String,
    name: String,
    sets: bool,
}

#[test]
fn stored_properties_are_rows_of_their_class() {
    let uses = uses_in_sources();
    assert!(uses.len() > 100, "only {} uses were found: the search is broken", uses.len());
    let wrong: Vec<_> = uses.iter().filter(|u| !u.name.starts_with('_') && !is_row(u)).collect();
    assert!(wrong.is_empty(), "not in the table of the class: {wrong:#?}");
}

#[test]
fn own_notes_are_set_and_read() {
    let uses = uses_in_sources();
    let notes = |sets| uses.iter().filter(move |u| u.sets == sets && u.name.starts_with('_')).map(|u| &u.name);
    let (set, read): (BTreeSet<_>, BTreeSet<_>) = (notes(true).collect(), notes(false).collect());
    assert!(read.is_subset(&set), "read but never set: {:?}", read.difference(&set));
}

#[test]
fn a_misspelt_name_is_found() {
    let source = "impl ExtrudeFeatureInput {\n    fn a(&self) {\n        self.field(\"isSolidd\")\n    }\n}\n";
    let mut found = Vec::new();
    uses_in("example.rs", source, &mut found);
    assert_eq!((found.len(), found[0].place.as_str()), (1, "example.rs:3"));
    assert!(!is_row(&found[0]));
}

#[test]
fn the_table_lists_every_class_and_every_name_once() {
    let mut seen = BTreeSet::new();
    for class in CLASSES {
        assert!(seen.insert((class.module, class.name)), "{} is listed twice", class.name);
        let names: BTreeSet<_> = class.rows.iter().map(|row| row.name).collect();
        assert_eq!(names.len(), class.rows.len(), "{} has two rows with one name", class.name);
        for row in class.rows {
            if let Does::Call(parameters, _) | Does::CallClass(parameters, _) = row.does {
                let first = parameters.iter().position(|p| p.ends_with('?')).unwrap_or(parameters.len());
                let rest = &parameters[first..];
                assert!(rest.iter().all(|p| p.ends_with('?')), "{}.{}: {parameters:?}", class.name, row.name);
            }
        }
    }
    for class in CLASSES {
        let parent = class.parent.map(|parent| (parent.module, parent.name));
        assert!(parent.is_none_or(|parent| seen.contains(&parent)), "{}: {parent:?} is not listed", class.name);
    }
}

fn is_row(used: &Use) -> bool {
    let class: Option<&&Class> = CLASSES.iter().find(|class| class.name == used.class);
    class.is_some_and(|class| class.row(&used.name).is_some())
}

fn uses_in_sources() -> Vec<Use> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut uses = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        uses_in(&name, &fs::read_to_string(&path).unwrap(), &mut uses);
    }
    uses
}

fn uses_in(file: &str, source: &str, uses: &mut Vec<Use>) {
    for (at, _) in source.match_indices("field") {
        let (before, after) = (&source[..at], &source[at + "field".len()..]);
        let (before, sets) = match before.strip_suffix("set_") {
            Some(before) => (before, true),
            None => (before, false),
        };
        let Some(before) = before.strip_suffix('.') else { continue };
        let Some(name) = first_text(after) else { continue };
        let place = format!("{file}:{}", source[..at].matches('\n').count() + 1);
        let class = class_of(before.trim_end()).unwrap_or_else(|| {
            panic!("{place}: write the type of the object beside its name, so that this test can see it")
        });
        uses.push(Use { place, class, name: name.to_string(), sets });
    }
}

/// The text in `("text"` or `::<Type>("text"`.
fn first_text(after: &str) -> Option<&str> {
    let after = match after.strip_prefix("::<") {
        Some(rest) => &rest[rest.find(">(")? + 1..],
        None => after,
    };
    after.strip_prefix('(')?.trim_start().strip_prefix('"')?.split('"').next()
}

/// The class of the variable at the end of the text: `self` in its `impl`, or `name: Class` in the same function.
fn class_of(before: &str) -> Option<String> {
    let start = before.rfind(|c: char| !is_word(c)).map_or(0, |i| i + 1);
    let variable = &before[start..];
    if variable == "self" {
        let head = &before[before.rfind("\nimpl ").map_or(0, |i| i + 1)..];
        let head = head.lines().next()?.strip_prefix("impl ")?.trim_end_matches(" {");
        return Some(head.rsplit(' ').next()?.to_string());
    }
    let function = &before[before.rfind("fn ")?..];
    let typed = function.rfind(&format!("{variable}: ")).map(|i| &function[i + variable.len() + 2..]);
    let made = function.rfind(&format!("let {variable} = ")).map(|i| &function[i + variable.len() + 7..]);
    let class: String = typed.or(made)?.trim_start_matches('&').chars().take_while(|c| is_word(*c)).collect();
    (!class.is_empty()).then_some(class)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
