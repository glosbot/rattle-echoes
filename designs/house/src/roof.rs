// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The roof on the trusses: boards, membrane, shingles, caps, and the edges at the eaves and gables.

use crate::kit::{Axis, House, Plan, Side, Slope, Stage, keep, tag, within, without};
use crate::looks::Look;
use crate::plan::{CHIMNEY, DEPTH, EAVE, EAVES, GABLE, LENGTH, OUT, OUTLINE, PITCH, WING};
use crate::skin::{SHEATHING, SIDING, TOP, layers};
use echoes_kernel::Result;

/// The front edge of the porch roof.
pub const PORCH_EAVE: f64 = -1_800.0;
/// Where the porch roof meets the main one.
pub const PORCH_TOP: f64 = 1_200.0;
/// The east edge of the porch roof.
pub const PORCH_END: f64 = 9_900.0;
/// The upper side of the rafters at the front edge of the porch.
const PORCH_LOW: f64 = 2_800.0;
/// The front edge of the roof of the wing.
const FRONT: f64 = -OUT - GABLE;
/// Thickness of the boards, measured straight up, and of the membrane.
const DECK: f64 = 18.0;
const MEMBRANE: f64 = 3.0;
/// The top of the membrane above the rafters.
const BED: f64 = DECK + MEMBRANE;
/// One row of shingles on the plan, and how thick it is at its lower and its upper edge.
const ROW: f64 = 190.0;
const THICK: (f64, f64) = (16.0, 5.0);
/// How deep the boards at the edges reach below the rafters' upper side.
const FASCIA: f64 = 180.0;
/// The underside of the eaves.
const SOFFIT: f64 = 2_588.0;

/// The upper side of the rafters of the main roof, towards the front.
pub fn south() -> Slope {
    Slope(0.0, PITCH, EAVE)
}

/// The same towards the back.
pub fn north() -> Slope {
    Slope(0.0, -PITCH, EAVE + PITCH * DEPTH)
}

/// The west half of the wing's roof.
pub fn west() -> Slope {
    Slope(PITCH, 0.0, EAVE)
}

/// Its east half.
pub fn east() -> Slope {
    Slope(-PITCH, 0.0, EAVE + PITCH * WING)
}

/// The flatter roof of the porch.
pub fn porch() -> Slope {
    let top = south().at((0.0, PORCH_TOP));
    let rise = (top - PORCH_LOW) / (PORCH_TOP - PORCH_EAVE);
    Slope(0.0, rise, top - rise * PORCH_TOP)
}

/// Where the east half of the wing's roof meets the porch roof, at a place y.
fn valley(y: f64) -> f64 {
    WING - (porch().at((0.0, y)) - EAVE) / PITCH
}

/// One plane of the roof, or a convex piece of it.
struct Plane {
    outline: Vec<(f64, f64)>,
    slope: Slope,
    /// The place of the eave, and the direction from it to the ridge.
    eave: f64,
    up: (f64, f64),
}

fn planes() -> Vec<Plane> {
    let (half, ridge) = (WING / 2.0, DEPTH / 2.0);
    let (left, right) = (-GABLE, LENGTH + GABLE);
    let plane = |outline: &[(f64, f64)], slope, eave, up| Plane { outline: outline.to_vec(), slope, eave, up };
    let (back, front) = (DEPTH + EAVES, -EAVES);
    let low = valley(PORCH_EAVE);
    vec![
        plane(&[(left, ridge), (right, ridge), (right, back), (left, back)], north(), -back, (0.0, -1.0)),
        plane(&[(left, left), (half, half), (half, ridge), (left, ridge)], south(), front, (0.0, 1.0)),
        plane(
            &[(half, half), (WING - PORCH_TOP, PORCH_TOP), (PORCH_END, PORCH_TOP), (PORCH_END, ridge), (half, ridge)],
            south(),
            front,
            (0.0, 1.0),
        ),
        plane(&[(PORCH_END, front), (right, front), (right, ridge), (PORCH_END, ridge)], south(), front, (0.0, 1.0)),
        plane(&[(-EAVES, FRONT), (half, FRONT), (half, half), (-EAVES, -EAVES)], west(), -EAVES, (1.0, 0.0)),
        plane(
            &[(half, FRONT), (low, FRONT), (low, PORCH_EAVE), (WING - PORCH_TOP, PORCH_TOP), (half, half)],
            east(),
            -WING - EAVES,
            (-1.0, 0.0),
        ),
        plane(
            &[(low, PORCH_EAVE), (PORCH_END, PORCH_EAVE), (PORCH_END, PORCH_TOP), (WING - PORCH_TOP, PORCH_TOP)],
            porch(),
            PORCH_EAVE,
            (0.0, 1.0),
        ),
    ]
}

impl Plane {
    /// The rectangle of the plan between two distances from the eave and two places along it.
    fn tile(&self, up: (f64, f64), along: (f64, f64)) -> Plan {
        let (a, b) = (self.eave + up.0, self.eave + up.1);
        if self.up.0 == 0.0 {
            let (a, b) = (a * self.up.1, b * self.up.1);
            ((along.0, a.min(b)), (along.1, a.max(b)))
        } else {
            let (a, b) = (a * self.up.0, b * self.up.0);
            ((a.min(b), along.0), (a.max(b), along.1))
        }
    }

    /// How far it reaches from the eave, and from where to where along it.
    fn reach(&self) -> (f64, (f64, f64)) {
        let up = |p: &(f64, f64)| p.0 * self.up.0 + p.1 * self.up.1 - self.eave;
        let along = |p: &(f64, f64)| if self.up.0 == 0.0 { p.0 } else { p.1 };
        let most = self.outline.iter().map(up).fold(0.0, f64::max);
        let from = self.outline.iter().map(along).fold(f64::MAX, f64::min);
        let to = self.outline.iter().map(along).fold(f64::MIN, f64::max);
        (most, (from, to))
    }

    /// Lays pieces of this size in rows from the eave to the ridge, each row moved along by a part of a piece, cut to
    /// the plane and around the chimney. `lay` gets the number of the row and the outline.
    fn rows(
        &self,
        (height, length): (f64, f64),
        shift: impl Fn(u32) -> f64,
        mut lay: impl FnMut(u32, &[(f64, f64)]) -> Result<()>,
    ) -> Result<()> {
        let (most, (from, to)) = self.reach();
        let shaft = ((CHIMNEY[0] - 58.0, CHIMNEY[1] - 58.0), (CHIMNEY[2] + 58.0, CHIMNEY[3] + 58.0));
        for row in 0..(most / height).ceil() as u32 {
            let up = (f64::from(row) * height, f64::from(row + 1) * height);
            // Counted from 0 on the plan, so that the rows of neighbouring planes fit together
            let mut place = ((from / length).floor() - 1.0) * length + shift(row);
            while place < to {
                let piece = within(&self.outline, self.tile(up, (place, place + length)));
                place += length;
                if piece.len() < 3 {
                    continue;
                }
                for part in without(&piece, shaft) {
                    lay(row, &part)?;
                }
            }
        }
        Ok(())
    }
}

/// Boards, membrane, shingles and caps.
pub fn cover(house: &mut House) -> Result<()> {
    for plane in planes() {
        let slope = plane.slope;
        let steep = (1.0 + slope.0 * slope.0 + slope.1 * slope.1).sqrt();
        plane.rows(
            (1_220.0 / steep, 2_440.0),
            |row| f64::from(row % 2) * 1_220.0,
            |_, piece| house.slab(tag("Roof board", Look::Osb, Stage::Deck, 0), piece, slope, slope.up(DECK)),
        )?;
        plane.rows(
            (1_000.0 / steep, 16_000.0),
            |_| 0.0,
            |_, piece| {
                let tag = tag("Roof membrane", Look::Membrane, Stage::Membrane, 0);
                house.slab(tag, piece, slope.up(DECK), slope.up(BED))
            },
        )?;
        plane.rows(
            (ROW, 1_000.0),
            |row| f64::from(row % 3) * 333.0,
            |row, piece| {
                // Thicker at the lower edge of the row
                let fall = (THICK.0 - THICK.1) / ROW;
                let base = f64::from(row) * ROW + plane.eave;
                let top = Slope(
                    slope.0 - fall * plane.up.0,
                    slope.1 - fall * plane.up.1,
                    slope.2 + BED + THICK.0 + fall * base,
                );
                house.slab(tag("Shingles", Look::Shingle, Stage::Shingles, 0), piece, slope.up(BED), top)
            },
        )?;
    }
    caps(house)
}

/// The caps on both ridges, a pair of leaves each.
fn caps(house: &mut House) -> Result<()> {
    let of = tag("Ridge cap", Look::Shingle, Stage::Shingles, 1);
    let mut ridge = |axis, middle: f64, from: f64, to: f64| -> Result<()> {
        let top = EAVE + PITCH * middle + BED + THICK.0 + 1.0;
        let count = ((to - from) / 300.0).round();
        for i in 0..count as u32 {
            let at = |i: u32| from + (to - from) * f64::from(i) / count;
            for side in [-1.0, 1.0] {
                let edge = middle + side * 130.0;
                let leaf = [
                    (middle, top),
                    (edge, top - 130.0 * PITCH),
                    (edge, top - 130.0 * PITCH + 10.0),
                    (middle, top + 14.0),
                ];
                house.prism(of, axis, &leaf, at(i), at(i + 1))?;
            }
        }
        Ok(())
    };
    ridge(Axis::X, DEPTH / 2.0, -GABLE, LENGTH + GABLE)?;
    ridge(Axis::Y, WING / 2.0, FRONT, WING / 2.0 - 165.0)
}

/// The walls of the three gables above the siding, and all boards at the edges of the roofs.
pub fn edges(house: &mut House) -> Result<()> {
    gables(house)?;
    rakes(house)?;
    eaves(house)?;
    porch_end(house)
}

fn gables(house: &mut House) -> Result<()> {
    let board = layers(&OUTLINE, (0.0, SHEATHING));
    let face = layers(&OUTLINE, (SHEATHING, SIDING));
    // The side of the outline, where its gable begins along it, and its width
    for (i, start, width) in [(0, 0.0, WING), (3, 0.0, DEPTH), (5, 0.0, DEPTH)] {
        let side: Side = board[i].side;
        // From the soffit of the overhang downward
        let top = |u: f64| EAVE - 14.0 + PITCH * (u - start).min(start + width - u);
        let middle = start + width / 2.0;
        // The west side is longer than its gable, which begins at the back
        for (layer, name, look, stage, wide, low, reach) in [
            (&board[i], "Gable board", Look::Osb, Stage::Sheathing, 1_220.0, TOP, (0.0, SHEATHING)),
            (&face[i], "Gable siding", Look::Cedar, Stage::Siding, 145.0, TOP + 115.0, (SHEATHING, SIDING)),
        ] {
            let from = layer.along.0;
            let to = if i == 5 { DEPTH } else { layer.along.1 };
            let count = ((to - from) / wide).ceil();
            for k in 0..count as u32 {
                let gap = if look == Look::Cedar { 3.0 } else { 0.0 };
                let (a, b) = (from + (to - from) * f64::from(k) / count, from + (to - from) * f64::from(k + 1) / count);
                let (a, b) = (a + gap, b - gap);
                let mut outline = vec![(a, low), (b, low), (b, top(b))];
                if a < middle && b > middle {
                    outline.push((middle, top(middle)));
                }
                outline.push((a, top(a)));
                if top(a) < low + 5.0 || top(b) < low + 5.0 {
                    outline = keep(&[(a, low), (b, low), (b, 9_000.0), (a, 9_000.0)], (PITCH, -1.0, top(start)));
                    outline = keep(&outline, (-PITCH, -1.0, top(start) + PITCH * (2.0 * start + width)));
                    if outline.len() < 3 {
                        continue;
                    }
                }
                let plan: Vec<_> = outline.iter().map(|(u, z)| (side.point(*u, 0.0), *z)).collect();
                let (p, q) = (side.point(0.0, reach.0), side.point(0.0, reach.1));
                let tag = tag(name, look, stage, 0);
                if side.is_level() {
                    let outline: Vec<_> = plan.iter().map(|(p, z)| (p.0, *z)).collect();
                    house.prism(tag, Axis::Y, &outline, p.1.min(q.1), p.1.max(q.1))?;
                } else {
                    let outline: Vec<_> = plan.iter().map(|(p, z)| (p.1, *z)).collect();
                    house.prism(tag, Axis::X, &outline, p.0.min(q.0), p.0.max(q.0))?;
                }
            }
        }
        // The board between the siding and the gable
        let whole = face[i].along;
        let to = if i == 5 { DEPTH } else { whole.1 };
        let plan = side.area((whole.0, to), (SHEATHING, SHEATHING + 34.0));
        house.over(tag("Band board", Look::White, Stage::Siding, 0), plan, TOP, TOP + 112.0)?;
    }
    Ok(())
}

/// The slanted boards at the gables, and the sheets below the overhang there.
fn rakes(house: &mut House) -> Result<()> {
    let of = |name| tag(name, Look::White, Stage::Siding, 0);
    let mut rake = |axis, slope: &dyn Fn(f64) -> f64, (a, b): (f64, f64), (from, to): (f64, f64)| {
        let outline = [(a, slope(a) - FASCIA), (b, slope(b) - FASCIA), (b, slope(b) + DECK), (a, slope(a) + DECK)];
        house.prism(of("Rake board"), axis, &outline, from, to)
    };
    let (back, ridge) = (DEPTH + EAVES, DEPTH / 2.0);
    let (up, down) = (|y: f64| south().at((0.0, y)), |y: f64| north().at((0.0, y)));
    rake(Axis::X, &up, (-GABLE, ridge), (-GABLE - 25.0, -GABLE))?;
    rake(Axis::X, &down, (ridge, back), (-GABLE - 25.0, -GABLE))?;
    rake(Axis::X, &up, (-EAVES, ridge), (LENGTH + GABLE, LENGTH + GABLE + 25.0))?;
    rake(Axis::X, &down, (ridge, back), (LENGTH + GABLE, LENGTH + GABLE + 25.0))?;
    let (up, down) = (|x: f64| west().at((x, 0.0)), |x: f64| east().at((x, 0.0)));
    let low = valley(PORCH_EAVE);
    rake(Axis::Y, &up, (-EAVES, WING / 2.0), (FRONT - 25.0, FRONT))?;
    rake(Axis::Y, &down, (WING / 2.0, low), (FRONT - 25.0, FRONT))?;
    let flat = |y: f64| porch().at((0.0, y));
    rake(Axis::X, &flat, (PORCH_EAVE, 500.0), (PORCH_END, PORCH_END + 25.0))?;

    let mut sheet = |(low, high): Plan, slope: Slope| {
        let outline = [low, (high.0, low.1), high, (low.0, high.1)];
        house.slab(of("Soffit"), &outline, slope.up(-12.0), slope)
    };
    let gap = SIDING + 2.0;
    sheet(((-GABLE, -GABLE), (-gap, ridge)), south())?;
    sheet(((-GABLE, ridge), (-gap, back)), north())?;
    sheet(((LENGTH + gap, -EAVES), (LENGTH + GABLE, ridge)), south())?;
    sheet(((LENGTH + gap, ridge), (LENGTH + GABLE, back)), north())?;
    sheet(((-EAVES, FRONT), (WING / 2.0, -OUT - gap)), west())?;
    sheet(((WING / 2.0, FRONT), (low, -OUT - gap)), east())
}

/// The boards along the eaves and the level sheets below them.
fn eaves(house: &mut House) -> Result<()> {
    let (left, right) = (-GABLE, LENGTH + GABLE);
    let (front, back) = (-EAVES, DEPTH + EAVES);
    let low = valley(PORCH_EAVE);
    let edge = EAVE - PITCH * EAVES;
    let of = |name| tag(name, Look::White, Stage::Siding, 0);
    let mut board = |plan: Plan, top: f64| house.over(of("Fascia"), plan, top - FASCIA + 40.0, top + DECK);
    board(((left, back), (right, back + 25.0)), edge)?;
    board(((PORCH_END + 25.0, front - 25.0), (right, front)), edge)?;
    board(((-EAVES - 25.0, FRONT), (-EAVES, -EAVES)), edge)?;
    board(((low, PORCH_EAVE - 25.0), (PORCH_END, PORCH_EAVE)), porch().at((0.0, PORCH_EAVE)))?;
    board(((low, FRONT), (low + 25.0, PORCH_EAVE - 25.0)), east().at((low, 0.0)))?;

    let gap = SIDING + 14.0;
    let mut sheet = |plan: Plan| house.over(of("Soffit"), plan, SOFFIT, SOFFIT + 12.0);
    sheet(((left, DEPTH + gap), (right, back)))?;
    sheet(((PORCH_END, front), (right, -gap)))?;
    sheet(((-EAVES, FRONT), (-gap, -EAVES)))?;
    // The end of the wing's eave, where the main gable goes on
    let piece = [(-EAVES, -EAVES), (-gap, -EAVES), (-gap, -EAVES + 25.0), (-EAVES, -EAVES + 25.0)];
    let end = Slope(0.0, 0.0, SOFFIT);
    house.slab(of("End of the eave"), &piece, end, west().up(-14.0))?;
    // The gutters at the long eaves
    let gutter = tag("Gutter", Look::Black, Stage::Siding, 0);
    house.block(gutter, (left, back + 25.0, edge - 110.0), (right, back + 135.0, edge - 5.0))?;
    house.block(gutter, (PORCH_END + 25.0, front - 135.0, edge - 110.0), (right, front - 25.0, edge - 5.0))
}

/// The east end of the porch roof: boards between it and the main roof.
fn porch_end(house: &mut House) -> Result<()> {
    let of = tag("Porch end", Look::Cedar, Stage::Siding, 0);
    let under = |y: f64| porch().at((0.0, y)) - 14.0;
    let above = |y: f64| south().at((0.0, y)) - 60.0;
    let (from, to) = (PORCH_END - 25.0, PORCH_END);
    let gap = -(SIDING + 14.0);
    let box_end = [(-EAVES, SOFFIT), (gap, SOFFIT), (gap, under(gap)), (-EAVES, under(-EAVES))];
    house.prism(of, Axis::X, &box_end, from, to)?;
    let cheek = [(gap, 2_872.0), (0.0, above(0.0)), (900.0, above(900.0)), (900.0, under(900.0)), (gap, under(gap))];
    house.prism(of, Axis::X, &cheek, from, to)?;
    // Above the beam, and the sheet below the overhang
    let inner = [(-1_430.0, 2_520.0), (gap, 2_520.0), (gap, under(gap)), (-1_430.0, under(-1_430.0))];
    house.prism(of, Axis::X, &inner, 9_576.0, 9_600.0)?;
    let outline = [(9_602.0, PORCH_EAVE), (from, PORCH_EAVE), (from, -SIDING - 14.0), (9_602.0, -SIDING - 14.0)];
    house.slab(tag("Soffit", Look::White, Stage::Siding, 0), &outline, porch().up(-12.0), porch())
}
