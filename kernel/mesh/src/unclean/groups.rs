// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Things that become one, two at a time.

/// Numbers in groups. Each group is named by its smallest number.
pub struct Groups {
    above: Vec<u32>,
}

impl Groups {
    /// Every number alone.
    pub fn new(count: usize) -> Groups {
        Groups { above: (0..count as u32).collect() }
    }

    /// The name of the group.
    pub fn of(&mut self, mut i: u32) -> u32 {
        while self.above[i as usize] != i {
            let next = self.above[self.above[i as usize] as usize];
            self.above[i as usize] = next;
            i = next;
        }
        i
    }

    /// Makes two groups one.
    pub fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.of(a), self.of(b));
        self.above[a.max(b) as usize] = a.min(b);
    }
}
