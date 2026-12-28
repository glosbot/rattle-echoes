// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What each address gives.

use crate::examples;
use crate::files::FILES;
use crate::serve::Request;
use crate::work::Work;
use io::json::Json;
use std::sync::Arc;

/// What goes back to the browser.
#[derive(Debug)]
pub(crate) struct Answer {
    pub status: u16,
    /// Its media type.
    pub kind: &'static str,
    pub body: Vec<u8>,
    /// The name under which the browser saves it, if it is to be saved.
    pub name: Option<String>,
}

impl Answer {
    pub fn text(status: u16, text: &str) -> Answer {
        Answer { status, kind: "text/plain; charset=utf-8", body: text.as_bytes().to_vec(), name: None }
    }

    fn json(value: &Json) -> Answer {
        match value.write() {
            Ok(text) => Answer { status: 200, kind: "application/json", body: text.into_bytes(), name: None },
            Err(error) => Answer::text(500, &error.to_string()),
        }
    }
}

pub(crate) fn answer(request: &Request, work: &Arc<Work>) -> Answer {
    let path = request.path.split('?').next().unwrap_or_default();
    match (request.method.as_str(), path) {
        ("GET", "/designs") => Answer::json(&work.designs()),
        ("GET", "/state") => Answer::json(&work.state()),
        ("POST", "/build") => {
            match order(&request.body).and_then(|(design, values)| Work::start(work, &design, values)) {
                Ok(()) => Answer::json(&work.state()),
                Err(why) => Answer::text(409, &why),
            }
        }
        ("GET", _) => match FILES.iter().find(|(name, ..)| *name == path) {
            Some((_, kind, text)) => Answer { status: 200, kind, body: text.as_bytes().to_vec(), name: None },
            None => {
                let found = work.file(path).or_else(|| examples::picture(path));
                found.unwrap_or_else(|| Answer::text(404, "there is nothing here"))
            }
        },
        _ => Answer::text(405, "this cannot be done here"),
    }
}

/// The design that is to be built, and what was chosen, as `maker` takes it: NAME=VALUE.
fn order(body: &[u8]) -> Result<(String, Vec<String>), String> {
    let order = Json::read(body).map_err(|error| error.to_string())?;
    let design = order.get("design").and_then(Json::as_text).ok_or("no design is named")?;
    let Some(Json::Object(values)) = order.get("values") else { return Err("there are no values".to_string()) };
    let word = |(name, value): &(String, Json)| match value.as_text() {
        Some(text) => Ok(format!("{name}={text}")),
        None => value.write().map(|text| format!("{name}={text}")).map_err(|error| error.to_string()),
    };
    Ok((design.to_string(), values.iter().map(word).collect::<Result<_, _>>()?))
}
