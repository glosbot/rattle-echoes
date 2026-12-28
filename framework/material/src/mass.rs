// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What bodies weigh. A mass is known only when the volume and the density are.

use crate::entry::{Sourced, Status};
use crate::layout::lay_out;
use crate::material::{Material, Property};
use io::json::Json;

/// The mass of the earth in grams. A body that comes out heavier has a wrong density or a wrong volume. The limit also
/// keeps every sum finite.
const HEAVIEST: f64 = 6e27;

/// The mass of a body in grams, or the reason why it is unknown. `volume` is in cubic millimetres; a body that is not
/// closed has none.
pub fn mass(volume: Option<f64>, material: Option<&Material>) -> Result<Sourced<f64>, String> {
    let Some(material) = material else { return Err("it has no material".to_string()) };
    let (name, density) = (&material.head.name, material.get(Property::Density));
    let (Some(value), Some(source)) = (density.value, &density.source) else {
        return Err(format!("the density of {name} is unknown"));
    };
    let Some(volume) = volume.filter(|volume| volume.is_finite() && *volume > 0.0) else {
        return Err("it has no closed volume".to_string());
    };
    let grams = volume / 1000.0 * value;
    if grams > HEAVIEST {
        return Err(format!("with the density of {name} it would be heavier than the earth"));
    }
    Ok(Sourced {
        value: Some(grams),
        status: if density.status == Status::Provisional { Status::Provisional } else { Status::Derived },
        source: Some(format!("volume times density of {name}: {source}")),
        note: density.note.clone(),
    })
}

/// The mass of one body as JSON: `value`, `unit`, `status`, `source` and `note`.
pub fn write_mass(mass: &Sourced<f64>) -> String {
    lay_out(&to_json(mass))
}

fn to_json(mass: &Sourced<f64>) -> Json {
    mass.write(Some("g"), |value| Json::Number(*value))
}

/// One body for the sum.
#[derive(Clone, Debug)]
pub struct Weighed<'a> {
    /// The id of the body.
    pub body: &'a str,
    /// What `mass` gave.
    pub mass: Result<Sourced<f64>, String>,
    /// The centre of its volume in the coordinates of the document, in millimetres.
    pub centroid: Option<[f64; 3]>,
}

/// The mass of several bodies together.
#[derive(Clone, Debug, PartialEq)]
pub struct Total {
    /// Nothing as soon as the mass of one body is unknown. It is never the sum of the others.
    pub total: Option<Sourced<f64>>,
    /// The centre of mass, in millimetres. Nothing without a total, or when a body has no centroid.
    pub center: Option<[f64; 3]>,
    /// The bodies without a mass, each with the reason.
    pub unknown: Vec<(String, String)>,
}

impl Total {
    /// Adds the bodies up. Without any body there is no total.
    pub fn of(bodies: &[Weighed<'_>]) -> Total {
        let mut unknown = Vec::new();
        let mut known = Vec::new();
        for one in bodies {
            match &one.mass {
                Ok(mass) => match mass.value {
                    Some(value) => known.push((value, mass, one.centroid)),
                    None => unknown.push((one.body.to_string(), "its mass is unknown".to_string())),
                },
                Err(reason) => unknown.push((one.body.to_string(), reason.clone())),
            }
        }
        if known.is_empty() || !unknown.is_empty() {
            return Total { total: None, center: None, unknown };
        }
        let sum: f64 = known.iter().map(|(value, _, _)| value).sum();
        let is_provisional = known.iter().any(|(_, mass, _)| mass.status == Status::Provisional);
        let total = match known.as_slice() {
            [(_, only, _)] => (*only).clone(),
            _ => Sourced {
                value: Some(sum),
                status: if is_provisional { Status::Provisional } else { Status::Derived },
                source: Some(format!("sum of the masses of {} bodies", known.len())),
                note: None,
            },
        };
        let mut center = Some([0.0; 3]);
        for (value, _, centroid) in &known {
            center = match (center, centroid) {
                (Some(so_far), Some(at)) => Some([0, 1, 2].map(|axis| so_far[axis] + value * at[axis] / sum)),
                _ => None,
            };
        }
        Total { total: Some(total), center, unknown }
    }

    /// The same as JSON: `total`, `center` and `unknown`, a list of `body` and `reason`.
    pub fn write(&self) -> String {
        let center = |at: &[f64; 3]| Json::List(at.iter().map(|number| Json::Number(*number)).collect());
        let unknown = self
            .unknown
            .iter()
            .map(|(body, reason)| Json::object(vec![("body", Json::text(body)), ("reason", Json::text(reason))]));
        let fields = vec![
            ("total", self.total.as_ref().map_or(Json::Null, to_json)),
            ("center", self.center.as_ref().map_or(Json::Null, center)),
            ("unknown", Json::List(unknown.collect())),
        ];
        lay_out(&Json::object(fields))
    }
}
