// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places of the ball that are spread along its way.

use super::super::missing;
use super::ball::{Place, lean, settle};
use super::roll::{LOST, Stretch, Touch, Way, reach};
use super::track::Track;
use num::{Error, Result};

impl Stretch {
    /// The places at these parts of the way, from 0 to 1 with both ends. Around a whole ring the last one is the first
    /// again. At a crease the way goes on to the last ball of this part.
    pub fn spread(&self, way: &Way, parts: &[f64]) -> Result<Vec<Place>> {
        let (mut sides, ring) = (way.sides(self.touches), way.ring);
        if let Some(crease) = self.creases.iter().flatten().next() {
            let hidden = self.creases.each_ref().map(|crease| crease.as_ref().map_or(&[][..], |crease| &crease.hidden));
            let places = [hidden[0], &self.places, hidden[1]].concat();
            // Behind a crease the centre goes back, but the place that the ball touches in the bend goes on
            let mut track = Track::new(sides, &places, crease.side, ring);
            let whole = track.lengths[places.len() - 1];
            let mut result = vec![places[0]];
            for part in &parts[1..parts.len() - 1] {
                result.push(track.at(whole * part).ok_or_else(|| Error::broken("a ball is lost in a bend"))?);
            }
            result.push(places[places.len() - 1]);
            return Ok(result);
        }
        // Every step counts what moves most. In a hollow that is a place that the ball touches, on a ridge its centre
        let moved = |[from, to]: [&Place; 2]| {
            let [left, right] = [0, 1].map(|side| (to.touch[side] - from.touch[side]).length());
            [left, right, (to.centre - from.centre).length()]
        };
        let mut lengths = vec![0.0];
        for pair in self.places.windows(2) {
            lengths.push(lengths[lengths.len() - 1] + moved([&pair[0], &pair[1]]).into_iter().fold(0.0, f64::max));
        }
        let whole = lengths[lengths.len() - 1];
        let mut result = vec![self.places[0]];
        for part in &parts[1..parts.len() - 1] {
            let length = whole * part;
            let next = lengths.partition_point(|l| *l <= length).clamp(1, lengths.len() - 1);
            let part = (length - lengths[next - 1]) / (lengths[next] - lengths[next - 1]);
            let (from, to) = (&self.places[next - 1], &self.places[next]);
            let [left, right, centre] = moved([from, to]);
            let side = usize::from(right > left);
            let place = if ring.law.is_some() {
                way.between(&mut sides, [from, to], part)
            } else if matches!(self.touches[side], Touch::Face(_)) && left.max(right) > centre {
                let way = to.touch[side] - from.touch[side];
                let along = way.unit().ok_or_else(|| Error::broken("a ball stands still"))?;
                lean(&mut sides, side, from.touch[side] + way * part, along, reach(ring))
            } else {
                let guess = from.centre + (to.centre - from.centre) * part;
                let along = (to.centre - from.centre).unit().ok_or_else(|| Error::broken("a ball stands still"))?;
                settle(&mut sides, guess, guess, along, reach(ring))
            };
            // The nearest place of a surface stands still where that surface ends, and there the ball finds no rest
            result.push(place.ok_or_else(|| missing(LOST))?);
        }
        result.push(self.places[self.places.len() - 1]);
        Ok(result)
    }
}
