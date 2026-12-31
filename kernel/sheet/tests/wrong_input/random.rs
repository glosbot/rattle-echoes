// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mixtures of ordinary and wrong values, from a generator with a fixed start: whatever comes back is a sound sheet, its
//! flat pattern has an area, and its body, where it has one, is closed, finite and holds a volume.

use crate::rules::{INF, NAN};
use area2d::Border;
use body::{Shapes, examine};
use geom::{Curve, Frame, Segment};
use num::{Result, Vec2, Vec3};
use sheet::{
    Allowance, Contour, Corner, CornerRelief, Datum, Extent, Flange, Fold, FoldLine, Form, FormKind, Hem, HemPlace,
    Jog, LoftStyle, LoftedFlange, Position, Punch, Relief, ReliefShape, Rule, Sheet,
};

/// The border through these corners, whatever numbers they are made of.
fn polygon(corners: &[(f64, f64)]) -> Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    let side = |i: usize| {
        let way = at(i + 1) - at(i);
        let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap_or(Vec3::X) };
        (i as u32, Segment { curve, start: 0.0, end: way.length() })
    };
    (0..corners.len()).map(side).collect()
}

fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Border {
    polygon(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

/// A small generator of numbers (xorshift of G. Marsaglia), so that every run tries the same.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn coin(&mut self) -> bool {
        self.below(2) == 0
    }

    /// An ordinary number from `low` to `high`, sometimes a wrong one.
    fn value(&mut self, low: f64, high: f64) -> f64 {
        let wrong = [0.0, -1.0, NAN, INF, 1e300, 1e-300, 1e12];
        if self.below(14) == 0 {
            wrong[self.below(wrong.len() as u64) as usize]
        } else {
            low + (high - low) * self.below(1001) as f64 / 1000.0
        }
    }

    fn point(&mut self) -> Vec2 {
        Vec2::new(self.value(-5.0, 65.0), self.value(-5.0, 45.0))
    }

    fn rule(&mut self) -> Rule {
        let mut rule = Rule::new(self.value(0.5, 3.0));
        rule.radius = self.value(0.0, 4.0);
        rule.gap = self.value(0.1, 3.0);
        rule.allowance = if self.below(4) == 0 { Allowance::Din6935 } else { Allowance::K(self.value(0.2, 0.5)) };
        rule.relief = self.relief();
        rule
    }

    fn relief(&mut self) -> Relief {
        let shapes = [ReliefShape::Straight, ReliefShape::Round, ReliefShape::Pointed, ReliefShape::Tear];
        Relief { shape: shapes[self.below(4) as usize], width: self.value(0.5, 3.0), depth: self.value(0.0, 3.0) }
    }

    fn extent(&mut self) -> Extent {
        match self.below(3) {
            0 => Extent::Full,
            1 => Extent::Middle(self.value(5.0, 30.0)),
            _ => Extent::Offsets(self.value(-2.0, 10.0), self.value(-2.0, 10.0)),
        }
    }

    fn flange(&mut self) -> Flange {
        let datums = [Datum::Outer, Datum::Inner, Datum::Leg];
        let positions = [Position::Inside, Position::Outside, Position::Adjacent, Position::Tangent];
        Flange {
            angle: self.value(-2.5, 2.5),
            height: self.value(2.0, 25.0),
            datum: datums[self.below(3) as usize],
            position: positions[self.below(4) as usize],
            extent: self.extent(),
            radius: if self.coin() { None } else { Some(self.value(0.0, 4.0)) },
            relief: if self.coin() { None } else { Some(self.relief()) },
            lean: if self.below(4) == 0 { [self.value(-0.5, 0.5), 0.0] } else { [0.0; 2] },
        }
    }

    fn hem(&mut self) -> Hem {
        let (radius, length, gap) = (self.value(0.5, 3.0), self.value(3.0, 12.0), self.value(0.0, 1.0));
        match self.below(6) {
            0 => Hem::Flat { length, gap },
            1 => Hem::Open { radius, length },
            2 => Hem::Rolled { radius, angle: self.value(2.0, 5.5) },
            3 => Hem::Teardrop { radius, length, gap },
            4 => Hem::Rope { radius, length, foot: self.value(1.0, 5.0), gap },
            _ => Hem::Double { length, inner: self.value(2.0, 8.0), gap },
        }
    }

    fn form(&mut self) -> FormKind {
        let (a, b, c) = (self.value(6.0, 20.0), self.value(4.0, 10.0), self.value(0.5, 4.0));
        match self.below(5) {
            0 => FormKind::Louvre { length: a, width: b, height: c },
            1 => FormKind::Bead { length: a, width: b, height: c },
            2 => FormKind::Bridge { length: a, width: b, height: c },
            3 => FormKind::Dimple { radius: b, height: c, angle: self.value(0.5, 1.6), hole: self.value(0.0, 2.0) },
            _ => FormKind::Collar { radius: b / 2.0, wall: self.value(0.3, 1.0), height: c },
        }
    }
}

/// One step on a sheet, with places and numbers that are mostly its own.
fn changed(dice: &mut Dice, sheet: &Sheet) -> Result<Sheet> {
    let edges = sheet.edges()?;
    let edge = edges[dice.below(edges.len() as u64) as usize];
    let panels = sheet.panels().len() as u64;
    let panel = if dice.below(12) == 0 { 1000 } else { dice.below(panels) as usize };
    let along = if dice.coin() { Vec2::new(0.0, 1.0) } else { Vec2::new(dice.value(-1.0, 1.0), 1.0) };
    let at = dice.point();
    match dice.below(14) {
        0 => sheet.flange(&edge, &dice.flange()),
        1 => {
            let extent = dice.extent();
            let place = HemPlace { up: dice.coin(), extent, ..HemPlace::default() };
            sheet.hem(&edge, &dice.hem(), &place)
        }
        2 => {
            let lines = [FoldLine::Middle, FoldLine::Start, FoldLine::End];
            let line = lines[dice.below(3) as usize];
            let fold = Fold { panel, at, along, angle: dice.value(-2.0, 2.0), radius: None, line };
            sheet.fold(&fold)
        }
        3 => {
            let jog =
                Jog { panel, at, along, height: dice.value(-8.0, 8.0), angle: dice.value(0.3, 1.6), radius: None };
            sheet.jog(&jog)
        }
        4 => sheet.bent_anew(dice.below(4) as usize, dice.value(-2.0, 2.0), dice.value(0.0, 4.0)),
        5 => sheet.stand_on(panel),
        6 => {
            let (w, h) = (dice.value(1.0, 8.0), dice.value(1.0, 8.0));
            let hole = rectangle(at.x, at.y, at.x + w, at.y + h);
            if dice.coin() { sheet.cut(&[hole]) } else { sheet.tab(panel, &[hole]) }
        }
        7 => {
            let punch = match dice.below(4) {
                0 => Punch::Round { radius: dice.value(0.5, 4.0) },
                1 => Punch::Slot { length: dice.value(3.0, 8.0), width: dice.value(1.0, 3.0) },
                2 => Punch::Regular { sides: dice.below(9) as u32, radius: dice.value(1.0, 4.0) },
                _ => Punch::Flattened { radius: dice.value(1.0, 4.0), flat: dice.value(-2.0, 2.0) },
            };
            sheet.punch(&punch, &[at, dice.point()], along)
        }
        8 => sheet.press(&[Form { panel, at, along, up: dice.coin(), kind: dice.form() }]),
        9 => {
            let corners = sheet.corners()?;
            let one = corners.get(dice.below(corners.len() as u64 + 1) as usize).copied().unwrap_or(at);
            if dice.coin() {
                sheet.round_corners(&[one], dice.value(0.5, 6.0))
            } else {
                sheet.bevel_corners(&[one], [dice.value(0.5, 6.0), dice.value(0.5, 6.0)])
            }
        }
        10 => sheet.rip(at, dice.point(), dice.value(0.1, 2.0)),
        11 => sheet.notched(dice.value(0.5, 2.0), dice.value(0.3, 2.0)),
        12 => {
            let other = edges[dice.below(edges.len() as u64) as usize];
            let corner = match dice.below(3) {
                0 => None,
                1 => Some(Corner::Meet { gap: dice.value(0.1, 2.0) }),
                _ => Some(Corner::Overlap { gap: dice.value(0.1, 2.0), share: dice.value(0.0, 1.0) }),
            };
            let relief = match dice.below(3) {
                0 => CornerRelief::Plain,
                1 => CornerRelief::Square(dice.value(0.5, 4.0)),
                _ => CornerRelief::Round(dice.value(0.5, 4.0)),
            };
            sheet.flanges(&[edge, other], &dice.flange(), corner, relief)
        }
        _ => {
            let other = edges[dice.below(edges.len() as u64) as usize];
            sheet.close_corner(&edge, &other, &Corner::Meet { gap: dice.value(0.1, 2.0) })
        }
    }
}

/// The flat pattern of a sheet has a size, and its body, where one is made, is sound.
fn sound(sheet: &Sheet, with_body: bool, what: &str) -> bool {
    let flat = sheet.flat_pattern().unwrap_or_else(|error| panic!("{what}: no flat pattern: {error}"));
    assert!(flat.area > 0.0 && flat.area.is_finite(), "{what}: area {}", flat.area);
    let ends = [flat.low.x, flat.low.y, flat.high.x, flat.high.y];
    assert!(ends.iter().all(|x| x.is_finite() && x.abs() < 1e7), "{what}: box {ends:?}");
    if !with_body {
        return false;
    }
    let mut shapes = Shapes::default();
    let Ok(body) = sheet.body(&mut shapes) else { return false };
    assert!(body.solid, "{what}: no solid");
    assert!(body.mesh.points.iter().all(|p| p.is_finite()), "{what}: a point of the body is not finite");
    let found = examine(&shapes, &body).unwrap_or_else(|error| panic!("{what}: the body has no faces: {error}"));
    let measure = found.1.unwrap_or_else(|error| panic!("{what}: the body has no measure: {error}"));
    assert!(measure.volume > 0.0 && measure.volume.is_finite(), "{what}: volume {}", measure.volume);
    true
}

fn contour(dice: &mut Dice) -> Result<Sheet> {
    let corners = [(0.0, 0.0), (dice.value(5.0, 30.0), 0.0), (dice.value(10.0, 40.0), dice.value(5.0, 30.0))];
    let line: Vec<Segment> = polygon(&corners).into_iter().take(2).map(|(_, s)| s).collect();
    let reach = [dice.value(-20.0, 0.0), dice.value(1.0, 30.0)];
    let contour = Contour { line: &line, left: dice.coin(), reach, radius: None };
    Sheet::contour(&dice.rule(), &Frame::WORLD, &contour)
}

#[test]
fn random_mixtures() {
    let mut dice = Dice(0x5eed_5ee7);
    let (mut taken, mut refused, mut bodies) = (0, 0, 0);
    for round in 0..600 {
        let start = if round % 5 == 0 {
            contour(&mut dice)
        } else {
            let (w, h) = (dice.below(41) as f64 + 20.0, dice.below(31) as f64 + 10.0);
            Sheet::flat(&dice.rule(), &Frame::WORLD, &[rectangle(0.0, 0.0, w, h)])
        };
        let mut now = match start {
            Ok(sheet) => sheet,
            Err(error) => {
                assert!(!error.text.is_empty());
                refused += 1;
                continue;
            }
        };
        taken += 1;
        sound(&now, false, &format!("round {round}, start"));
        for step in 0..4 {
            match changed(&mut dice, &now) {
                Ok(next) => {
                    let what = format!("round {round}, step {step}");
                    bodies += usize::from(sound(&next, taken % 4 == 0, &what));
                    taken += 1;
                    now = next;
                }
                Err(error) => {
                    assert!(!error.text.is_empty());
                    refused += 1;
                }
            }
        }
    }
    assert!(taken > 300 && refused > 300 && bodies > 30, "{taken} taken, {refused} refused, {bodies} bodies");
}

#[test]
fn random_lofted_flanges() {
    let mut dice = Dice(0x5eed_10f7);
    let (mut taken, mut refused) = (0, 0);
    for round in 0..100 {
        let (w, h) = (dice.value(20.0, 60.0), dice.value(20.0, 60.0));
        let (x, y) = (dice.value(-5.0, 15.0), dice.value(-5.0, 15.0));
        // The seam of the lower outline lies in the middle of a side
        let lower = polygon(&[(w / 2.0, 0.0), (w, 0.0), (w, h), (0.0, h), (0.0, 0.0)]);
        let upper = rectangle(x, y, x + dice.value(5.0, 40.0), y + dice.value(5.0, 40.0));
        let mut loft = LoftedFlange::new(&Rule::new(dice.value(0.5, 3.0)), lower, upper, dice.value(5.0, 40.0));
        loft.outside = dice.coin();
        loft.gap = dice.value(0.0, 1.0);
        if dice.below(3) == 0 {
            loft.style = LoftStyle::Facets(dice.value(0.1, 1.0));
        }
        let what = format!("loft {round}");
        match loft.flat_pattern() {
            Ok(flat) => {
                assert!(flat.area > 0.0 && flat.area.is_finite(), "{what}: area {}", flat.area);
                taken += 1;
            }
            Err(error) => {
                assert!(!error.text.is_empty(), "{what}");
                refused += 1;
            }
        }
        let mut shapes = Shapes::default();
        if round % 4 == 0
            && let Ok(body) = loft.body(&mut shapes)
        {
            let measure = examine(&shapes, &body).unwrap().1.unwrap();
            assert!(measure.volume > 0.0 && measure.volume.is_finite(), "{what}: volume {}", measure.volume);
        }
    }
    assert!(taken > 20 && refused > 10, "{taken} taken, {refused} refused");
}
