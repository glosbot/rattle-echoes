// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the service does with the user's lists: `service/requests.rs`. A program that has schemas for the requests and the
//! answers can run the same tests with a `has_the_form` of its own.

mod common;
#[path = "service/requests.rs"]
mod requests;

use io::json::Json;

/// The fields that every request, every list and every error has.
fn has_the_form(form: &str, value: &Json) {
    let needed: &[&str] = match form {
        "materials#list" => &["revision", "materials"],
        "looks#list" => &["revision", "looks"],
        "stock#list" => &["stock"],
        "error" => &["error"],
        _ if form.ends_with("#change") => &["op"],
        _ => panic!("there is no form {form}"),
    };
    assert!(needed.iter().all(|field| value.get(field).is_some()), "{value:?} has not the form {form}");
    if let Some(error) = value.get("error") {
        assert!(matches!((error.get("code"), error.get("message")), (Some(Json::Text(_)), Some(Json::Text(_)))));
    }
}
