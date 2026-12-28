// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The joints of a design: which occurrences they hold together, and where these stand because of that.

use crate::occurrence::same;
use crate::{ComponentId, Joint, JointId, OccurrenceId, Session, Thing, poses};
use num::{Error, Matrix, Result};

/// A joint between two parts of one component.
#[derive(Clone, Debug)]
pub struct JointNode {
    /// The component in which both parts are seen.
    pub component: ComponentId,
    /// Not checked for being the only one of its kind.
    pub name: String,
    /// The paths of the two parts, from the component on. An empty path is the component itself, which never moves.
    pub paths: [Vec<OccurrenceId>; 2],
    /// How the second part may move against the first. Its `parts` have no meaning here. `Session::change_joint`
    /// changes it and moves the parts.
    pub joint: Joint,
    /// It took the parts where they stood, instead of bringing them together.
    pub as_built: bool,
    /// Whether its mark is shown.
    pub visible: bool,
    /// False once it was deleted.
    pub alive: bool,
    /// Where the occurrences stood before this joint moved them for the first time.
    moved: Vec<(OccurrenceId, Matrix)>,
}

impl Session {
    /// Holds two parts together, called `word1`, `word2`, ..., and moves them to where all joints of the component want
    /// them. Grounded occurrences stay; without one, the first part of the first joint does. When the joints contradict
    /// each other it is refused, and nothing of it stays.
    pub fn add_joint(
        &mut self,
        component: ComponentId,
        word: &str,
        paths: [Vec<OccurrenceId>; 2],
        joint: Joint,
        as_built: bool,
    ) -> Result<JointId> {
        paths.iter().try_for_each(|path| self.check_path(component, path))?;
        if paths[0] == paths[1] {
            return Err(Error::refused("a joint needs two different parts"));
        }
        let others = self.joints_in(component).flat_map(|node| &node.paths).chain(&paths);
        for other in others.filter(|other| !other.is_empty()) {
            if paths
                .iter()
                .any(|path| path != other && (path.starts_with(other) || other.starts_with(path) && !path.is_empty()))
            {
                return Err(Error::missing("joints on an occurrence and on another one inside it", "design"));
            }
        }
        let name = self.next_name(component, word)?;
        let id = JointId(self.joints.len() as u32);
        self.joints.push(JointNode {
            component,
            name,
            paths,
            joint,
            as_built,
            visible: true,
            alive: true,
            moved: Vec::new(),
        });
        self.component_mut(component)?.joints.push(id);
        self.enter_history(Thing::Joint(id));
        if let Err(error) = self.settle(component, Some(id)) {
            self.delete(Thing::Joint(id))?;
            return Err(error);
        }
        Ok(id)
    }

    /// Sets the values, the limits or the kind of a joint and moves the parts. When a value is beyond its limit or the
    /// joints contradict each other it is refused, and everything stays as it was.
    pub fn change_joint(&mut self, id: JointId, change: impl FnOnce(&mut Joint)) -> Result<()> {
        let node = self.joint_mut(id)?;
        let (component, old) = (node.component, node.joint.clone());
        change(&mut node.joint);
        let settled = self.settle(component, Some(id));
        if settled.is_err() {
            self.joint_mut(id)?.joint = old;
        }
        settled
    }

    /// The joints that hold this occurrence, in the order in which they were made.
    pub fn joints_on(&self, occurrence: OccurrenceId) -> Result<Vec<JointId>> {
        self.occurrence(occurrence)?;
        let holds = |node: &JointNode| node.alive && node.paths.iter().any(|path| path.last() == Some(&occurrence));
        let numbers = self.joints.iter().enumerate().filter(|(_, node)| holds(node));
        Ok(numbers.map(|(number, _)| JointId(number as u32)).collect())
    }

    /// Takes a joint away. What it has moved goes back to where it stood before, as far as the other joints let it.
    pub(crate) fn remove_joint(&mut self, id: JointId) -> Result<()> {
        let node = self.joint_mut(id)?;
        let (component, moved) = (node.component, std::mem::take(&mut node.moved));
        self.put(Thing::Joint(id), false);
        for (occurrence, place) in moved {
            self.occurrences[occurrence.0 as usize].place = place;
        }
        self.settle(component, None)
    }

    /// Brings a joint back that `remove_joint` took away, and moves the parts again.
    pub(crate) fn restore_joint(&mut self, id: JointId) -> Result<()> {
        self.put(Thing::Joint(id), true);
        let settled = self.settle(self.joints[id.0 as usize].component, Some(id));
        if settled.is_err() {
            self.put(Thing::Joint(id), false);
        }
        settled
    }

    /// Takes away the joints that have lost a part. The other parts stay where they are. A joint in a component that is
    /// gone itself stays in its list, and comes back with it.
    pub(crate) fn forget_loose_joints(&mut self) {
        for number in 0..self.joints.len() {
            let node = &self.joints[number];
            let mut held = node.paths.iter().flatten();
            if node.alive && !held.all(|id| self.occurrences[id.0 as usize].alive) {
                match self.component(node.component) {
                    Ok(_) => self.put(Thing::Joint(JointId(number as u32)), false),
                    Err(_) => self.joints[number].alive = false,
                }
            }
        }
    }

    fn joints_in(&self, component: ComponentId) -> impl Iterator<Item = &JointNode> {
        self.joints.iter().filter(move |node| node.alive && node.component == component)
    }

    /// Refuses a path that does not begin in this component or has a gap.
    fn check_path(&self, component: ComponentId, path: &[OccurrenceId]) -> Result<()> {
        let mut around = component;
        for id in path {
            let occurrence = self.occurrence(*id)?;
            if occurrence.parent != around {
                return Err(Error::refused("a joint can only hold what stands in its own component"));
            }
            around = occurrence.component;
        }
        Ok(())
    }

    /// Moves the occurrences to where the joints of the component want them, or nothing if that is refused. The first
    /// places of what moves are kept in the joint that is the reason for it.
    pub(crate) fn settle(&mut self, component: ComponentId, reason: Option<JointId>) -> Result<()> {
        let mut paths: Vec<Vec<OccurrenceId>> = Vec::new();
        let mut joints = Vec::new();
        for node in self.joints_in(component) {
            let parts = [&node.paths[0], &node.paths[1]].map(|path| {
                let number = paths.iter().position(|other| other == path).unwrap_or(paths.len());
                if number == paths.len() {
                    paths.push(path.clone());
                }
                number as u32
            });
            joints.push(Joint { parts, ..node.joint.clone() });
        }
        let mut stand = Vec::new();
        let mut grounded = Vec::new();
        for (number, path) in paths.iter().enumerate() {
            stand.push(self.path_matrix(path)?);
            if path.last().is_none_or(|id| self.occurrences[id.0 as usize].grounded) {
                grounded.push(number as u32);
            }
        }

        let wanted = poses(&stand, &grounded, &joints)?;
        let mut before = Vec::new();
        for ((path, stands), wanted) in paths.iter().zip(&stand).zip(&wanted) {
            if let Some(id) = path.last().filter(|_| !same(stands, wanted)) {
                before.push((*id, self.occurrence(*id)?.place));
                self.put_at(path, *wanted)?;
            }
        }
        // An occurrence inside a component that stands in several places moves in all of them.
        for (path, wanted) in paths.iter().zip(&wanted) {
            if !same(&self.path_matrix(path)?, wanted) {
                for (id, place) in before.into_iter().rev() {
                    self.occurrences[id.0 as usize].place = place;
                }
                let name = self.path_name(path)?;
                return Err(Error::refused(format!("the joints want {name} in two places at once")));
            }
        }
        if let Some(id) = reason {
            let moved = &mut self.joint_mut(id)?.moved;
            for (id, place) in before {
                if !moved.iter().any(|(other, _)| *other == id) {
                    moved.push((id, place));
                }
            }
        }
        Ok(())
    }
}
