// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How calm the painted surfaces run inside of a panel. A seam can be perfect and the surface beside it still swing: so
//! each panel is cut by level and by upright planes, and along each cut its bend is followed. Every change from hollow to
//! round and back, and every hump, is a place where a stripe of light swings.

use crate::form::line;
use crate::surfaces::{Beside, Panel};
use echoes_kernel::Vec3;
use std::collections::HashMap;
use std::fmt::Write;

/// The planes lie so far apart, in millimetres,
const PLANES: f64 = 40.0;
/// and along a cut the bend is taken at least this often.
const STEP: f64 = 8.0;
/// So much beside an edge or a rounded corner is left out,
const ASIDE: f64 = 15.0;
/// and what bends more than this is a rounded corner, in 1/mm.
const ROUNDED: f64 = 1.0 / 40.0;
/// A bend below this one cannot be seen, in 1/mm: it is neither hollow nor round.
pub const FLAT: f64 = 1.0 / 5_000.0;
/// A hump rises over the hollows beside it by at least this part of the largest bend.
const RISE: f64 = 0.1;

/// How a plane lies that cuts a panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Upright, across the car.
    Across,
    /// Upright, along the car.
    Along,
    /// Level.
    Level,
}

impl Cut {
    /// The direction square to the plane.
    fn way(self) -> Vec3 {
        match self {
            Cut::Across => Vec3::X,
            Cut::Along => Vec3::Y,
            Cut::Level => Vec3::Z,
        }
    }
}

/// The bend along one cut, between two edges or rounded corners.
#[derive(Clone, Debug)]
pub struct Run {
    /// The panel.
    pub name: &'static str,
    /// How the plane lies.
    pub cut: Cut,
    /// Whether it lies above the line around the car.
    pub above: bool,
    /// The places, and the bend of the cut there: round is positive, hollow negative.
    pub places: Vec<(Vec3, f64)>,
}

/// How often the bends change between hollow and round.
pub fn changes(bends: &[f64]) -> usize {
    let seen: Vec<bool> = bends.iter().filter(|bend| bend.abs() > FLAT).map(|bend| *bend > 0.0).collect();
    seen.windows(2).filter(|two| two[0] != two[1]).count()
}

/// How many humps the bends have: places where a surface is rounder than on both sides, by more than a small part.
pub fn humps(bends: &[f64]) -> usize {
    let most = bends.iter().copied().fold(0.0, f64::max);
    let rise = FLAT.max(RISE * most);
    let (mut count, mut low, mut high, mut climbing) = (0, 0.0_f64, 0.0_f64, true);
    // The bend begins and ends at the edge of a panel: a hump may lie there, too
    for bend in bends.iter().map(|bend| bend.max(0.0)).chain([0.0]) {
        if climbing {
            high = high.max(bend);
            if high - bend > rise && high - low > rise {
                (count, climbing, low) = (count + 1, false, bend);
            }
        } else {
            low = low.min(bend);
            if bend - low > rise {
                (climbing, high) = (true, bend);
            }
        }
    }
    count
}

impl Run {
    fn bends(&self) -> Vec<f64> {
        self.places.iter().map(|(_, bend)| *bend).collect()
    }

    /// How often it changes between hollow and round.
    pub fn changes(&self) -> usize {
        changes(&self.bends())
    }

    /// How many humps it has.
    pub fn humps(&self) -> usize {
        humps(&self.bends())
    }

    /// The most changes and the most humps that it may have, where the design has an aim. A wing, which runs out in the
    /// door beside it, goes from the calm side through a hollow into its round and to its edge. The rear pillar goes once
    /// from its hollow foot into its round upper part; around the corner it is one hump and nowhere hollow.
    pub fn aim(&self) -> (Option<usize>, Option<usize>) {
        match (self.name, self.above, self.cut) {
            ("quarter panel", true, Cut::Level) => (Some(0), Some(1)),
            ("quarter panel", true, _) => (Some(1), None),
            ("front wing" | "front door skin" | "rear door skin" | "quarter panel", false, Cut::Across) => {
                (Some(2), None)
            }
            _ => (None, None),
        }
    }

    /// Whether it keeps to the aim.
    pub fn is_calm(&self) -> bool {
        let (changes, humps) = self.aim();
        changes.is_none_or(|most| self.changes() <= most) && humps.is_none_or(|most| self.humps() <= most)
    }

    /// One line about it.
    pub fn text(&self) -> String {
        let place = |p: Vec3| format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z);
        let ends = [self.places[0].0, self.places[self.places.len() - 1].0].map(place);
        let of = |sign: f64| self.places.iter().map(|(_, bend)| sign * bend).fold(0.0, f64::max);
        let radius = |bend: f64| if bend > FLAT { format!("{:.0} mm", 1.0 / bend) } else { String::from("none") };
        format!(
            "{} from {} to {}: {} changes, {} humps, tightest round {}, tightest hollow {}",
            if self.cut == Cut::Level { "level" } else { "upright" },
            ends[0],
            ends[1],
            self.changes(),
            self.humps(),
            radius(of(1.0)),
            radius(of(-1.0))
        )
    }
}

/// The straight cut of a plane through one triangle.
struct Through {
    /// The edges of the triangle where it begins and ends, each by its two corners.
    edges: [(u32, u32); 2],
    ends: [Vec3; 2],
    /// The number of the face.
    face: usize,
}

/// The cuts of a plane through the outside of a panel, each from one end to the other: from where, to where, and the
/// number of the face.
type Chain = Vec<(Vec3, Vec3, usize)>;

fn chains(panel: &Panel, cut: Cut, place: f64) -> Vec<Chain> {
    let mut cuts: Vec<Through> = Vec::new();
    for piece in &panel.skin {
        let high = piece.points.map(|p| p.dot(cut.way()) - place);
        let mut ends = Vec::new();
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            if (high[i] < 0.0) != (high[j] < 0.0) {
                let edge = (piece.corners[i].min(piece.corners[j]), piece.corners[i].max(piece.corners[j]));
                let t = high[i] / (high[i] - high[j]);
                ends.push((edge, piece.points[i] + (piece.points[j] - piece.points[i]) * t));
            }
        }
        if let [one, two] = ends[..] {
            cuts.push(Through { edges: [one.0, two.0], ends: [one.1, two.1], face: piece.face });
        }
    }
    let mut beside: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, piece) in cuts.iter().enumerate() {
        piece.edges.iter().for_each(|edge| beside.entry(*edge).or_default().push(i));
    }
    let mut used = vec![false; cuts.len()];
    let mut found = Vec::new();
    // First the open ones, from an end; what is left then is closed
    for open in [true, false] {
        for first in 0..cuts.len() {
            let is_end = |side: &usize| !open || beside[&cuts[first].edges[*side]].len() == 1;
            let Some(side) = (0..2).find(is_end) else { continue };
            let (mut chain, mut next, mut from) = (Vec::new(), Some(first), side);
            while let Some(i) = next.filter(|i| !used[*i]) {
                used[i] = true;
                let Through { edges, ends, face } = &cuts[i];
                chain.push((ends[from], ends[1 - from], *face));
                let edge = edges[1 - from];
                next = beside[&edge].iter().copied().find(|other| *other != i);
                from = next.map_or(0, |other| usize::from(cuts[other].edges[0] != edge));
            }
            if !chain.is_empty() {
                found.push(chain);
            }
        }
    }
    found
}

/// The bend of the panel along a cut, between its edges and rounded corners.
fn runs(panel: &Panel, cut: Cut, chain: &Chain) -> Vec<Run> {
    // The way along the cut, the place, its bend; nothing where the plane only grazes the panel
    let mut seen: Vec<(f64, Vec3, Option<f64>)> = Vec::new();
    let mut far = 0.0;
    for (from, to, face) in chain {
        let long = (*to - *from).length();
        let count = (long / STEP).ceil().max(1.0) as usize;
        for k in 0..count {
            let t = (k as f64 + 0.5) / count as f64;
            let place = *from + (*to - *from) * t;
            let face = &panel.faces[*face];
            let bend = Beside::see(&face.surface, face.reversed, place).and_then(|beside| beside.cut_bend(cut.way()));
            seen.push((far + long * t, place, bend.map(|bend| -bend)));
        }
        far += long;
    }
    let ends = [0.0, far];
    let rounded = seen.iter().filter(|(_, _, bend)| bend.is_none_or(|bend| bend.abs() > ROUNDED)).map(|one| one.0);
    let corners: Vec<f64> = rounded.chain(ends).collect();
    let mut found: Vec<Run> = Vec::new();
    let mut before = false;
    for (along, place, bend) in seen {
        let free = corners.iter().all(|corner| (corner - along).abs() > ASIDE);
        let Some(bend) = bend.filter(|_| free) else {
            before = false;
            continue;
        };
        if !before {
            found.push(Run { name: panel.name, cut, above: place.z > line(place.x), places: Vec::new() });
        }
        before = true;
        found.iter_mut().last().into_iter().for_each(|run| run.places.push((place, bend)));
    }
    found.retain(|run| run.places.len() > 3);
    found
}

/// All cuts through the outside of a panel.
pub(crate) fn follow(panel: &Panel) -> Vec<Run> {
    let mut found = Vec::new();
    for cut in [Cut::Across, Cut::Along, Cut::Level] {
        let along = panel.skin.iter().flat_map(|piece| piece.points.map(|p| p.dot(cut.way())));
        let (low, high) = along.fold((f64::MAX, f64::MIN), |(low, high), p| (low.min(p), high.max(p)));
        let first = (low / PLANES).ceil() as i32;
        for number in (first..).take_while(|number| f64::from(*number) * PLANES < high) {
            // A little beside the round numbers, where corners of triangles lie
            let place = f64::from(number) * PLANES + 0.37;
            found.extend(chains(panel, cut, place).iter().flat_map(|chain| runs(panel, cut, chain)));
        }
    }
    found
}

/// The report: for each panel its least calm cut of each kind, and every one that misses its aim.
pub fn report(runs: &[Run]) -> String {
    let mut text = format!(
        "\nHow calm the panels run: the bend along cuts every {PLANES:.0} mm, away from edges and rounded corners\nAims: in \
         an upright cut a wing changes at most twice between hollow and round, and the quarter panel above the line at \
         most once, from the foot of the pillar into its upper part; in a level cut the quarter panel above the line \
         never changes and has one hump, its corner. A bend below 1/{:.0} mm counts as flat.\n",
        1.0 / FLAT
    );
    let mut names: Vec<&str> = runs.iter().map(|run| run.name).collect();
    names.dedup();
    for name in names {
        for (above, level) in [(false, false), (false, true), (true, false), (true, true)] {
            let part =
                runs.iter().filter(|run| run.name == name && run.above == above && (run.cut == Cut::Level) == level);
            let part: Vec<&Run> = part.collect();
            let Some(worst) = part.iter().max_by_key(|run| (run.changes(), run.humps())) else { continue };
            let missed: Vec<_> = part.iter().filter(|run| !run.is_calm()).collect();
            let place = if above { "above the line" } else { "below the line" };
            let calm = part.iter().filter(|run| run.changes() == 0).count();
            let _ =
                writeln!(text, "{name}, {place}: {} cuts, {calm} without a change, worst {}", part.len(), worst.text());
            for run in missed {
                let _ = writeln!(text, "    beyond the aim: {}", run.text());
            }
        }
    }
    text
}
