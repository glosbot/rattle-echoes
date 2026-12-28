// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One change to the materials or the looks, as a request asks for it.

use crate::entry::{Form, Stored};
use crate::error::{Error, Why};
use crate::fields::{Fields, texts};
use crate::layout::{list_of, put, take};
use crate::library::Library;
use io::json::Json;

/// What is asked for.
enum Change {
    Add(Json),
    Edit(Option<String>, Json),
    Duplicate(String),
    Remove(String),
    Favourite(String, bool),
    /// Materials and looks.
    Import(Vec<Json>, Vec<Json>),
    Export(Vec<String>),
}

/// The whole list as an answer. `exported` is the file that an export has written.
pub(crate) fn answer<E: Stored>(library: &Library, exported: Option<String>) -> Json {
    let shelf = E::shelf(library);
    let entries = shelf.answers().map(|(entry, form)| entry.write(form)).collect();
    let mut fields = vec![("revision", Json::Number(shelf.revision as f64)), (E::list(), Json::List(entries))];
    let notices = library.notices_of::<E>();
    if !notices.is_empty() {
        fields.push(("notices", list_of(&notices)));
    }
    if let Some(file) = exported {
        fields.push(("exported", Json::Text(format!("Exports/{file}"))));
    }
    Json::object(fields)
}

/// Does one change. `in_use` are the ids that documents and the stock name. An export changes nothing and returns the
/// text of its file. After an error the library may be half changed, so the caller works on a copy.
pub(crate) fn change<E: Stored>(
    library: &mut Library,
    request: Json,
    in_use: &[String],
) -> Result<Option<String>, Error> {
    let (change, revision) = read::<E>(request)?;
    let now = E::shelf(library).revision;
    if revision.is_some_and(|revision| revision != now) {
        return Err(Error::new(Why::Changed(now), "the list has changed since it was read"));
    }
    match change {
        Change::Add(item) => add::<E>(library, item)?,
        Change::Edit(id, item) => edit::<E>(library, id, item)?,
        Change::Duplicate(id) => {
            let shelf = E::shelf_mut(library);
            let name = shelf.free_name(&format!("{} copy", shelf.find(&id)?.head().name));
            shelf.duplicate(&id, &name)?;
        }
        Change::Remove(id) => {
            let is_built_in = E::shelf(library).is_built_in(&id)?;
            let user = E::needed(library, &id)
                .or_else(|| in_use.contains(&id).then(|| "a document or an item of the stock has it".to_string()));
            if let (false, Some(user)) = (is_built_in, user) {
                return Err(Error::new(Why::InUse, format!("the {} {id:?} cannot go: {user}", E::kind())));
            }
            E::shelf_mut(library).remove(&id)?;
            library.settle();
        }
        Change::Favourite(id, favourite) => E::shelf_mut(library).set_favourite(&id, favourite)?,
        Change::Import(materials, looks) => {
            let count = library.looks.own().count();
            library.take_in(materials, looks)?;
            if E::list() != "looks" && library.looks.own().count() > count {
                library.looks.revision += 1;
            }
        }
        Change::Export(ids) => {
            let ids: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
            let is_looks = E::list() == "looks";
            return Ok(Some(if is_looks { library.export(&[], &ids)? } else { library.export(&ids, &[])? }));
        }
    }
    E::shelf_mut(library).revision = now + 1;
    Ok(None)
}

fn read<E: Stored>(request: Json) -> Result<(Change, Option<i64>), Error> {
    let mut faults = Vec::new();
    let mut fields = Fields::open("the request".to_string(), request, &mut faults);
    let op = fields.text("op");
    let revision = fields.maybe_whole("revision");
    let change = match op.as_str() {
        "add" => Change::Add(fields.need(E::kind()).unwrap_or(Json::Null)),
        "edit" => Change::Edit(fields.maybe_text("id"), fields.need(E::kind()).unwrap_or(Json::Null)),
        "duplicate" => Change::Duplicate(fields.text("id")),
        "remove" => Change::Remove(fields.text("id")),
        "favourite" => {
            let id = fields.text("id");
            let favourite = fields.maybe_bool("favourite");
            if favourite.is_none() {
                fields.fault("\"favourite\" has to be true or false");
            }
            Change::Favourite(id, favourite.unwrap_or(false))
        }
        "import" | "export" => {
            let items = fields.list(E::list());
            if items.as_ref().is_none_or(|items| items.is_empty()) {
                fields.fault(&format!("{:?} is missing or empty", E::list()));
            }
            let items = items.unwrap_or_default();
            if op == "import" && E::list() == "looks" {
                Change::Import(Vec::new(), items)
            } else if op == "import" {
                Change::Import(items, fields.list("looks").unwrap_or_default())
            } else {
                let ids = texts(items);
                if ids.is_none() {
                    fields.fault(&format!("{:?} is not a list of ids", E::list()));
                }
                Change::Export(ids.unwrap_or_default())
            }
        }
        "" => {
            fields.close();
            return Err(Error { why: Why::Args, faults });
        }
        _ => return Err(Error::new(Why::Op, format!("there is no op {op:?} for {}", E::list()))),
    };
    fields.close();
    Error::unless_empty(Why::Args, faults)?;
    Ok((change, revision))
}

/// Takes the fields out of an entry that it can only have in an answer.
fn check_marks(item: &mut Json, favourite: bool, shared: bool) -> Result<(), Error> {
    for (key, now) in [("builtIn", false), ("favourite", favourite), ("shared", shared)] {
        if take(item, key).is_some_and(|value| value != Json::Bool(now)) {
            let fault = match key {
                "favourite" => "a favourite is set with the op \"favourite\"",
                "shared" => "\"shared\" cannot be changed; it says that the library has the same id or name",
                _ => "\"builtIn\" cannot be changed",
            };
            return Err(Error::new(Why::Args, fault));
        }
    }
    Ok(())
}

fn read_entry<E: Stored>(old: Json, item: Json) -> Result<E, Error> {
    let item = E::merge(old, item).map_err(|fault| Error::new(Why::Wrong, fault))?;
    let mut faults = Vec::new();
    let entry = E::read(item, &mut faults);
    Error::unless_empty(Why::Wrong, faults)?;
    Ok(entry)
}

fn add<E: Stored>(library: &mut Library, mut item: Json) -> Result<(), Error> {
    let kind = E::kind();
    check_marks(&mut item, false, false)?;
    if item.get("id").is_some() {
        return Err(Error::new(Why::Wrong, format!("the id of a new {kind} is made from its name")));
    }
    let Some(Json::Text(name)) = item.get("name") else {
        return Err(Error::new(Why::Wrong, format!("a new {kind} needs a name")));
    };
    let id = E::shelf(library).free_id(name);
    put(&mut item, "id", Json::Text(id));
    let entry: E = read_entry::<E>(E::blank(), item)?;
    if let Some(fault) = entry.missing(library) {
        return Err(Error::new(Why::Wrong, fault));
    }
    E::shelf_mut(library).put_new(entry)
}

fn edit<E: Stored>(library: &mut Library, id: Option<String>, mut item: Json) -> Result<(), Error> {
    let inner = match take(&mut item, "id") {
        Some(Json::Text(inner)) => Some(inner),
        Some(_) => return Err(Error::new(Why::Args, "the id is not a text")),
        None => None,
    };
    let id = match (id, inner) {
        (Some(id), Some(inner)) if id != inner => {
            return Err(Error::new(Why::Args, format!("the ids {id:?} and {inner:?} contradict each other")));
        }
        (Some(id), _) | (None, Some(id)) => id,
        (None, None) => return Err(Error::new(Why::Args, "the id is missing")),
    };
    let shelf = E::shelf(library);
    let old = shelf.own_entry(&id)?.clone();
    check_marks(&mut item, shelf.favourites().contains(&id), shelf.is_shared(&id))?;
    let entry: E = read_entry::<E>(old.write(Form::File), item)?;
    // A look that is gone is said elsewhere, and does not keep the user from changing something else.
    let missing = entry.missing(library);
    if missing.is_some() && missing != old.missing(library) {
        return Err(Error { why: Why::Wrong, faults: missing.into_iter().collect() });
    }
    E::shelf_mut(library).put(entry)
}
