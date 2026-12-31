// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Long bends with cuts in them, divided into bands before they are meshed.
//!
//! The mesh of a round face with a stepped border has to be fine everywhere, and a face with four straight sides needs a
//! few long triangles. So the parts of a strip between its cuts become faces of their own. The body does not show it:
//! neighbouring faces on one surface are one face again.

use crate::flat::{Axes, NEAR, both, down};
use crate::part::Sheet;
use geom::Segment;
use num::Result;

/// So many times its width a part without cuts is long before it is divided off.
const LONG: f64 = 4.0;

/// Whether both ends of a piece lie on a line across a strip, at `u` along it, and it reaches over the whole width.
pub(crate) fn is_cut(axes: &Axes, width: f64, piece: &Segment, u: f64) -> bool {
    let [a, b] = [piece.start_point(), piece.end_point()].map(|p| axes.local(down(p)));
    (a.x - u).abs() < NEAR && (b.x - u).abs() < NEAR && (a.y - b.y).abs() > width - 2.0 * NEAR
}

/// How a bend is divided.
#[derive(Clone, Debug, Default)]
pub(crate) struct Bands {
    /// The places along it where one band ends and the next begins.
    pub at: Vec<f64>,
    /// For each area of the divided bend the number of the area that it was a part of.
    pub of: Vec<usize>,
}

impl Sheet {
    /// The same sheet with its long bends in bands, and how each bend is divided. Bends with a share of 0 lie flat and
    /// stay whole.
    pub(crate) fn in_bands(&self, shares: &[f64]) -> Result<(Sheet, Vec<Bands>)> {
        let mut sheet = self.clone();
        let mut cuts = Vec::new();
        for (bend, share) in sheet.bends.iter_mut().zip(shares) {
            let axes = bend.axes();
            let at = if *share > 0.0 { places(&axes, bend.width, &bend.areas) } else { Vec::new() };
            let mut of: Vec<usize> = (0..bend.areas.len()).collect();
            if !at.is_empty() {
                let [[low, high], _] = axes.span(bend.areas.iter().flatten());
                let mut ends = vec![low - 1.0];
                ends.extend(&at);
                of.clear();
                ends.push(high + 1.0);
                let mut areas = Vec::new();
                for band in ends.windows(2) {
                    let band = axes.rectangle([band[0], band[1]], [-1.0, bend.width + 1.0])?;
                    for (number, area) in bend.areas.iter().enumerate() {
                        for part in both(std::slice::from_ref(area), std::slice::from_ref(&band))? {
                            areas.push(part);
                            of.push(number);
                        }
                    }
                }
                bend.areas = areas;
            }
            cuts.push(Bands { at, of });
        }
        Ok((sheet, cuts))
    }
}

/// Where a strip is divided: beside its cuts, half its width away from them.
fn places(axes: &Axes, width: f64, areas: &[crate::flat::Borders]) -> Vec<f64> {
    // The ranges along the strip where its border is something else than its two long lines
    let mut busy: Vec<[f64; 2]> = Vec::new();
    let mut long: Vec<[f64; 2]> = Vec::new();
    for piece in areas.iter().flatten().flatten() {
        let [x, y] = axes.span([&vec![piece.clone()]]);
        let on_line = |v: f64| (y[0] - v).abs() < NEAR && (y[1] - v).abs() < NEAR;
        if on_line(0.0) {
            long.push(x);
        } else if !on_line(width) {
            busy.push(x);
        }
    }
    busy.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut merged: Vec<[f64; 2]> = Vec::new();
    for range in busy {
        match merged.last_mut() {
            Some(last) if range[0] < last[1] + NEAR => last[1] = last[1].max(range[1]),
            _ => merged.push(range),
        }
    }
    let mut found = Vec::new();
    for (i, pair) in merged.windows(2).enumerate() {
        let (from, to) = (pair[0][1], pair[1][0]);
        let middle = (from + to) / 2.0;
        // Between two areas there is nothing to divide
        if to - from < LONG * width || !long.iter().any(|x| x[0] < middle && middle < x[1]) {
            continue;
        }
        // At a straight end nothing has to be divided off
        let is_end = |range: &[f64; 2], last: bool| last && range[1] - range[0] < NEAR;
        if !is_end(&pair[0], i == 0) {
            found.push(from + width / 2.0);
        }
        if !is_end(&pair[1], i + 2 == merged.len()) {
            found.push(to - width / 2.0);
        }
    }
    found
}
