// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The files with numbers that lie beside the design, in `data/contract`: what is taken over from the base, and the plan
//! of the two boards. They are read when a design is built; nothing of them is copied here.

use crate::flat::{Span, Xy};
use cad::{Outside, Result, Stop};
use io::json::Json;

const FOLDER: &str = "data/contract";

/// The frozen numbers of the base, `{group: {name: {"value": …}}}`.
pub const NUMBERS: &str = "base_reference.json";
/// The parts of the base with their places and hashes, and more of its numbers.
pub const PARTS: &str = "base_import.json";
/// The hash of what the boards and the enclosure agreed on. The agreement itself is a large file with the reasons for
/// every number; no build reads more of it than this.
const INTERFACE: &str = "mechanical_interface.sha256";
/// The sizes of the enclosure for two boards, computed from that.
const TWO_BOARDS: &str = "cad_plan_v03.json";

/// One of these files, or a part of one.
#[derive(Clone, Debug)]
pub struct Contract(Json);

impl Contract {
    /// Reads one of the files.
    pub fn open(name: &str, outside: &dyn Outside) -> Result<Contract> {
        let text = outside.text(&format!("{FOLDER}/{name}"))?;
        Ok(Contract(Json::read(text.as_bytes()).map_err(|error| Stop::new("JSONDecodeError", error.to_string()))?))
    }

    /// The plan of the two boards. It has to belong to the agreement whose hash lies beside it, and to have passed its
    /// own gates.
    pub fn two_boards(outside: &dyn Outside) -> Result<Contract> {
        let plan = Contract::open(TWO_BOARDS, outside)?;
        let agreed = plan.all().text("contract_sha256")?.to_string();
        let recorded = outside.text(&format!("{FOLDER}/{INTERFACE}"))?;
        let present = recorded.split_whitespace().next().unwrap_or_default();
        if agreed != present {
            return Err(Stop::value(format!(
                "the contract-0.3 CAD plan is bound to contract {agreed:.12}, the current contract is {present:.12}: make \
                 the plan anew from the current contract"
            )));
        }
        let version = plan.all().text("contract_version")?;
        if version_of(version)? < vec![0, 3] {
            return Err(Stop::value(format!("contract version {version} < 0.3")));
        }
        let gates = plan.all().list("gates")?;
        let failing: Vec<String> = gates
            .into_iter()
            .filter(|gate| gate.find("ok").and_then(Entry::truth) != Some(true))
            .map(Entry::described)
            .collect();
        if !failing.is_empty() {
            return Err(Stop::value(format!("cad_plan_v03 gates failing: [{}]", failing.join(", "))));
        }
        if plan.all().find("light").is_none_or(|light| light.json() == &Json::Null) {
            return Err(Stop::value("cad_plan_v03: light board section pending"));
        }
        Ok(plan)
    }

    /// The whole file.
    pub fn all(&self) -> Entry<'_> {
        Entry(&self.0)
    }
}

fn version_of(text: &str) -> Result<Vec<u64>> {
    let number =
        |part: &str| part.parse().map_err(|_| Stop::value(format!("invalid literal for int() with base 10: '{part}'")));
    text.split('.').map(number).collect()
}

/// A place in one of the files. Names inside each other are given with points between them, places in a list by their
/// number: `"supports.slide.cheeks.s.0"`.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a>(&'a Json);

impl<'a> Entry<'a> {
    /// What lies there, if anything does. An empty path stands for this place itself.
    pub fn find(self, path: &str) -> Option<Entry<'a>> {
        path.split('.').filter(|name| !name.is_empty()).try_fold(self, |place, name| place.named(name))
    }

    /// What has exactly this name, which may hold points itself.
    pub fn named(self, name: &str) -> Option<Entry<'a>> {
        match self.0 {
            Json::List(items) => items.get(name.parse::<usize>().ok()?).map(Entry),
            object => object.get(name).map(Entry),
        }
    }

    /// What lies there. Without it, Python's `KeyError`.
    #[track_caller]
    pub fn at(self, path: &str) -> Result<Entry<'a>> {
        self.find(path).ok_or_else(|| Stop::key(path))
    }

    /// The value of a number that is kept with its source: `{"value": …, "source": …}`.
    #[track_caller]
    pub fn value(self, path: &str) -> Result<Entry<'a>> {
        self.at(path)?.at("value")
    }

    /// A number.
    #[track_caller]
    pub fn number(self, path: &str) -> Result<f64> {
        self.at(path)?.0.as_number().ok_or_else(|| self.other(path, "a number"))
    }

    /// Two numbers, mostly from where to where.
    #[track_caller]
    pub fn span(self, path: &str) -> Result<Span> {
        let numbers = self.numbers(path)?;
        <[f64; 2]>::try_from(numbers).map_err(|_| self.other(path, "two numbers"))
    }

    /// A list of numbers.
    #[track_caller]
    pub fn numbers(self, path: &str) -> Result<Vec<f64>> {
        let numbers: Option<Vec<f64>> = self.list(path)?.iter().map(|item| item.0.as_number()).collect();
        numbers.ok_or_else(|| self.other(path, "a list of numbers"))
    }

    /// A list of points in the plane.
    #[track_caller]
    pub fn outline(self, path: &str) -> Result<Vec<Xy>> {
        self.list(path)?.into_iter().map(|point| point.span("")).collect()
    }

    /// The items of a list.
    #[track_caller]
    pub fn list(self, path: &str) -> Result<Vec<Entry<'a>>> {
        let items = self.at(path)?.0.as_list().ok_or_else(|| self.other(path, "a list"))?;
        Ok(items.iter().map(Entry).collect())
    }

    /// The names and values of an object, in the order of the file.
    #[track_caller]
    pub fn entries(self, path: &str) -> Result<Vec<(&'a str, Entry<'a>)>> {
        match self.at(path)?.0 {
            Json::Object(entries) => Ok(entries.iter().map(|(name, value)| (name.as_str(), Entry(value))).collect()),
            _ => Err(self.other(path, "an object")),
        }
    }

    /// A text.
    #[track_caller]
    pub fn text(self, path: &str) -> Result<&'a str> {
        self.at(path)?.0.as_text().ok_or_else(|| self.other(path, "a text"))
    }

    /// Yes or no, if it is one.
    pub fn truth(self) -> Option<bool> {
        match self.0 {
            Json::Bool(truth) => Some(*truth),
            _ => None,
        }
    }

    /// The content as it stands in the file.
    pub fn json(self) -> &'a Json {
        self.0
    }

    /// The content as text, for a message.
    fn described(self) -> String {
        self.0.write().unwrap_or_else(|error| error.to_string())
    }

    #[track_caller]
    fn other(self, path: &str, wanted: &str) -> Stop {
        Stop::new("TypeError", format!("{path:?} of the contract has to be {wanted}"))
    }
}
