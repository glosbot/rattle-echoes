// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What materials and looks have in common: values with their origin, names, and the rules for both.

use crate::fields::Fields;
use crate::layout::{list_of, put, text_or_null};
use crate::library::Library;
use crate::shelf::{LIBRARY, MODEL, Shelf};
use io::json::Json;

/// How sure a value is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// Read on a data sheet, or on the page of a maker or of a database of materials.
    Documented,
    /// Measured on a part.
    Measured,
    /// The owner of the part says so.
    Owner,
    /// Worked out from other values.
    Derived,
    /// An estimate, an example, or chosen by eye.
    Provisional,
    /// There is no value.
    Unknown,
}

impl Status {
    const ALL: [Status; 6] =
        [Status::Documented, Status::Measured, Status::Owner, Status::Derived, Status::Provisional, Status::Unknown];

    /// The word in a file.
    pub fn key(self) -> &'static str {
        match self {
            Status::Documented => "documented",
            Status::Measured => "measured",
            Status::Owner => "owner",
            Status::Derived => "derived",
            Status::Provisional => "provisional",
            Status::Unknown => "unknown",
        }
    }

    pub(crate) fn read(fields: &mut Fields<'_>) -> Status {
        let key = fields.text("status");
        let found = Status::ALL.into_iter().find(|status| status.key() == key);
        if found.is_none() && !key.is_empty() {
            fields.fault(&format!("there is no status {key:?}"));
        }
        found.unwrap_or(Status::Unknown)
    }
}

/// A value and where it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Sourced<T> {
    /// Nothing exactly when the status is unknown.
    pub value: Option<T>,
    /// How sure it is.
    pub status: Status,
    /// Where it was read, or what it was worked out from. Every value has one.
    pub source: Option<String>,
    /// A condition, a range or a conversion.
    pub note: Option<String>,
}

impl<T> Sourced<T> {
    /// No value, and nothing to say about it.
    pub fn unknown() -> Sourced<T> {
        Sourced { value: None, status: Status::Unknown, source: None, note: None }
    }

    /// Reads all but the unit. `of` makes the value, or says what it should have been.
    pub(crate) fn read(fields: &mut Fields<'_>, of: impl Fn(Json) -> Result<T, String>) -> Sourced<T> {
        let value = match fields.need("value") {
            None | Some(Json::Null) => None,
            Some(value) => match of(value) {
                Ok(value) => Some(value),
                Err(fault) => {
                    fields.fault(&fault);
                    None
                }
            },
        };
        let status = Status::read(fields);
        Sourced { value, status, source: fields.maybe_text("source"), note: fields.maybe_text("note") }
    }

    pub(crate) fn write(&self, unit: Option<&str>, of: impl Fn(&T) -> Json) -> Json {
        let mut fields = vec![("value", self.value.as_ref().map_or(Json::Null, of))];
        if let Some(unit) = unit {
            fields.push(("unit", Json::text(unit)));
        }
        fields.push(("status", Json::text(self.status.key())));
        fields.push(("source", text_or_null(&self.source)));
        if self.note.is_some() {
            fields.push(("note", text_or_null(&self.note)));
        }
        Json::object(fields)
    }

    /// The rules that hold for every value, whatever it is.
    pub(crate) fn fault(&self, name: &str) -> Option<String> {
        let is_blank = self.source.as_ref().is_some_and(|source| source.trim().is_empty());
        match (self.status, &self.value) {
            _ if is_blank => Some(format!("the source of the {name} is blank")),
            _ if self.source.as_ref().is_some_and(|source| source.chars().count() > 2000) => {
                Some(format!("the source of the {name} is longer than 2000 characters"))
            }
            (Status::Unknown, None) => None,
            (Status::Unknown, Some(_)) => Some(format!("the {name} is unknown, so it has no value")),
            (_, None) => Some(format!("the {name} has no value, so its status is unknown")),
            (_, Some(_)) if self.source.is_none() => Some(format!("the {name} has no source, so it stays unknown")),
            _ => None,
        }
    }
}

/// The value of a request, to stand in place of the old one. When the request says nothing about the note, that of the
/// old one stays as long as everything else is the same.
pub(crate) fn merge_value(old: Option<&Json>, mut new: Json) -> Json {
    let Some(old) = old else { return new };
    if let Some(note) = old.get("note")
        && new.get("note").is_none()
        && same_value(old, &new)
    {
        put(&mut new, "note", note.clone());
    }
    new
}

pub(crate) fn same_value(old: &Json, new: &Json) -> bool {
    let field = |json: &Json, key: &str| json.get(key).cloned().unwrap_or(Json::Null);
    ["value", "status", "source"].iter().all(|key| field(old, key) == field(new, key))
}

/// Where an entry is written to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    /// Every field, for people who fill in a file.
    File,
    /// Also says what the library knows about the entry. Names and words are absent when there are none.
    Answer { built_in: bool, favourite: bool, shared: bool },
}

/// What a material and a look have in common.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    /// Documents name an entry by it, so it never changes.
    pub id: String,
    /// What people see, at most 80 characters.
    pub name: String,
    /// From the general to the special: "metal/titanium".
    pub category: String,
    /// Anything else to know about it, at most 2000 characters.
    pub note: Option<String>,
    /// Names of this entry in Fusion's libraries.
    pub fusion_names: Vec<String>,
    /// Names that designs use for it, `designNames` in a file. A `*` at the end stands for any rest.
    pub design_names: Vec<String>,
}

impl Head {
    pub(crate) fn read(kind: &str, fields: &mut Fields<'_>) -> Head {
        let id = fields.text("id");
        fields.call(format!("{kind} {id:?}"));
        Head {
            id,
            name: fields.text("name"),
            category: fields.text("category"),
            note: fields.maybe_text("note"),
            fusion_names: fields.texts("fusionNames"),
            design_names: fields.texts("designNames"),
        }
    }

    /// Without an id and a name.
    pub(crate) fn blank(category: &str) -> Head {
        let (id, name, category) = (String::new(), String::new(), category.to_string());
        Head { id, name, category, note: None, fusion_names: Vec::new(), design_names: Vec::new() }
    }

    pub(crate) fn start(&self) -> Vec<(&'static str, Json)> {
        vec![("id", Json::text(&self.id)), ("name", Json::text(&self.name)), ("category", Json::text(&self.category))]
    }

    pub(crate) fn finish(&self, fields: &mut Vec<(&'static str, Json)>, form: Form) {
        fields.push(("fusionNames", list_of(&self.fusion_names)));
        if form == Form::File || !self.design_names.is_empty() {
            fields.push(("designNames", list_of(&self.design_names)));
        }
        if self.note.is_some() {
            fields.push(("note", text_or_null(&self.note)));
        }
        if let Form::Answer { built_in, favourite, shared } = form {
            fields.push(("builtIn", Json::Bool(built_in)));
            fields.push(("favourite", Json::Bool(favourite)));
            if shared {
                fields.push(("shared", Json::Bool(true)));
            }
        }
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        self.fusion_names.iter().chain(&self.design_names)
    }

    fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        if self.id.is_empty() || !self.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            faults.push("an id has only letters, digits, - and _".to_string());
        }
        if self.name.is_empty() || self.name.trim() != self.name || self.name.chars().count() > 80 {
            faults.push("the name is empty, has spaces around it or is longer than 80 characters".to_string());
        }
        for (end, what) in [(LIBRARY, "entries of the library"), (MODEL, "what designs make")] {
            if self.id.ends_with(end) {
                faults.push(format!("the end {end:?} is kept for {what}"));
            }
        }
        if self.note.as_ref().is_some_and(|note| note.chars().count() > 2000) {
            faults.push("the note is longer than 2000 characters".to_string());
        }
        let is_fine = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '-');
        if self.category.split('/').any(|part| part.is_empty() || !part.chars().all(is_fine)) {
            faults.push(format!("the category {:?} is not like \"metal/titanium\"", self.category));
        }
        faults
    }
}

/// A material or a look.
pub trait Entry: Clone + PartialEq {
    /// "material" or "look".
    fn kind() -> &'static str;
    /// Its id, names and category.
    fn head(&self) -> &Head;
    /// The same, to change them. The library checks the entry again when it takes it.
    fn head_mut(&mut self) -> &mut Head;
    /// What is wrong with the values, apart from the head, one sentence each.
    fn wrong_values(&self) -> Vec<String>;

    /// Every rule that can be checked on the entry alone. No sentence means that it is fine.
    fn check(&self) -> Vec<String> {
        let mut faults = self.head().faults();
        faults.extend(self.wrong_values());
        faults.into_iter().map(|fault| format!("{} {:?}: {fault}", Self::kind(), self.head().id)).collect()
    }
}

/// What the library needs of an entry to keep it in files and to answer requests.
pub(crate) trait Stored: Entry {
    /// The name of the list: "materials" or "looks".
    fn list() -> &'static str;
    fn shelf(library: &Library) -> &Shelf<Self>;
    fn shelf_mut(library: &mut Library) -> &mut Shelf<Self>;
    /// Reads the form of a file. What the entry lacks or has too much is a fault.
    fn read(value: Json, faults: &mut Vec<String>) -> Self;
    fn write(&self, form: Form) -> Json;
    /// What a new entry has where the request says nothing.
    fn blank() -> Json;
    /// Puts the fields of a request into an entry in the form of a file. It says what contradicts itself. What the
    /// entry does not have goes in too, and is found when the entry is read.
    fn merge(old: Json, new: Json) -> Result<Json, String>;
    /// What the entry names that the library does not have.
    fn missing(&self, _library: &Library) -> Option<String> {
        None
    }
    /// What keeps the library from losing the entry with this id.
    fn needed(_library: &Library, _id: &str) -> Option<String> {
        None
    }
}
