// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Numbers with units, as materials and properties have them.

use super::super::Reader;
use super::super::extra::Value;
use super::super::text::{Record, Value as Field, number, reference};
use crate::Error;

/// Units are made of others only so deep.
const DEPTH: usize = 6;

/// A unit as a factor to metres and kilograms.
#[derive(Clone, Copy, Debug)]
pub struct Unit {
    /// How many of the metric base units one of this unit is.
    pub factor: f64,
    /// The powers of metre and kilogram; `None` where the unit has something else in it.
    pub powers: Option<[i32; 2]>,
    /// The powers of gram and metre as OpenCascade writes them for a density, which no density has: 3 and 2.
    pub odd_density: bool,
}

const UNKNOWN: Unit = Unit { factor: 1.0, powers: None, odd_density: false };

/// The unit of a record.
pub fn unit(reader: &mut Reader, id: u64, depth: usize) -> Result<Unit, Error> {
    let record = reader.record(id)?;
    if depth > DEPTH {
        return Err(record.error("this unit is explained by itself"));
    }
    if let Some(part) = record.part("SI_UNIT") {
        let factor = match part.value(0) {
            Field::Missing => 1.0,
            Field::Word("NANO") => 1e-9,
            Field::Word("MICRO") => 1e-6,
            Field::Word("MILLI") => 1e-3,
            Field::Word("CENTI") => 1e-2,
            Field::Word("DECI") => 1e-1,
            Field::Word("KILO") => 1e3,
            Field::Word("MEGA") => 1e6,
            _ => return Ok(UNKNOWN),
        };
        return Ok(match part.value(1) {
            Field::Word("METRE") => Unit { factor, powers: Some([1, 0]), odd_density: false },
            // The base unit of mass is the kilogram
            Field::Word("GRAM") => Unit { factor: factor * 1e-3, powers: Some([0, 1]), odd_density: false },
            _ => UNKNOWN,
        });
    }
    if let Some(part) = record.part("CONVERSION_BASED_UNIT") {
        let measure = reader.record(part.reference(1)?)?;
        let values = measure.parts.iter().find(|p| p.count() >= 2);
        let values = values.ok_or_else(|| measure.error("this should be a number with a unit"))?;
        let count = number(values.value(0)).filter(|n| *n > 0.0);
        let count = count.ok_or_else(|| values.error("this should be a number with a unit"))?;
        let other = unit(reader, values.reference(1)?, depth + 1)?;
        return Ok(Unit { factor: count * other.factor, ..other });
    }
    if let Some(part) = record.part("DERIVED_UNIT") {
        let mut result = Unit { factor: 1.0, powers: Some([0, 0]), odd_density: false };
        let mut pieces = Vec::new();
        for id in part.references(0)? {
            let element = reader.record(id)?;
            let Some(element_part) = element.part("DERIVED_UNIT_ELEMENT") else {
                return Err(element.error("this should be a DERIVED_UNIT_ELEMENT"));
            };
            let power = element_part.number(1)?;
            if power.abs() > 12.0 {
                return Err(element_part.error("this power of a unit is too large"));
            }
            let base = unit(reader, element_part.reference(0)?, depth + 1)?;
            result.factor *= base.factor.powf(power);
            pieces.push((base.powers, base.factor, power));
            result.powers = match (result.powers, base.powers) {
                (Some(a), Some(b)) if power == power.round() => {
                    let power = power as i32;
                    Some([a[0].saturating_add(b[0] * power), a[1].saturating_add(b[1] * power)])
                }
                _ => None,
            };
        }
        // Gram to the third and centimetre to the second
        result.odd_density = matches!(pieces[..], [(Some([0, 1]), mass, m), (Some([1, 0]), length, l)]
            if mass == 1e-3 && length == 1e-2 && m == 3.0 && l == 2.0);
        return Ok(result);
    }
    Ok(UNKNOWN)
}

/// A MEASURE_REPRESENTATION_ITEM, also as one of several kinds of a record: its number and its unit.
pub fn measure(reader: &mut Reader, record: &Record) -> Result<(f64, Option<Unit>), Error> {
    let part = record
        .part("MEASURE_WITH_UNIT")
        .or(record.part("MEASURE_REPRESENTATION_ITEM"))
        .ok_or_else(|| record.error("this should be a number with a unit"))?;
    // Alone it has the name before the number
    let at = part.count().saturating_sub(2);
    let value = number(part.value(at)).ok_or_else(|| part.error("this should be a number"))?;
    let unit = match reference(part.value(at + 1)) {
        Some(id) => Some(unit(reader, id, 0)?),
        None => None,
    };
    Ok((value, unit))
}

/// A number in millimetres, where its unit is one of length, area or volume.
pub fn value(number: f64, unit: Option<Unit>) -> Result<Value, &'static str> {
    let Some(Unit { factor, powers: Some(powers), .. }) = unit else {
        return Ok(Value::Number(number));
    };
    let result = match powers {
        [1, 0] => Value::Length(number * exact(factor * 1e3)),
        [2, 0] => Value::Area(number * exact(factor * 1e6)),
        [3, 0] => Value::Volume(number * exact(factor * 1e9)),
        _ => return Ok(Value::Number(number)),
    };
    let fine = matches!(result, Value::Length(x) | Value::Area(x) | Value::Volume(x) if x.is_finite());
    if fine { Ok(result) } else { Err("this number is too large") }
}

/// A factor between units without the last digit that products of powers of ten get: 1 for 0.001 squared times a
/// million.
fn exact(factor: f64) -> f64 {
    let short: f64 = format!("{factor:.13e}").parse().unwrap_or(factor);
    if (factor - short).abs() <= factor.abs() * 1e-14 { short } else { factor }
}

/// A density in grams per cubic centimetre; `None` for a unit that is not one of density.
pub fn density(number: f64, unit: Option<Unit>) -> Option<f64> {
    let unit = unit?;
    if unit.odd_density {
        return Some(number);
    }
    let result = (unit.powers == Some([-3, 1])).then(|| number * exact(unit.factor * 1e-3))?;
    (result > 0.0 && result.is_finite()).then_some(result)
}
