// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The same work for many things, on several processors, with the answers in the order of the things: so the result does
//! not depend on how many there are.

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// Never more threads than this: the work here soon waits for the memory.
const THREADS: usize = 16;

/// How many threads to start: `wanted`, or as many as the computer has processors when that is 0.
pub(super) fn threads(wanted: usize) -> usize {
    let own = || std::thread::available_parallelism().map_or(1, |count| count.get());
    if wanted == 0 { own() } else { wanted }.min(THREADS)
}

/// Cuts the numbers from 0 to `count` into pieces of at most `piece`, and gives what `work` makes of each piece.
pub(super) fn pieces<R: Send>(
    count: usize,
    piece: usize,
    wanted: usize,
    work: impl Fn(Range<usize>) -> R + Sync,
) -> Vec<R> {
    let piece = piece.max(1);
    let all = count.div_ceil(piece);
    let one = |i: usize| work(i * piece..((i + 1) * piece).min(count));
    let threads = if all > 1 { threads(wanted).min(all) } else { 1 };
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
