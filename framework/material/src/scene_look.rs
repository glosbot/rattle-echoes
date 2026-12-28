// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A look as one scene has it: an entry of the library, or the copy that a design has made and changed.

use crate::assigned::NONE;
use crate::entry::{Entry, Form, Head, Stored};
use crate::error::{Error, Why};
use crate::layout::{lay_out, put, take, text_or_null};
use crate::library::Library;
use crate::look::Look;
use crate::shelf::{MODEL, first_free, id_of};
use io::json::Json;

/// A look as the parts of one scene have it, complete: a viewer needs nothing beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneLook {
    look: Look,
    based_on: Option<String>,
    form: Form,
}

impl SceneLook {
    /// An entry of the library, as it is there now.
    pub fn of(library: &Library, id: &str) -> Result<SceneLook, Error> {
        let (look, form) = library.looks.answer(id)?;
        Ok(SceneLook { look: look.clone(), based_on: Some(look.head.id.clone()), form })
    }

    /// The look of its own that a design makes with Fusion's `addByCopy`, as it is shown. When the library knows the
    /// name, the look starts from that entry, otherwise from this one. `others` are the looks that the design has made
    /// before. It is an error when one of them has the name, as in Fusion.
    pub fn copy(&self, library: &Library, name: &str, others: &[SceneLook]) -> Result<SceneLook, Error> {
        match library.looks.by_fusion_name(name) {
            Some(entry) => SceneLook::named(entry.clone(), Some(entry.head.id.clone()), name, others),
            None => self.plain_copy(name, others),
        }
    }

    /// The same look as Fusion itself has it: always with the values of this one, whatever the library knows about the
    /// name. It has the id that `copy` gives, too.
    pub fn plain_copy(&self, name: &str, others: &[SceneLook]) -> Result<SceneLook, Error> {
        let mut look = self.look.clone();
        // Plain grey stands for "nothing", so nothing of the library is in a copy of it.
        let based_on = self.based_on.clone().filter(|id| id != NONE);
        look.source = Some(match &based_on {
            Some(id) => format!("made by the design from the look {id:?}"),
            None => "made by the design".to_string(),
        });
        look.head.note = None;
        SceneLook::named(look, based_on, name, others)
    }

    fn named(mut look: Look, based_on: Option<String>, name: &str, others: &[SceneLook]) -> Result<SceneLook, Error> {
        if others.iter().any(|other| other.look.head.name == name) {
            return Err(Error::new(Why::Taken, format!("the design has made a look {name:?} already")));
        }
        let is_taken = |id: &str| others.iter().any(|other| other.look.head.id == format!("{id}{MODEL}"));
        let start = id_of(name).unwrap_or_else(|| Look::kind().to_string());
        look.head = Head {
            id: format!("{}{MODEL}", first_free(&start, "-", is_taken)),
            name: name.to_string(),
            category: look.head.category,
            note: look.head.note,
            // The names stay with the original, so that a name always leads to one entry.
            fusion_names: Vec::new(),
            design_names: Vec::new(),
        };
        look.search_words.clear();
        Ok(SceneLook { look, based_on, form: Form::Answer { built_in: false, favourite: false, shared: false } })
    }

    /// What a viewer draws.
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// The look, for the values that a design sets, for example with `Look::set_colour`. Only a copy can be changed: an
    /// entry of the library has to look the same everywhere.
    pub fn change(&mut self) -> Result<&mut Look, Error> {
        if self.based_on.as_ref() == Some(&self.look.head.id) {
            let fault =
                format!("the look {:?} belongs to the library; a design has to copy it first", self.look.head.id);
            return Err(Error::new(Why::BuiltIn, fault));
        }
        Ok(&mut self.look)
    }

    /// The id of the entry of the library that the look comes from. It is the look's own id when the look is that entry.
    /// None when a design has made it from nothing that the library has.
    pub fn based_on(&self) -> Option<&str> {
        self.based_on.as_deref()
    }

    /// An error when a design has set a value that breaks a rule, for example a roughness above 1.
    pub fn check(&self) -> Result<(), Error> {
        Error::unless_empty(Why::Wrong, self.faults())
    }

    /// The look as JSON, with its name, its origin and all that a viewer needs, `appearance`. It is checked before.
    pub fn write(&self) -> Result<String, Error> {
        self.check()?;
        let mut appearance = self.look.write(self.form);
        put(&mut appearance, "basedOn", text_or_null(&self.based_on));
        let row = vec![
            ("name", Json::text(&self.look.head.id)),
            ("kind", Json::text(&self.look.head.category)),
            ("status", Json::text(self.look.status.key())),
            ("source", text_or_null(&self.look.source)),
            ("note", text_or_null(&self.look.head.note)),
            ("appearance", appearance),
        ];
        Ok(lay_out(&Json::object(row)))
    }

    /// Reads what `write` has given. The error names every fault.
    pub fn read(row: &str) -> Result<SceneLook, Error> {
        let mut row = Json::read(row.as_bytes()).map_err(|fault| Error::new(Why::Json, fault.to_string()))?;
        let mut faults = Vec::new();
        let mut appearance = take(&mut row, "appearance").unwrap_or(Json::Null);
        let based_on = match take(&mut appearance, "basedOn") {
            Some(Json::Text(id)) => Some(id),
            Some(Json::Null) => None,
            _ => {
                faults.push("the look has no \"basedOn\" that is a text or null".to_string());
                None
            }
        };
        let mut is_set = |mark: &str| take(&mut appearance, mark) == Some(Json::Bool(true));
        let form =
            Form::Answer { built_in: is_set("builtIn"), favourite: is_set("favourite"), shared: is_set("shared") };
        let look = SceneLook { look: Look::read(appearance, &mut faults), based_on, form };
        // The rules say little about a look that could not be read.
        if faults.is_empty() {
            faults = look.faults();
            if row.get("name") != Some(&Json::text(&look.look.head.id)) {
                faults.push(format!("the row of the look {:?} has another name", look.look.head.id));
            }
        }
        Error::unless_empty(Why::Wrong, faults)?;
        Ok(look)
    }

    fn faults(&self) -> Vec<String> {
        let id = &self.look.head.id;
        let mut faults = self.look.wrong_values();
        if (self.based_on.as_ref() == Some(id)) == id.ends_with(MODEL) {
            faults.push(format!("only a look that a design has made is changed, and its id ends in {MODEL:?}"));
        }
        faults.into_iter().map(|fault| format!("look {id:?}: {fault}")).collect()
    }
}
