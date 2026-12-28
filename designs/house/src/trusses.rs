// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The trusses of the main part and the wing, and the rafters of the porch and of the valleys.

use crate::kit::{Axis, House, Stage, Tag, keep, tag};
use crate::looks::Look;
use crate::plan::{DEPTH, EAVE, EAVES, HEIGHT, LENGTH, OUT, PITCH, STUD, WING};
use crate::roof::{PORCH_EAVE, PORCH_END, PORCH_TOP, east, porch, south, west};
use echoes_kernel::Result;

/// How high a rafter is, measured straight down.
const RAFTER: f64 = EAVE - HEIGHT;
/// From truss to truss.
pub const APART: f64 = 600.0;
/// The top of the lower chord.
const TIE: f64 = HEIGHT + 89.0;

/// A straight member between two points of a truss, long enough to be cut at both ends.
fn band((x0, z0): (f64, f64), (x1, z1): (f64, f64), width: f64) -> Vec<(f64, f64)> {
    let length = (x1 - x0).hypot(z1 - z0);
    let (dx, dz) = ((x1 - x0) / length, (z1 - z0) / length);
    let (nx, nz) = (-dz * width / 2.0, dx * width / 2.0);
    let (a, b) = ((x0 - dx * 400.0, z0 - dz * 400.0), (x1 + dx * 400.0, z1 + dz * 400.0));
    vec![(a.0 - nx, a.1 - nz), (b.0 - nx, b.1 - nz), (b.0 + nx, b.1 + nz), (a.0 + nx, a.1 + nz)]
}

/// A truss over a span that begins at 0, with the lengths of its two tails.
struct Truss {
    span: f64,
    tails: (f64, f64),
    /// Whether it stands at a gable and gets upright members.
    gable: bool,
}

impl Truss {
    /// The members as outlines, with their names: the place across the span and the height.
    fn members(&self) -> Vec<(&'static str, Vec<(f64, f64)>)> {
        let (span, half) = (self.span, self.span / 2.0);
        let left = |y: f64| EAVE + PITCH * y;
        let right = |y: f64| EAVE + PITCH * (span - y);
        let heel = (TIE - HEIGHT) / PITCH;
        let (a, b) = (-self.tails.0, span + self.tails.1);
        let mut members = vec![
            ("Lower chord", vec![(0.0, HEIGHT), (span, HEIGHT), (span - heel, TIE), (heel, TIE)]),
            ("Upper chord", vec![(a, left(a) - RAFTER), (half, left(half) - RAFTER), (half, left(half)), (a, left(a))]),
            (
                "Upper chord",
                vec![(half, right(half) - RAFTER), (b, right(b) - RAFTER), (b, right(b)), (half, right(half))],
            ),
        ];
        let mut web = |outline: Vec<(f64, f64)>| {
            // Above the lower chord and below both upper ones
            let cut = keep(&outline, (0.0, 1.0, -TIE));
            let cut = keep(&cut, (PITCH, -1.0, EAVE - RAFTER));
            let cut = keep(&cut, (-PITCH, -1.0, EAVE - RAFTER + PITCH * span));
            if cut.len() > 2 {
                members.push(("Web", cut));
            }
        };
        if self.gable {
            let count = (span / 600.0) as u32;
            for i in 1..=count {
                let y = span * f64::from(i) / f64::from(count + 1);
                web(vec![(y - 19.0, HEIGHT), (y + 19.0, HEIGHT), (y + 19.0, 9_000.0), (y - 19.0, 9_000.0)]);
            }
        } else if span > 6_000.0 {
            let mirrored = |outline: &[(f64, f64)]| outline.iter().rev().map(|(y, z)| (span - y, *z)).collect();
            let third = span / 3.0;
            let outer = band((third - 70.0, TIE), (span / 4.0 - 60.0, left(span / 4.0)), 70.0);
            let inner = band((third + 70.0, TIE), (half - 60.0, left(half)), 70.0);
            // The two webs at the ridge meet in its middle
            let inner = keep(&inner, (-1.0, 0.0, half));
            web(mirrored(&outer));
            web(mirrored(&inner));
            web(outer);
            web(inner);
        } else {
            web(vec![(half - 19.0, HEIGHT), (half + 19.0, HEIGHT), (half + 19.0, 9_000.0), (half - 19.0, 9_000.0)]);
            let slanted = band((half - 90.0, TIE), (span / 4.0, left(span / 4.0)), 70.0);
            let mirrored = slanted.iter().rev().map(|(y, z)| (span - y, *z)).collect();
            web(slanted);
            web(mirrored);
        }
        members
    }

    /// Where steel plates hold the members together.
    fn joints(&self) -> Vec<(f64, f64)> {
        let (span, half) = (self.span, self.span / 2.0);
        let top = |y: f64| EAVE + PITCH * y.min(span - y) - 125.0;
        if self.gable {
            return vec![(half, top(half))];
        }
        let foot = if span > 6_000.0 { span / 3.0 } else { half };
        let mut all = vec![(half, top(half) - 20.0), (190.0, TIE - 28.0), (span - 190.0, TIE - 28.0)];
        all.extend([(foot, TIE), (span / 4.0, top(span / 4.0)), (span * 0.75, top(span * 0.75))]);
        if foot != half {
            all.push((span - foot, TIE));
        }
        all
    }
}

/// Where the trusses of the main part stand.
pub fn places() -> Vec<f64> {
    let even = (1..=23).filter(|k| *k != 15).map(|k| f64::from(k) * APART - 19.0);
    // Two more beside the chimney, for the one that would have stood in its place
    let mut all: Vec<f64> = even.chain([0.0, LENGTH - STUD, 8_419.0, 9_619.0]).collect();
    all.sort_by(f64::total_cmp);
    all
}

/// All of them.
pub fn build(house: &mut House) -> Result<()> {
    let places = places();
    for (i, x) in places.iter().enumerate() {
        let gable = i == 0 || i + 1 == places.len();
        // In front of the wing and the porch other roofs go on, so there are no tails
        let tail = if *x >= PORCH_END { EAVES } else { 0.0 };
        let truss = Truss { span: DEPTH, tails: (tail, EAVES), gable };
        let of = |name, look| tag(name, look, Stage::Trusses, i as u32 + 1);
        for (name, outline) in truss.members() {
            house.prism(of(name, Look::Lumber), Axis::X, &outline, *x, x + STUD)?;
        }
        let close = i > 0 && x - places[i - 1] < STUD + 5.0;
        if !close && i > 0 {
            for (y, z) in truss.joints() {
                let plate = of("Truss plate", Look::Steel);
                house.block(plate, (x - 1.5, y - 90.0, z - 60.0), (*x, y + 90.0, z + 60.0))?;
            }
        }
    }
    wing(house)?;
    porch_rafters(house)
}

fn wing(house: &mut House) -> Result<()> {
    let of = |name, look, group| tag(name, look, Stage::Trusses, group);
    for (i, y) in [-OUT, -OUT + 590.0, -OUT + 1_180.0].into_iter().enumerate() {
        let truss = Truss { span: WING, tails: (EAVES, 0.0), gable: i == 0 };
        for (name, outline) in truss.members() {
            house.prism(of(name, Look::Lumber, 40 + i as u32), Axis::Y, &outline, y, y + STUD)?;
        }
        if i > 0 {
            for (x, z) in truss.joints() {
                let plate = of("Truss plate", Look::Steel, 40 + i as u32);
                house.block(plate, (x - 90.0, y - 1.5, z - 60.0), (x + 90.0, y, z + 60.0))?;
            }
        }
    }
    let half = WING / 2.0;
    let ridge = west().at((half - 19.0, 0.0));
    let board = [(-OUT + 1_218.0, ridge - 180.0), (half, ridge - 180.0), (half, ridge), (-OUT + 1_218.0, ridge)];
    let board = keep(&board, (-PITCH, 1.0, -EAVE));
    house.prism(of("Ridge board", Look::Lumber, 43), Axis::X, &board, half - 19.0, half + 19.0)?;
    for (i, y) in [180.0, 770.0, 1_360.0].into_iter().enumerate() {
        // The main roof rises below them, so they get shorter
        let floor = south().at((0.0, y + STUD));
        let low = [(0.0, EAVE - RAFTER), (half - 19.0, ridge - RAFTER), (half - 19.0, ridge), (0.0, EAVE)];
        let low = keep(&low, (0.0, 1.0, -floor));
        let mirrored: Vec<_> = low.iter().rev().map(|(x, z)| (WING - x, *z)).collect();
        for outline in [low, mirrored] {
            house.prism(of("Valley rafter", Look::Lumber, 44 + i as u32), Axis::Y, &outline, y, y + STUD)?;
        }
    }
    Ok(())
}

fn porch_rafters(house: &mut House) -> Result<()> {
    let at = |y: f64| porch().at((0.0, y));
    let (low, high) = (PORCH_EAVE, PORCH_TOP);
    for (i, x) in [3_760.0, 4_300.0, 4_960.0, 5_540.0, 6_120.0, 6_700.0, 7_280.0, 7_860.0, 8_440.0, 9_020.0, 9_536.0]
        .into_iter()
        .enumerate()
    {
        let whole = [(low, at(low) - 150.0), (high, at(high) - 150.0), (high, at(high)), (low, at(low))];
        // Above the main roof, and above the wing's where that reaches
        let cut = keep(&whole, (-PITCH, 1.0, -EAVE));
        let cut = if x < 4_900.0 { keep(&cut, (0.0, 1.0, -east().at((x, 0.0)))) } else { cut };
        let rafter: Tag = tag("Porch rafter", Look::Lumber, Stage::Trusses, 50 + i as u32);
        house.prism(rafter, Axis::X, &cut, x, x + STUD)?;
    }
    Ok(())
}
