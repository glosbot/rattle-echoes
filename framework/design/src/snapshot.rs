// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Places of occurrences that were moved by hand and kept in the history.

use crate::occurrence::same;
use crate::{OccurrenceId, Session, SnapshotId, Thing};
use num::{Error, Matrix, Result};

/// An entry of the history that has moved occurrences.
#[derive(Clone, Debug)]
pub struct SnapshotNode {
    /// `Snapshot1`, `Snapshot2`, ... until it is changed.
    pub name: String,
    pub(crate) moves: Vec<Move>,
    /// False once it was deleted.
    pub alive: bool,
}

/// The place of an occurrence before and after a snapshot.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Move {
    occurrence: OccurrenceId,
    before: Matrix,
    after: Matrix,
}

impl Session {
    /// The occurrences that were moved with `set_path_matrix` and stand elsewhere than the history says. A snapshot
    /// writes them into it. What a joint moves is not among them, and a direct design has none.
    pub fn moved_by_hand(&self) -> Vec<OccurrenceId> {
        let elsewhere = |(id, before): &&(OccurrenceId, Matrix)| {
            self.occurrence(*id).is_ok_and(|occurrence| !same(&occurrence.place, before))
        };
        self.moved.iter().filter(elsewhere).map(|(id, _)| *id).collect()
    }

    /// Keeps the places of the occurrences that were moved by hand. Refused when there are none.
    pub fn add_snapshot(&mut self) -> Result<SnapshotId> {
        let moved = self.moved_by_hand();
        if moved.is_empty() {
            return Err(Error::refused("nothing was moved since the last snapshot"));
        }
        let now = |(occurrence, before): (OccurrenceId, Matrix)| Move {
            occurrence,
            before,
            after: self.occurrences[occurrence.0 as usize].place,
        };
        let moves = self.moved.iter().filter(|(id, _)| moved.contains(id)).copied().map(now).collect();
        self.moved.clear();
        let name = self.next_name(self.root(), "Snapshot")?;
        let id = SnapshotId(self.snapshots.len() as u32);
        self.snapshots.push(SnapshotNode { name, moves, alive: true });
        self.enter_history(Thing::Snapshot(id));
        Ok(id)
    }

    /// Puts back what was moved by hand since the last snapshot, and writes that into the report. Every new step does it,
    /// as in Fusion: the bodies of a step are worked out with the places that the history knows. The joints then have
    /// their say again.
    pub fn undo_moves(&mut self) -> Result<()> {
        if self.moved.is_empty() {
            return Ok(());
        }
        for id in self.moved_by_hand() {
            let name = self.name(Thing::Occurrence(id))?;
            self.report.assume(format!("{name} was moved without a snapshot, so the next step has put it back"));
        }
        for (id, before) in std::mem::take(&mut self.moved) {
            self.occurrences[id.0 as usize].place = before;
        }
        let mut around: Vec<_> = self.joints.iter().filter(|joint| joint.alive).map(|joint| joint.component).collect();
        around.dedup();
        around.into_iter().try_for_each(|component| self.settle(component, None))
    }

    /// A snapshot.
    pub fn snapshot(&self, id: SnapshotId) -> Result<&SnapshotNode> {
        let node = self.snapshots.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| crate::node::gone(node.is_some(), "snapshot"))
    }

    /// The same to change it.
    pub fn snapshot_mut(&mut self, id: SnapshotId) -> Result<&mut SnapshotNode> {
        self.snapshot(id)?;
        Ok(&mut self.snapshots[id.0 as usize])
    }

    /// Remembers where the history has an occurrence that is moved now.
    pub(crate) fn note_move(&mut self, id: OccurrenceId, before: Matrix) {
        if self.parametric && self.moved.iter().all(|(moved, _)| *moved != id) {
            self.moved.push((id, before));
        }
    }

    /// Takes the moves of a snapshot back, or makes them again. What was moved by hand after it stays where it is.
    pub(crate) fn pass_snapshot(&mut self, id: SnapshotId, forward: bool) {
        for Move { occurrence, before, after } in &mut self.snapshots[id.0 as usize].moves {
            let place = &mut self.occurrences[occurrence.0 as usize].place;
            let wanted = if forward { *after } else { *before };
            match self.moved.iter_mut().find(|(moved, _)| moved == occurrence) {
                Some((_, history)) => *history = wanted,
                None => {
                    if !forward {
                        *after = *place;
                    }
                    *place = wanted;
                }
            }
        }
    }
}
