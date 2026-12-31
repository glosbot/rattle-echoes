// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A value for places all over a body.

use crate::{Spot, Subject};
use num::Result;

/// What was read in one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The place.
    pub spot: Spot,
    /// The value there.
    pub value: f64,
}

/// A value in places spread over a body.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Map {
    /// One for each place that has a value, in the order of the faces.
    pub readings: Vec<Reading>,
    /// The area without a value, in mm².
    pub without: f64,
}

impl Subject<'_> {
    /// Reads a value in places about `spacing` millimetres from each other, on all faces or on some. Where `value` has
    /// none (`None`), the place is left out and its area is counted. Errors as for [`Subject::spots`].
    pub fn map(
        &self,
        spacing: f64,
        faces: Option<&[u32]>,
        value: impl Fn(&Spot) -> Result<Option<f64>>,
    ) -> Result<Map> {
        let mut map = Map::default();
        for spot in self.spots(spacing, faces)? {
            match value(&spot)? {
                Some(value) => map.readings.push(Reading { spot, value }),
                None => map.without += spot.area,
            }
        }
        Ok(map)
    }
}

impl Map {
    /// The place with the smallest value; the first of equal ones. `None` for an empty map.
    pub fn least(&self) -> Option<&Reading> {
        self.readings.iter().min_by(|a, b| a.value.total_cmp(&b.value))
    }

    /// The place with the largest value; the first of equal ones. `None` for an empty map.
    pub fn most(&self) -> Option<&Reading> {
        self.readings.iter().rev().max_by(|a, b| a.value.total_cmp(&b.value))
    }

    /// The area of all places that have a value, in mm².
    pub fn area(&self) -> f64 {
        self.readings.iter().map(|reading| reading.spot.area).sum()
    }

    /// The mean over the area. `None` for an empty map.
    pub fn mean(&self) -> Option<f64> {
        let area = self.area();
        (area > 0.0).then(|| self.readings.iter().map(|reading| reading.value * reading.spot.area).sum::<f64>() / area)
    }

    /// The area on which the value lies from `low` on and below `high`, in mm².
    pub fn area_between(&self, low: f64, high: f64) -> f64 {
        let within = self.readings.iter().filter(|reading| reading.value >= low && reading.value < high);
        within.map(|reading| reading.spot.area).sum()
    }

    /// The places with the smallest values, `count` at the most, the smallest first. No two of them are closer than
    /// `apart`, in millimetres: so one bad corner does not fill the whole list.
    pub fn smallest(&self, count: usize, apart: f64) -> Vec<Reading> {
        self.chosen(count, apart, |value| value)
    }

    /// The same for the largest values, the largest first.
    pub fn largest(&self, count: usize, apart: f64) -> Vec<Reading> {
        self.chosen(count, apart, |value| -value)
    }

    fn chosen(&self, count: usize, apart: f64, rank: impl Fn(f64) -> f64) -> Vec<Reading> {
        let mut order: Vec<&Reading> = self.readings.iter().collect();
        order.sort_by(|a, b| rank(a.value).total_cmp(&rank(b.value)));
        let mut chosen: Vec<Reading> = Vec::new();
        for reading in order {
            if chosen.len() >= count {
                break;
            }
            if chosen.iter().all(|other| (other.spot.point - reading.spot.point).length() >= apart) {
                chosen.push(*reading);
            }
        }
        chosen
    }
}
