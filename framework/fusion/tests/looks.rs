// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Looks and materials with the small library of the crate `material`.

#[path = "path/boxes.rs"]
mod boxes;
#[path = "looks/copies.rs"]
mod copies;
#[path = "looks/every.rs"]
mod every;
#[path = "looks/library.rs"]
mod library;
#[path = "looks/pictures.rs"]
mod pictures;
#[path = "looks/wearing.rs"]
mod wearing;

use boxes::Boxes;
use fusion::*;
use material::Library;
use std::rc::Rc;

fn app() -> App {
    let library = Library::plain().expect("the library is in order");
    App::new(Rc::new(Boxes)).with_library(library)
}

/// A look of Fusion's library.
fn library_look(app: &App, name: &str) -> Result<Appearance> {
    let library = Application::get(app)?.material_libraries()?.item(0)?;
    Ok(library.appearances()?.item_by_name(name)?.expect("a library answers with a look or with an error"))
}

fn own_looks(app: &App) -> Result<Appearances> {
    app.root()?.parent_design()?.appearances()
}

/// The property with this id as its own class.
fn property<T: Object>(properties: &Properties, id: &str) -> Result<T> {
    let property = properties.item_by_id(id)?.unwrap_or_else(|| panic!("no property {id}"));
    Ok(T::cast(property.base()).unwrap_or_else(|| panic!("{id} is a {}", property.base().class().name)))
}

fn rgba(color: &Color) -> Result<[i64; 4]> {
    Ok([color.red()?, color.green()?, color.blue()?, color.opacity()?])
}

/// The text of a refusal.
fn refusal<T: std::fmt::Debug>(done: Result<T>) -> String {
    let error = done.expect_err("this is refused");
    assert_eq!(error.fault, Fault::Refused, "{error:?}");
    error.text
}
