// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where rails touch the outlines of a loft: there one strip ends and the next one begins.

use super::curves::FOLLOW;
use super::matching::{Joint, Strip};
use super::ring::Ring;
use crate::checks::missing;
use num::{Error, Result};

/// A rail closer than this to a joint of the outline touches the joint, in millimetres.
pub(super) const NEAR: f64 = 10.0 * FOLLOW;

/// A rail lies on the line with which a strip begins. On an open outline it can lie behind the last strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pin {
    pub strip: usize,
    pub rail: usize,
}

/// A place on an outline: the strip, and the length from its start.
struct Spot {
    strip: usize,
    off: f64,
}

/// The strips of round outlines, from rail to rail: for each section the lengths at which they begin and the end behind
/// them. `touches` are the lengths at which each rail touches each outline.
pub(super) fn from_rails(rings: &[&Ring], touches: &[Vec<f64>]) -> Result<(Vec<Vec<f64>>, Vec<Pin>)> {
    let behind =
        |rail: usize, section: usize| (touches[rail][section] - touches[0][section]).rem_euclid(rings[section].length);
    let mut order: Vec<usize> = (0..touches.len()).collect();
    order.sort_by(|&a, &b| behind(a, 0).total_cmp(&behind(b, 0)));
    let starts = |section: usize| -> Vec<f64> {
        let first = touches[0][section];
        order.iter().map(|&rail| first + behind(rail, section)).chain([first + rings[section].length]).collect()
    };
    let starts: Vec<Vec<f64>> = (0..rings.len()).map(starts).collect();
    if starts.iter().any(|starts| !rises(starts)) {
        return Err(crossed("rails"));
    }
    Ok((starts, order.into_iter().enumerate().map(|(strip, rail)| Pin { strip, rail }).collect()))
}

/// An outline without joints of its own gets them where the rails say, evenly between two rails. `shares` are the
/// parts of the strips along u. `starts` are the lengths of all sections, `own` says which of them have joints.
pub(super) fn place_joints(
    rings: &[&Ring],
    touches: &[Vec<f64>],
    shares: &[f64],
    own: &[bool],
    starts: &mut [Vec<f64>],
) -> Result<()> {
    let mut fronts = vec![0.0];
    for share in shares {
        fronts.push(fronts[fronts.len() - 1] + share);
    }
    let jointed: Vec<usize> = (0..rings.len()).filter(|&i| own[i]).collect();
    let mut order: Vec<(f64, usize)> = Vec::new();
    for (rail, touches) in touches.iter().enumerate() {
        let spots: Vec<Spot> = jointed.iter().map(|&i| spot(&starts[i], rings[i], touches[i])).collect();
        let strip = common(&spots, rail)?;
        let part = |(spot, &i): (&Spot, &usize)| spot.off / (starts[i][strip + 1] - starts[i][strip]);
        let mean = spots.iter().zip(&jointed).map(part).sum::<f64>() / spots.len() as f64;
        order.push((fronts[strip] + mean * shares[strip], rail));
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (from, first) = order[0];
    for i in (0..rings.len()).filter(|&i| !own[i]) {
        let length = rings[i].length;
        let start = touches[first][i];
        let mut marks: Vec<(f64, f64)> =
            order.iter().map(|&(u, rail)| (u, start + (touches[rail][i] - start).rem_euclid(length))).collect();
        marks.push((from + 1.0, start + length));
        if !rises(&marks.iter().map(|mark| mark.1).collect::<Vec<f64>>()) {
            return Err(crossed("rails"));
        }
        let place = |u: f64| {
            let (u, back) = if u < from { (u + 1.0, length) } else { (u, 0.0) };
            let next = marks.partition_point(|mark| mark.0 <= u).clamp(1, marks.len() - 1);
            let ((low, start), (high, end)) = (marks[next - 1], marks[next]);
            start + (end - start) * (u - low) / (high - low) - back
        };
        let own: Vec<f64> = fronts[..shares.len()].iter().map(|&u| place(u)).collect();
        let end = own[0] + length;
        starts[i] = own.into_iter().chain([end]).collect();
    }
    Ok(())
}

/// Cuts the strips where rails run through them.
pub(super) fn split(strips: Vec<Strip>, rings: &[&Ring], touches: &[Vec<f64>]) -> Result<(Vec<Strip>, Vec<Pin>)> {
    let count = strips.len();
    // For each strip the rails on it with their lengths from its start
    let mut found: Vec<Vec<(usize, Vec<f64>)>> = vec![Vec::new(); count + 1];
    for (rail, touches) in touches.iter().enumerate() {
        let spot = |i: usize| {
            let starts: Vec<f64> =
                strips.iter().map(|strip| strip.ends[i].0).chain([strips[count - 1].ends[i].1]).collect();
            spot(&starts, rings[i], touches[i])
        };
        let spots: Vec<Spot> = (0..rings.len()).map(spot).collect();
        found[common(&spots, rail)?].push((rail, spots.iter().map(|spot| spot.off).collect()));
    }
    let mut result = Vec::new();
    let mut pins = Vec::new();
    for (k, mut rails) in found.into_iter().enumerate() {
        rails.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        for pair in rails.windows(2) {
            if pair[0].1.iter().zip(&pair[1].1).any(|(one, two)| two - one <= NEAR) {
                return Err(crossed("rails"));
            }
        }
        let Some(strip) = strips.get(k) else {
            pins.extend(rails.iter().map(|&(rail, _)| Pin { strip: result.len(), rail }));
            continue;
        };
        let mut rest = Strip { ends: strip.ends.clone(), ..*strip };
        for (rail, offs) in rails {
            if offs[0] > 0.0 {
                let middle: Vec<f64> = strip.ends.iter().zip(&offs).map(|(ends, off)| ends.0 + off).collect();
                let ends = rest.ends.iter().zip(&middle).map(|(ends, middle)| (ends.0, *middle)).collect();
                let behind = strip.ends.iter().zip(&middle).map(|(ends, middle)| (*middle, ends.1)).collect();
                result.push(Strip { ends, ..rest });
                rest = Strip { ends: behind, share: 0.0, joint: Joint::Smooth };
            }
            pins.push(Pin { strip: result.len(), rail });
        }
        result.push(rest);
    }
    Ok((result, pins))
}

/// The strip in which a rail lies in all sections.
fn common(spots: &[Spot], rail: usize) -> Result<usize> {
    let first = &spots[0];
    if spots.iter().all(|spot| spot.strip == first.strip && (spot.off > 0.0) == (first.off > 0.0)) {
        return Ok(first.strip);
    }
    let text = "that goes from one curve of the outline to another one";
    Err(missing(&format!("a loft with a rail {text}, here rail {}", rail + 1)))
}

/// Where a length lies between the starts of the strips. On an open outline the end behind them counts as a strip.
fn spot(starts: &[f64], ring: &Ring, touch: f64) -> Spot {
    let count = starts.len() - 1;
    let mut place = touch;
    if ring.closed {
        place = starts[0] + (touch - starts[0]).rem_euclid(ring.length);
    }
    let strip = starts.partition_point(|&start| start <= place + NEAR).max(1) - 1;
    if strip == count && ring.closed {
        return Spot { strip: 0, off: 0.0 };
    }
    let off = place - starts[strip];
    Spot { strip, off: if off <= NEAR { 0.0 } else { off } }
}

fn rises(lengths: &[f64]) -> bool {
    lengths.windows(2).all(|pair| pair[1] - pair[0] > NEAR)
}

pub(super) fn crossed(name: &str) -> Error {
    Error::refused(format!("two {name} meet or cross each other"))
}
