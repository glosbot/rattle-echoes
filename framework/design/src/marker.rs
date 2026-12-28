// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Going back and forward in the history. Nothing is worked out again for this: every step has kept how the bodies were
//! before and after it.
//!
//! The lists of a component always say what is in it at the marker, also while the component itself is not there. A thing
//! is alive when it is in the list of a component that is alive.

use crate::{ComponentId, OccurrenceId, Session, SketchId, Thing};
use num::{Error, Result};

impl Session {
    /// How many entries of the history are done: all, unless `move_marker` went back.
    pub fn marker(&self) -> usize {
        self.marker
    }

    /// Goes back or forward in the history until this many entries are done. What comes later is still in the history,
    /// but cannot be found or used, as if it was deleted. What is made now goes in front of it.
    ///
    /// A step cannot be brought back when one of its bodies is not as the step has found it then: it would have to be
    /// worked out again. Then the marker stays where it was.
    pub fn move_marker(&mut self, done: usize) -> Result<()> {
        if done > self.history.len() {
            return Err(Error::argument(format!("the history has only {} entries", self.history.len())));
        }
        self.close_step();
        while self.marker > done {
            self.go_back()?;
        }
        let start = self.marker;
        let forward = self.go_forward(done);
        if forward.is_err() {
            while self.marker > start {
                self.go_back()?;
            }
        }
        forward
    }

    /// Deletes for good what comes after the marker, with the parameters of its dimensions.
    pub fn delete_after_marker(&mut self) -> Result<()> {
        let later = self.history[self.marker..].iter();
        let sketch = |thing| if let Thing::Sketch(id) = thing { Some(id) } else { None };
        let sketches: Vec<SketchId> = later.filter_map(|entry| sketch(entry.thing)).collect();
        self.forget_dimensions(&sketches)?;
        for entry in self.history.split_off(self.marker) {
            if let Thing::Feature(id) = entry.thing {
                self.features[id.0 as usize].changes = Vec::new();
            }
        }
        self.forget_unused();
        Ok(())
    }

    fn go_back(&mut self) -> Result<()> {
        self.marker -= 1;
        let thing = self.history[self.marker].thing;
        let at_home = self.component(self.home(thing)).is_ok();
        match thing {
            Thing::Joint(id) if at_home => return self.remove_joint(id),
            // It keeps what it holds, and comes back with its component.
            Thing::Joint(_) => return Ok(()),
            Thing::Feature(id) if !self.features[id.0 as usize].suppressed => self.take_shapes_back(id),
            Thing::Snapshot(id) => self.pass_snapshot(id, false),
            _ => {}
        }
        self.put(thing, false);
        if let Thing::Occurrence(_) = thing {
            self.forget_unused();
        }
        Ok(())
    }

    fn go_forward(&mut self, done: usize) -> Result<()> {
        if self.marker == done {
            return Ok(());
        }
        while self.marker < done {
            let thing = self.history[self.marker].thing;
            let home = self.home(thing);
            let at_home = self.component(home).is_ok();
            match thing {
                Thing::Joint(id) if at_home => self.restore_joint(id)?,
                Thing::Joint(id) if !self.components[home.0 as usize].joints.contains(&id) => {
                    return Err(Error::missing("bringing back a joint before the component in which it is", "design"));
                }
                Thing::Joint(_) => {}
                Thing::Feature(id) if !self.features[id.0 as usize].suppressed => self.bring_shapes_back(id)?,
                Thing::Snapshot(id) => self.pass_snapshot(id, true),
                _ => {}
            }
            self.put(thing, true);
            if let Thing::Occurrence(id) = thing {
                self.revive(id);
            }
            self.marker += 1;
        }
        // Parameters may have changed while their sketches were not there.
        self.solve_changed()
    }

    /// Brings the component of an occurrence that is there again back too, with everything in it.
    fn revive(&mut self, id: OccurrenceId) {
        let mut next = vec![id];
        while let Some(id) = next.pop() {
            let component = self.occurrences[id.0 as usize].component;
            let node = &mut self.components[component.0 as usize];
            if !self.occurrences[id.0 as usize].alive || std::mem::replace(&mut node.alive, true) {
                continue;
            }
            next.extend(&node.occurrences);
            let things: Vec<Thing> = (node.occurrences.iter().map(|id| Thing::Occurrence(*id)))
                .chain(node.bodies.iter().map(|id| Thing::Body(*id)))
                .chain(node.origin_planes.iter().chain(&node.planes).map(|id| Thing::Plane(*id)))
                .chain(node.origin_axes.iter().chain(&node.axes).map(|id| Thing::Axis(*id)))
                .chain([node.origin_point].iter().chain(&node.points).map(|id| Thing::Point(*id)))
                .chain(node.sketches.iter().map(|id| Thing::Sketch(*id)))
                .chain(node.features.iter().map(|id| Thing::Feature(*id)))
                .chain(node.joints.iter().map(|id| Thing::Joint(*id)))
                .chain(node.canvases.iter().map(|id| Thing::Canvas(*id)))
                .collect();
            things.into_iter().for_each(|thing| self.set_alive(thing, true));
        }
    }

    /// Puts a thing into the list of its component or takes it out. Lists are in the order in which things were made.
    pub(crate) fn put(&mut self, thing: Thing, inside: bool) {
        fn change<T: Copy + Ord>(list: &mut Vec<T>, id: T, inside: bool) {
            match list.binary_search(&id) {
                Err(place) if inside => list.insert(place, id),
                Ok(place) if !inside => drop(list.remove(place)),
                _ => {}
            }
        }
        let home = self.home(thing);
        let node = &mut self.components[home.0 as usize];
        match thing {
            Thing::Design | Thing::Component(_) => return,
            Thing::Snapshot(_) => {}
            Thing::Occurrence(id) => change(&mut node.occurrences, id, inside),
            Thing::Body(id) => change(&mut node.bodies, id, inside),
            Thing::Plane(id) => change(&mut node.planes, id, inside),
            Thing::Axis(id) => change(&mut node.axes, id, inside),
            Thing::Point(id) => change(&mut node.points, id, inside),
            Thing::Sketch(id) => change(&mut node.sketches, id, inside),
            Thing::Feature(id) => change(&mut node.features, id, inside),
            Thing::Joint(id) => change(&mut node.joints, id, inside),
            Thing::Canvas(id) => change(&mut node.canvases, id, inside),
        }
        let alive = inside && node.alive;
        self.set_alive(thing, alive);
    }

    fn set_alive(&mut self, thing: Thing, alive: bool) {
        match thing {
            Thing::Design => {}
            Thing::Component(id) => self.components[id.0 as usize].alive = alive,
            Thing::Occurrence(id) => self.occurrences[id.0 as usize].alive = alive,
            Thing::Body(id) => self.bodies[id.0 as usize].alive = alive,
            Thing::Plane(id) => self.planes[id.0 as usize].alive = alive,
            Thing::Axis(id) => self.axes[id.0 as usize].alive = alive,
            Thing::Point(id) => self.points[id.0 as usize].alive = alive,
            Thing::Sketch(id) => self.sketches[id.0 as usize].alive = alive,
            Thing::Feature(id) => self.features[id.0 as usize].alive = alive,
            Thing::Joint(id) => self.joints[id.0 as usize].alive = alive,
            Thing::Canvas(id) => self.canvases[id.0 as usize].alive = alive,
            Thing::Snapshot(id) => self.snapshots[id.0 as usize].alive = alive,
        }
    }

    /// The component that holds it, also when it is gone.
    pub(crate) fn home(&self, thing: Thing) -> ComponentId {
        match thing {
            Thing::Design | Thing::Snapshot(_) => self.root(),
            Thing::Component(id) => id,
            Thing::Occurrence(id) => self.occurrences[id.0 as usize].parent,
            Thing::Body(id) => self.bodies[id.0 as usize].component,
            Thing::Plane(id) => self.planes[id.0 as usize].component,
            Thing::Axis(id) => self.axes[id.0 as usize].component,
            Thing::Point(id) => self.points[id.0 as usize].component,
            Thing::Sketch(id) => self.sketches[id.0 as usize].component,
            Thing::Feature(id) => self.features[id.0 as usize].component,
            Thing::Joint(id) => self.joints[id.0 as usize].component,
            Thing::Canvas(id) => self.canvases[id.0 as usize].component,
        }
    }
}
