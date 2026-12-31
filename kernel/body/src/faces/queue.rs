// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The sides that wait for a look, the longest first.
//!
//! One heap of all of them holds millions for a large face, and taking the first out walks through all of the memory.
//! So lengths are sorted into bins of a hundredth part, each with a heap of its own; the order is that of one heap.

use std::collections::BinaryHeap;

/// Something with a length. The one with the longest is also the largest.
pub(super) trait Long: Ord {
    fn length(&self) -> f64;
}

/// Bins for each doubling of the length, as a number of bits.
const FINE: u32 = 6;
/// Lengths below 2^-40 mm and above 2^24 mm share the first and the last bin.
const LEAST: i64 = -40;
const BINS: usize = 64 << FINE;

pub(super) struct Queue<T> {
    bins: Vec<BinaryHeap<T>>,
    /// All bins above this one are empty.
    top: usize,
}

impl<T: Long> Queue<T> {
    pub fn new() -> Queue<T> {
        Queue { bins: Vec::new(), top: 0 }
    }

    fn bin(length: f64) -> usize {
        // The bits of numbers that are not below 0 have the order of the numbers
        let first = ((1023 + LEAST) as u64) << FINE;
        let number = (length.max(0.0).to_bits() >> (52 - FINE)).saturating_sub(first);
        (number as usize).min(BINS - 1)
    }

    pub fn push(&mut self, item: T) {
        if self.bins.is_empty() {
            self.bins.resize_with(BINS, BinaryHeap::new);
        }
        let bin = Queue::<T>::bin(item.length());
        self.top = self.top.max(bin);
        self.bins[bin].push(item);
    }

    /// The longest one.
    pub fn pop(&mut self) -> Option<T> {
        loop {
            let found = self.bins.get_mut(self.top)?.pop();
            if found.is_some() || self.top == 0 {
                return found;
            }
            self.top -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
    struct Item(u64, u32);

    impl Long for Item {
        fn length(&self) -> f64 {
            f64::from_bits(self.0)
        }
    }

    #[test]
    fn the_order_is_that_of_one_heap() {
        let (mut queue, mut heap) = (Queue::new(), BinaryHeap::new());
        let mut seed = 7u64;
        for i in 0..20_000u32 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let length = (((seed >> 40) as f64) / 1e5).powi(((seed >> 20) % 7) as i32 - 3);
            queue.push(Item(length.to_bits(), i));
            heap.push(Item(length.to_bits(), i));
            if i % 3 == 2 {
                assert_eq!(queue.pop(), heap.pop());
            }
        }
        while let Some(item) = heap.pop() {
            assert_eq!(queue.pop(), Some(item));
        }
        assert_eq!(queue.pop(), None);
        assert_eq!(queue.pop(), None);
    }
}
