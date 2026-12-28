// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Things that belong together, joined pair by pair.

pub struct Groups(Vec<u32>);

impl Groups {
    /// Each thing alone.
    pub fn new(count: usize) -> Groups {
        Groups((0..count as u32).collect())
    }

    /// The group of a thing: the lowest number in it.
    pub fn of(&mut self, thing: u32) -> u32 {
        let mut i = thing;
        while self.0[i as usize] != i {
            self.0[i as usize] = self.0[self.0[i as usize] as usize];
            i = self.0[i as usize];
        }
        i
    }

    pub fn join(&mut self, one: u32, other: u32) {
        let (a, b) = (self.of(one), self.of(other));
        self.0[a.max(b) as usize] = a.min(b);
    }
}
