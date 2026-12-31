// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The same work for many things, on all processors, with the answers in the order of the things.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// Never more threads than this: the work here soon waits for the memory.
const THREADS: usize = 16;

/// Cuts the numbers from 0 to `count` into pieces of at most `piece`, and gives what `work` makes of each piece.
pub fn pieces<R: Send>(count: usize, piece: usize, work: impl Fn(std::ops::Range<usize>) -> R + Sync) -> Vec<R> {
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

/// What `work` makes of each thing.
pub fn each<T: Sync, R: Send>(things: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    pieces(things.len(), 1024, |range| things[range].iter().map(&work).collect::<Vec<R>>())
        .into_iter()
        .flatten()
        .collect()
}
