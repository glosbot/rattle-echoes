// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Work on many things at the same time, with a result that does not depend on how many threads there are.

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// Never more threads than this: the work here soon waits for the memory.
const THREADS: usize = 16;

/// Cuts the numbers from 0 to `count` into pieces of `piece`, which is at least 1, and gives what `work` makes of each, in their order.
pub fn pieces<R: Send>(count: usize, piece: usize, work: impl Fn(Range<usize>) -> R + Sync) -> Vec<R> {
    let piece = piece.max(1);
    let all = count.div_ceil(piece);
    let one = |i: usize| work(i * piece..((i + 1) * piece).min(count));
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(THREADS).min(all);
    if threads <= 1 {
        return (0..all).map(one).collect();
    }
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(all));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= all {
                        break;
                    }
                    let made = one(i);
                    done.lock().unwrap_or_else(PoisonError::into_inner).push((i, made));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_unstable_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, made)| made).collect()
}

#[cfg(test)]
mod tests {
    use super::pieces;

    #[test]
    fn every_number_once_and_in_order() {
        for (count, piece) in [(0, 3), (1, 3), (3, 3), (1000, 7)] {
            let all: Vec<usize> = pieces(count, piece, |range| range.collect::<Vec<_>>()).concat();
            assert_eq!(all, (0..count).collect::<Vec<_>>());
        }
    }
}
