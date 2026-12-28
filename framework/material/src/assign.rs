// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is set on a part: a material, a look, or both.

use crate::error::{Error, Why};
use crate::fields::Fields;
use crate::layout::{lay_out, text_or_null};
use io::json::Json;

/// What an assignment is put on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    /// A component, by its name: every place where it stands.
    Component,
    /// One place of a component, by its path. It takes a look, but no material.
    Occurrence,
    /// One body, by its id.
    Body,
    /// One face of a body. It takes a look, but no material.
    Face,
}

impl On {
    const ALL: [On; 4] = [On::Component, On::Occurrence, On::Body, On::Face];

    /// The word in a file.
    pub fn key(self) -> &'static str {
        match self {
            On::Component => "component",
            On::Occurrence => "occurrence",
            On::Body => "body",
            On::Face => "face",
        }
    }
}

/// How a face is found again after a build, which gives every face another number.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// The kind of its surface, in the words of whoever finds the face again.
    pub kind: String,
    /// A point on it, in millimetres and in the coordinates of the document.
    pub point: [f64; 3],
}

/// A material or a look, or both, on a part of a document.
#[derive(Clone, Debug, PartialEq)]
pub struct Assignment {
    /// The kind of the part.
    pub on: On,
    /// The name of the component, the path of the occurrence, or the id of the body, also for a face.
    pub id: String,
    /// The face, exactly when `on` is a face.
    pub face: Option<Spot>,
    /// The id of a material.
    pub material: Option<String>,
    /// The id of a look.
    pub look: Option<String>,
    /// The last build has no such part. `Assigned::user` works it out; what is written here counts for nothing else.
    pub lost: bool,
}

impl Assignment {
    /// Reads one JSON object. The error names every fault.
    pub fn read(text: &str) -> Result<Assignment, Error> {
        let value = Json::read(text.as_bytes()).map_err(|fault| Error::new(Why::Json, fault.to_string()))?;
        let mut faults = Vec::new();
        let mut fields = Fields::open("the assignment".to_string(), value, &mut faults);
        let key = fields.text("on");
        let on = On::ALL.into_iter().find(|on| on.key() == key);
        if on.is_none() {
            fields.fault("\"on\" is not component, occurrence, body or face");
        }
        let id = fields.text("id");
        if id.is_empty() {
            fields.fault("the id is empty");
        }
        let face = fields.need_inner("face").map(|mut inner| {
            let kind = inner.text("kind");
            let values = inner.list("point").unwrap_or_default();
            let numbers = values.iter().filter_map(|value| match value {
                Json::Number(number) => Some(*number),
                _ => None,
            });
            let point = <[f64; 3]>::try_from(numbers.collect::<Vec<f64>>()).ok().filter(|_| values.len() == 3);
            if point.is_none() {
                inner.fault("the point has not three numbers");
            }
            inner.close();
            Spot { kind, point: point.unwrap_or([0.0; 3]) }
        });
        let mut id_or_null = |key: &str| match fields.need(key) {
            None | Some(Json::Null) => None,
            Some(Json::Text(id)) => Some(id),
            Some(_) => {
                fields.fault(&format!("{key:?} is not a text"));
                None
            }
        };
        let (material, look) = (id_or_null("material"), id_or_null("look"));
        let lost = fields.maybe_bool("lost").unwrap_or(false);
        if on.is_some() && face.is_some() != (on == Some(On::Face)) {
            fields.fault("a face needs its kind and point, and nothing else has them");
        }
        if material.is_some() && matches!(on, Some(On::Face | On::Occurrence)) {
            fields.fault("a material goes on a component or a body");
        }
        fields.close();
        Error::unless_empty(Why::Args, faults)?;
        Ok(Assignment { on: on.unwrap_or(On::Body), id, face, material, look, lost })
    }

    /// The JSON object that `read` takes.
    pub fn write(&self) -> String {
        let face = self.face.as_ref().map_or(Json::Null, |face| {
            let point = face.point.iter().map(|number| Json::Number(*number)).collect();
            Json::object(vec![("kind", Json::text(&face.kind)), ("point", Json::List(point))])
        });
        let mut fields = vec![
            ("on", Json::text(self.on.key())),
            ("id", Json::text(&self.id)),
            ("face", face),
            ("material", text_or_null(&self.material)),
            ("look", text_or_null(&self.look)),
        ];
        if self.lost {
            fields.push(("lost", Json::Bool(true)));
        }
        lay_out(&Json::object(fields))
    }
}
