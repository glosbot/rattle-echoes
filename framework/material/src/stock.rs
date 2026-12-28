// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is on the shelf. It is private: it has its own file, and nothing here writes a word of it anywhere else. There is
//! no export, no archive and no `Debug` of it, and an error names an item by its id only.

use crate::error::{Error, Why};
use crate::fields::Fields;
use crate::layout::{lay_out, text_or_null};
use crate::library::Library;
use io::json::Json;

const FORMAT: &str = "stock-1";
/// The fields that the user fills in, in the order of the file. The last two are ids of the library.
const TEXTS: [&str; 7] = ["brand", "line", "colour", "place", "amount", "material", "look"];
const MATERIAL: usize = 5;
const LOOK: usize = 6;

pub(crate) struct Stock {
    items: Vec<Item>,
    /// The number of the next id. An id says nothing about its item and never comes back.
    next: i64,
}

#[derive(Clone)]
struct Item {
    id: String,
    texts: [Option<String>; 7],
    revision: i64,
}

impl Stock {
    /// Reads the user's file, if there is one.
    pub fn read(text: Option<&str>) -> Result<Stock, Error> {
        let mut stock = Stock { items: Vec::new(), next: 1 };
        let Some(text) = text else { return Ok(stock) };
        // The reader's own words could quote the file.
        let value = Json::read(text.as_bytes()).map_err(|_| Error::new(Why::Store, "stock.json is not JSON"))?;
        let mut faults = Vec::new();
        let mut fields = Fields::open("stock.json".to_string(), value, &mut faults);
        if fields.text("format") != FORMAT {
            fields.fault(&format!("the format is not {FORMAT:?}"));
        }
        let next = fields.maybe_whole("next");
        let items = fields.list("stock").unwrap_or_default();
        fields.close();
        for (i, value) in items.into_iter().enumerate() {
            let mut fields = Fields::open(format!("item {} of the stock", i + 1), value, &mut faults);
            let id = fields.text("id");
            let revision = fields.maybe_whole("revision").unwrap_or(0);
            let texts = TEXTS.map(|key| fields.maybe_text(key));
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                fields.fault("the id has something else than letters, digits, - and _");
            }
            if revision < 1 {
                fields.fault("the revision is not at least 1");
            }
            if stock.items.iter().any(|item| item.id == id) {
                fields.fault("the id comes twice");
            }
            fields.close();
            stock.items.push(Item { id, texts, revision });
        }
        Error::unless_empty(Why::Store, faults)?;
        stock.next = next.unwrap_or(1).max(1);
        Ok(stock)
    }

    pub fn write(&self) -> String {
        lay_out(&Json::object([
            ("format", Json::text(FORMAT)),
            ("next", Json::Number(self.next as f64)),
            ("stock", self.list()),
        ]))
    }

    pub fn answer(&self) -> Json {
        Json::object(vec![("stock", self.list())])
    }

    fn list(&self) -> Json {
        let items = self.items.iter().map(|item| {
            let mut fields = vec![("id", Json::text(&item.id))];
            fields.extend(TEXTS.into_iter().zip(&item.texts).map(|(key, text)| (key, text_or_null(text))));
            fields.push(("revision", Json::Number(item.revision as f64)));
            Json::object(fields)
        });
        Json::List(items.collect())
    }

    /// The ids of the materials, or of the looks, that the items name.
    pub fn materials(&self) -> Vec<String> {
        self.items.iter().filter_map(|item| item.texts[MATERIAL].clone()).collect()
    }

    pub fn looks(&self) -> Vec<String> {
        self.items.iter().filter_map(|item| item.texts[LOOK].clone()).collect()
    }

    /// The stock after one change.
    pub fn change(&self, request: Json, library: &Library) -> Result<Stock, Error> {
        let mut faults = Vec::new();
        let mut fields = Fields::open("the request".to_string(), request, &mut faults);
        let op = fields.text("op");
        if !op.is_empty() && !["add", "edit", "remove"].contains(&op.as_str()) {
            return Err(Error::new(Why::Op, format!("there is no op {op:?} for the stock")));
        }
        let mut stock = Stock { items: self.items.clone(), next: self.next };
        let item = if op == "remove" { None } else { fields.need("item") };
        if op == "add" {
            fields.close();
            Error::unless_empty(Why::Args, faults)?;
            while stock.place(&stock.next_id()).is_some() {
                stock.next += 1;
            }
            let mut new = Item { id: stock.next_id(), texts: Default::default(), revision: 1 };
            new.merge(item.unwrap_or(Json::Null), library)?;
            stock.next += 1;
            stock.items.push(new);
            return Ok(stock);
        }
        let id = fields.text("id");
        let revision = fields.maybe_whole("revision");
        if revision.is_none() {
            fields.fault("\"revision\" of the item is missing");
        }
        fields.close();
        Error::unless_empty(Why::Args, faults)?;
        let Some(at) = stock.place(&id) else {
            return Err(Error::new(Why::Missing, format!("there is no {id:?} in the stock")));
        };
        let now = stock.items[at].revision;
        if revision != Some(now) {
            return Err(Error::new(Why::Changed(now), format!("{id} has changed since it was read")));
        }
        match item {
            Some(item) => {
                stock.items[at].merge(item, library)?;
                stock.items[at].revision += 1;
            }
            None => {
                stock.items.remove(at);
            }
        }
        Ok(stock)
    }

    fn place(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    fn next_id(&self) -> String {
        format!("stock-{}", self.next)
    }
}

impl Item {
    /// Puts the fields of a request in. Those that it does not name stay as they are.
    fn merge(&mut self, new: Json, library: &Library) -> Result<(), Error> {
        let mut faults = Vec::new();
        let is_new = self.texts.iter().all(|text| text.is_none());
        let mut fields = Fields::open("the item".to_string(), new.clone(), &mut faults);
        for (key, own) in [("id", Json::text(&self.id)), ("revision", Json::Number(self.revision as f64))] {
            if fields.take(key).is_some_and(|value| value != own) {
                fields.fault(&format!("{key:?} cannot be set"));
            }
        }
        let before = self.texts.clone();
        for (i, key) in TEXTS.into_iter().enumerate() {
            if new.get(key).is_some() {
                // An empty text says nothing.
                self.texts[i] = fields.maybe_text(key).filter(|text| !text.trim().is_empty());
            }
            if self.texts[i].as_ref().is_some_and(|text| text.chars().count() > 2000) {
                fields.fault(&format!("{key:?} is longer than 2000 characters"));
            }
        }
        if is_new && self.texts.iter().all(|text| text.is_none()) {
            fields.fault("it is empty");
        }
        let is_known = |i: usize, id: &str| match i {
            MATERIAL => library.materials.find(id).is_ok(),
            _ => library.looks.find(id).is_ok(),
        };
        for i in [MATERIAL, LOOK] {
            // What an item named before may be gone from the library by now.
            if self.texts[i] != before[i] && self.texts[i].as_ref().is_some_and(|id| !is_known(i, id)) {
                fields.fault(&format!("its {} is not in the library", TEXTS[i]));
            }
        }
        fields.close();
        Error::unless_empty(Why::Wrong, faults)
    }
}
