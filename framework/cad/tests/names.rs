// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Are the names that `classes!` declares really Fusion's? Every row is compared with the tables of `fusion`:
//! the class, the name, how it is used, and the names and the order of its parameters.

use fusion::table::{self, Class, Does};
use std::path::{Path, PathBuf};

/// `call add "add"(planar_entity: &dyn Pass) -> Sketch;` in the class `Sketches`.
#[derive(Debug, PartialEq)]
struct Row {
    class: String,
    how: String,
    name: String,
    parameters: Vec<String>,
}

#[test]
fn every_declared_name_is_one_of_fusion() {
    let mut files = Vec::new();
    collect(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let (mut rows, mut wrong) = (0, Vec::new());
    for file in &files {
        // The macros themselves show what a row looks like.
        if file.ends_with("calls/thing.rs") {
            continue;
        }
        for row in rows_of(&std::fs::read_to_string(file).expect("a text")) {
            rows += 1;
            if let Some(problem) = problem(&row) {
                wrong.push(format!("{}: {}.{}: {problem}", file.display(), row.class, row.name));
            }
        }
    }
    println!("{rows} names in {} files", files.len());
    assert!(rows > 400, "only {rows} rows were found");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|end| end == "rs") {
            files.push(path);
        }
    }
}

fn problem(row: &Row) -> Option<String> {
    let class: &Class = match table::class("fusion", &row.class).or_else(|| table::class("core", &row.class)) {
        Some(class) => class,
        None => return Some("fusion has no such class".to_string()),
    };
    // A list is walked through in Python; it has no name there.
    if row.how == "each" {
        return None;
    }
    let Some(found) = class.row(&row.name) else { return Some("fusion has no such name".to_string()) };
    let expected = match (row.how.as_str(), &found.does) {
        ("read", Does::Get(_) | Does::GetSet(..)) => return None,
        ("set", Does::GetSet(..)) => return None,
        // `app.log(…)`: a function of the class may be called on an object too.
        ("call", Does::Call(parameters, _) | Does::CallClass(parameters, _)) => parameters,
        ("make", Does::CallClass(parameters, _)) => parameters,
        (how, _) => return Some(format!("it cannot be used with `{how}`")),
    };
    if row.parameters.len() > expected.len() {
        return Some(format!("it has only the parameters {expected:?}"));
    }
    for (i, parameter) in expected.iter().enumerate() {
        let name = parameter.trim_end_matches('?');
        match row.parameters.get(i) {
            Some(own) if same_name(own, name) => {}
            Some(own) => return Some(format!("parameter {} is {name}, not {own}", i + 1)),
            None if parameter.ends_with('?') => {}
            None => return Some(format!("the parameter {name} is missing")),
        }
    }
    None
}

/// `distance_two` and `distanceTwo`. What Rust keeps for itself has a line behind it.
fn same_name(own: &str, fusion: &str) -> bool {
    // Fusion's own slip of the pen, in `SketchArcs.addFillet`.
    let fusion = fusion.replace("Enitity", "Entity");
    own.replace('_', "").eq_ignore_ascii_case(&fusion.replace('_', ""))
}

/// The rows in the text of one file.
fn rows_of(text: &str) -> Vec<Row> {
    let words = words(text);
    let mut rows = Vec::new();
    let mut i = 0;
    while i + 2 < words.len() {
        if !matches!(words[i].as_str(), "classes" | "names") || words[i + 1] != "!" || words[i + 2] != "{" {
            i += 1;
            continue;
        }
        i += 3;
        while words[i] != "}" {
            let class = words[i].clone();
            i += words[i..].iter().position(|word| word == "{").expect("the rows of a class") + 1;
            while words[i] != "}" {
                let end = i + words[i..].iter().position(|word| word == ";").expect("the end of a row");
                rows.push(row(&class, &words[i..end]));
                i = end + 1;
            }
            i += 1;
        }
    }
    rows
}

fn row(class: &str, words: &[String]) -> Row {
    let mut parameters = Vec::new();
    // A name with a colon behind it, but not the two colons of a path.
    for i in 3..words.len().saturating_sub(1) {
        if words[i + 1] == ":" && matches!(words[i - 1].as_str(), "(" | ",") {
            parameters.push(words[i].clone());
        }
    }
    let [how, _, name, ..] = words else { panic!("a row of {class} is too short: {words:?}") };
    Row { class: class.to_string(), how: how.clone(), name: name.trim_matches('"').to_string(), parameters }
}

/// Names, texts and signs, without comments and attributes.
fn words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if line.starts_with("//") || line.starts_with("#[") {
            continue;
        }
        let line = line.split_once(" // ").map_or(line, |(code, _)| code);
        let mut rest = line;
        while let Some(first) = rest.chars().next() {
            let length = match first {
                '"' => rest[1..].find('"').map_or(rest.len(), |end| end + 2),
                _ if first.is_alphanumeric() || first == '_' => {
                    rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len())
                }
                _ => first.len_utf8(),
            };
            if !first.is_whitespace() {
                words.push(rest[..length].to_string());
            }
            rest = &rest[length..];
        }
    }
    words
}

/// The test itself has to find what is wrong.
#[test]
fn wrong_rows_are_found() {
    let text = r#"
names! {
    Sketch {
        /// A comment.
        read name "name" -> String;
        read size "size" -> f64;
        set set_profiles "profiles"(profiles: &Profiles);
    }
    Sketches: Thing {
        call add "add"(plane: &dyn Pass) -> Sketch;
        call bare "add"() -> Sketch;
        call add_more "add"(planar_entity: &dyn Pass, a: Option<bool>, b: f64, c: f64) -> Sketch;
    }
}"#;
    let problems: Vec<Option<String>> = rows_of(text).iter().map(problem).collect();
    let found: Vec<&str> = problems.iter().map(|problem| problem.as_deref().unwrap_or("fine")).collect();
    assert_eq!(found[..3], ["fine", "fusion has no such name", "it cannot be used with `set`"]);
    assert!(found[3].contains("planarEntity, not plane"), "{found:?}");
    assert!(found[4].contains("planarEntity is missing"), "{found:?}");
    assert!(found[5].contains("only the parameters"), "{found:?}");
}
