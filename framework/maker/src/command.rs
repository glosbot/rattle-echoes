// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Reads the words of the command line and does what they say.

use crate::fonts::folders;
use crate::make::{Order, Page, make};
use crate::{DESIGNS, Design, describe};
use cad::Settings;
use io::json::Json;
use std::path::PathBuf;
use std::thread::Builder;

/// What is printed when the words make no sense.
const HELP: &str = "\
maker list
maker describe DESIGN [--json]
maker build DESIGN [NAME=VALUE ...] [--out FOLDER] [--fonts FOLDER]";

/// Enough for the deepest calls of a build. Windows gives the first thread of a program one megabyte only.
const STACK: usize = 64 << 20;

/// How the program ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Ended {
    /// Its exit code: 0 when all went well, 1 when a build did not, 2 when the words make no sense.
    pub code: u8,
    /// What it prints.
    pub printed: String,
    /// What it prints as an error.
    pub errors: String,
}

/// Runs the program with these words.
pub fn start(words: &[&str]) -> Ended {
    let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    let run = move || run(&words.iter().map(String::as_str).collect::<Vec<_>>());
    let failed = |code: u8, message: String| Ended { code, printed: String::new(), errors: format!("{message}\n") };
    match Builder::new().stack_size(STACK).spawn(run).map(|thread| thread.join()) {
        Ok(Ok(Ok(page))) => Ended { code: if page.good { 0 } else { 1 }, printed: page.text, errors: String::new() },
        Ok(Ok(Err(message))) => failed(2, message),
        Ok(Err(_)) => failed(1, "stop: the program failed in itself".to_string()),
        Err(error) => failed(1, format!("stop: no thread could be started: {error}")),
    }
}

fn run(words: &[&str]) -> Result<Page, String> {
    let good = |text: String| Ok(Page { text, good: true });
    match *words {
        ["list"] => good(DESIGNS.iter().map(|design| format!("{}\n", describe::line(design.model))).collect()),
        ["describe", id] => good(describe::page(find(id)?.model)),
        ["describe", id, "--json"] => {
            let schema = find(id)?.model.schema.map_or(Json::Null, |schema| schema().json());
            good(format!("{}\n", schema.write().map_err(|error| error.to_string())?))
        }
        ["build", id, ref options @ ..] => {
            let design = find(id)?;
            Ok(make(design, order_of(design, options)?))
        }
        _ => Err(HELP.to_string()),
    }
}

fn find(id: &str) -> Result<&'static Design, String> {
    DESIGNS.iter().find(|design| design.model.id == id).ok_or_else(|| {
        let known: Vec<&str> = DESIGNS.iter().map(|design| design.model.id).collect();
        format!("there is no design {id}, but {}", known.join(", "))
    })
}

/// What the words after the name of the design ask for.
fn order_of(design: &Design, options: &[&str]) -> Result<Order, String> {
    let mut values = Vec::new();
    let mut folder = PathBuf::from("out").join(design.model.id);
    let mut own_fonts = Vec::new();
    let mut words = options.iter();
    while let Some(word) = words.next() {
        if *word == "--out" {
            folder = PathBuf::from(words.next().ok_or("--out needs a folder")?);
        } else if *word == "--fonts" {
            own_fonts.push(PathBuf::from(words.next().ok_or("--fonts needs a folder")?));
        } else {
            let (name, value) = word.split_once('=').ok_or_else(|| format!("{word} is not NAME=VALUE\n{HELP}"))?;
            if values.iter().any(|(there, _)| there == name) {
                return Err(format!("{name} stands there twice"));
            }
            values.push((name.to_string(), describe::value(design.model, name, value)?));
        }
    }
    Ok(Order { settings: Settings::new(values), folder, fonts: folders(own_fonts) })
}
