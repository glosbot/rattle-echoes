// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::table::table;
use crate::table::{Class, call, get, number};
use crate::{
    BASE, Base, Design, Error, Feature, FusionUnitsManager, Give, Item, Materials, Object, Result, Take, Timeline,
    TimelineGroup, TimelineObject, UnitsManager, Value,
};
use design::{Unit, UnitFrom};

impl Feature {
    /// Whether it stands in the history without doing anything.
    pub fn is_suppressed(&self) -> Result<bool> {
        let id = self.feature_id()?;
        self.app()?.read(|session| Ok(session.feature(id)?.suppressed))
    }

    /// Takes back what it did, or does it again. That happens at once, not with `Design::compute_all`.
    pub fn set_is_suppressed(&self, is_suppressed: bool) -> Result<()> {
        let id = self.feature_id()?;
        self.app()?.change(|session| session.suppress(id, is_suppressed))
    }
}

impl Timeline {
    /// How many steps are done. `count` also counts those after the marker; nothing can be done with them until the
    /// marker has passed them again.
    pub fn marker_position(&self) -> Result<i64> {
        self.app()?.read(|session| Ok(session.marker() as i64))
    }

    /// Takes back everything that a step has made. A body that no step has made stays.
    pub fn move_to_beginning(&self) -> Result<bool> {
        self.app()?.change(|session| session.move_marker(0))?;
        Ok(true)
    }

    /// Deletes for good what the marker has not reached.
    pub fn delete_all_after_marker(&self) -> Result<bool> {
        self.app()?.change(|session| session.delete_after_marker())?;
        Ok(true)
    }
}

impl TimelineGroup {
    /// How many there are.
    pub fn count(&self) -> Result<i64> {
        let id = self.group_id()?;
        let steps =
            |session: &design::Session| session.history().iter().filter(|entry| entry.group == Some(id)).count();
        self.app()?.read(|session| Ok(steps(session) as i64))
    }
}

impl TimelineObject {
    /// Its place in the timeline, from 0.
    pub fn index(&self) -> Result<i64> {
        let thing = self.step()?;
        let index = self.app()?.read(|session| Ok(session.history().iter().position(|entry| entry.thing == thing)))?;
        // Fusion's number for what is not in the history.
        Ok(index.map_or(-1, |index| index as i64))
    }
}

impl Design {
    /// Makes the root the component that new things come into.
    pub fn activate_root_component(&self) -> Result<bool> {
        self.app()?.change(|session| {
            session.active = session.root();
            Ok(true)
        })
    }

    /// No step waits here: each is done when it is added, and undone when it is suppressed. But what was moved without a
    /// snapshot goes back.
    pub fn compute_all(&self) -> Result<bool> {
        self.app()?.change(|session| session.undo_moves()).map(|()| true)
    }

    /// What a token stands for, or nothing when it was deleted. Fusion can give several: pieces of a face that was split.
    pub fn find_entity_by_token(&self, entity_token: &str) -> Result<Vec<Base>> {
        let Some(token) = self.app()?.token_of_here(entity_token) else {
            return Ok(Vec::new());
        };
        if let Some(parts) = self.parts_by_token(token)? {
            return Ok(parts);
        }
        let thing = self.app()?.read(|session| Ok(session.find(token)))?;
        thing.map(|thing| self.object_of(thing)).into_iter().collect()
    }

    /// The kept places of the components.
    pub fn snapshots(&self) -> Result<Snapshots> {
        self.whole()
    }

    /// The materials that the design uses.
    pub fn materials(&self) -> Result<Materials> {
        self.whole()
    }
}

class!(
    /// Places of parts that were kept in the history.
    Snapshots: Base, SNAPSHOTS
);

pub static SNAPSHOTS: Class = table!(
    fusion,
    "Snapshots",
    Some(&BASE),
    &[
        call("add", &[], |o, _| Snapshots::of(o).add().give()),
        get("hasPendingSnapshot", |o| Snapshots::of(o).has_pending_snapshot().give())
    ]
);

impl Snapshots {
    /// Refused when nothing was moved.
    pub fn add(&self) -> Result<Snapshot> {
        let id = self.app()?.change(|session| session.add_snapshot())?;
        self.other(Item::Snapshot(id))
    }

    /// Whether an occurrence was moved by hand since the last snapshot.
    pub fn has_pending_snapshot(&self) -> Result<bool> {
        self.app()?.read(|session| Ok(!session.moved_by_hand().is_empty()))
    }
}

class!(Snapshot: Base, SNAPSHOT);

pub static SNAPSHOT: Class = table!(fusion, "Snapshot", Some(&BASE), &[]);

impl UnitsManager {
    /// The unit in which lengths are shown, like `mm`.
    pub fn default_length_units(&self) -> Result<String> {
        self.app()?.change(|session| {
            session.unit_decides("which the design asks for");
            Ok(session.length_unit.name.to_string())
        })
    }
}

impl FusionUnitsManager {
    /// The unit in which lengths are shown.
    pub fn distance_display_units(&self) -> Result<DistanceUnits> {
        let name = self.default_length_units()?;
        let number = DISTANCES.iter().position(|unit| *unit == name);
        DistanceUnits::take(&Value::Int(number.map_or(-1, |number| number as i64)))
    }

    /// Sets the unit in which lengths are shown.
    pub fn set_distance_display_units(&self, distance_display_units: DistanceUnits) -> Result<()> {
        let Value::Int(number) = distance_display_units.give()? else {
            return Err(self.strange());
        };
        self.app()?.change(|session| {
            session.length_unit = Unit::named(DISTANCES[number as usize])?;
            session.unit_from = UnitFrom::Design;
            Ok(())
        })
    }
}

/// The names of `DistanceUnits`, by their numbers.
const DISTANCES: [&str; 11] = ["mm", "cm", "m", "in", "ft", "yd", "micron", "hm", "mi", "mil", "nauticalMile"];

numbers!(
    DistanceUnits, DISTANCE_UNITS, fusion {
        MillimeterDistanceUnits = 0,
        CentimeterDistanceUnits = 1,
        MeterDistanceUnits = 2,
        InchDistanceUnits = 3,
        FootDistanceUnits = 4,
        YardDistanceUnits = 5,
        MicronDistanceUnits = 6,
        HectometerDistanceUnits = 7,
        MileDistanceUnits = 8,
        MilDistanceUnits = 9,
        NauticalMileDistanceUnits = 10,
    }
);
