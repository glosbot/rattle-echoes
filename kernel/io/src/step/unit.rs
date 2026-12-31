// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Units. A file says for each of its models in which units its numbers are.

use super::text::{Part, Value, number};
use super::{FAR, Reader};
use crate::Error;
use std::f64::consts::PI;

#[derive(Clone, Copy)]
pub struct Units {
    /// Millimetres in one unit of length.
    pub length: f64,
    /// Radians in one unit of angle. Only cones need it, so a file may lack it.
    pub angle: Option<f64>,
    /// How exact the shapes are, in millimetres; 0 where the file does not say it.
    pub accuracy: f64,
}

impl Units {
    /// For curves on the flat map of a surface: numbers as they are in the file.
    pub fn flat(&self) -> Units {
        Units { length: 1.0, ..*self }
    }

    /// A length more than 0, in millimetres.
    pub fn size(&self, part: &Part, index: usize) -> Result<f64, Error> {
        let length = part.number(index)? * self.length;
        if length > 0.0 && length < FAR {
            Ok(length)
        } else if length > 0.0 {
            Err(part.error(format!("value {} of {} is too large", index + 1, part.kind)))
        } else {
            Err(part.error(format!("value {} of {} should be more than 0", index + 1, part.kind)))
        }
    }
}

/// The units of a context, the last value of a shape representation.
pub fn units(reader: &mut Reader, context: u64) -> Result<Units, Error> {
    let record = reader.record(context)?;
    let Some(part) = record.part("GLOBAL_UNIT_ASSIGNED_CONTEXT") else {
        return Err(record.error("this context has no units"));
    };
    let list = part.references(if record.parts.len() == 1 { 2 } else { 0 })?;
    let (mut length, mut angle) = (None, None);
    for id in list {
        let unit = reader.record(id)?;
        if unit.part("LENGTH_UNIT").is_some() {
            length = Some(size(reader, id, 0)? * 1000.0);
        } else if unit.part("PLANE_ANGLE_UNIT").is_some() {
            angle = Some(size(reader, id, 0)?);
        }
    }
    let Some(length) = length else {
        return Err(part.error("there is no unit of length here"));
    };
    let mut accuracy = 0.0f64;
    if let Some(part) = record.part("GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT") {
        for id in part.references(if record.parts.len() == 1 { 2 } else { 0 })? {
            let measure = reader.record(id)?;
            // Only a hint, so what cannot be understood here counts as not said
            if let Some(part) = measure.part("UNCERTAINTY_MEASURE_WITH_UNIT")
                && let (Some(value), Ok(unit)) = (number(part.value(0)), part.reference(1))
            {
                let value = size(reader, unit, 0).map_or(0.0, |unit| value * unit * 1000.0);
                accuracy = if value.is_finite() { accuracy.max(value) } else { accuracy };
            }
        }
    }
    Ok(Units { length, angle, accuracy })
}

/// Metres or radians in a unit.
pub(super) fn size(reader: &mut Reader, id: u64, depth: usize) -> Result<f64, Error> {
    let record = reader.record(id)?;
    if let Some(part) = record.part("SI_UNIT") {
        let factor = match part.value(0) {
            Value::Missing => 1.0,
            Value::Word("MILLI") => 1e-3,
            Value::Word("CENTI") => 1e-2,
            Value::Word("DECI") => 1e-1,
            Value::Word("KILO") => 1e3,
            Value::Word("MICRO") => 1e-6,
            Value::Word("NANO") => 1e-9,
            _ => return Err(part.error("this size of unit is not known")),
        };
        return match part.value(1) {
            Value::Word("METRE" | "RADIAN") => Ok(factor),
            _ => Err(part.error("this unit is not known")),
        };
    }
    // Such as an inch: 25.4 of another unit
    let Some(part) = record.part("CONVERSION_BASED_UNIT") else {
        return Err(record.error("this unit is not known"));
    };
    if depth > 5 {
        return Err(part.error("this unit is explained by itself"));
    }
    let measure = reader.record(part.reference(1)?)?;
    let values = &measure
        .parts
        .iter()
        .find(|p| p.count() >= 2)
        .ok_or_else(|| measure.error("this should be a number with a unit"))?;
    let count = number(values.value(0))
        .filter(|n| *n > 0.0)
        .ok_or_else(|| values.error("this should be a number with a unit"))?;
    let other = values.reference(1)?;
    let factor = count * size(reader, other, depth + 1)?;
    // Degrees are written with ten digits or so
    let degree = PI / 180.0;
    Ok(if (factor / degree - 1.0).abs() < 1e-6 { degree } else { factor })
}
