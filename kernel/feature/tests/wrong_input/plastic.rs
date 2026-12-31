// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `plastic`: parts of housings.

use crate::fix::{BAD, Fix, NAN, PLACES, Table, either};
use body::Body;
use feature::Axis;
use feature::plastic::{
    Beam, Boss, BossRibs, Grid, Grille, Hook, Lip, Opening, Rest, Rib, RoundRib, ScrewBoss, Step, Web, boss, grille,
    groove, lip, openings, rest, rib, round_rib, round_slot, screw_boss, slot, snap_hook, snap_window, web,
};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;

fn one(body: &Body) -> Vec<&Body> {
    vec![body]
}

/// The floor of the block: parts stand on it.
const ON_TOP: Frame = Frame { origin: Vec3::new(0.0, 0.0, 20.0), x: Vec3::X, y: Vec3::Y, z: Vec3::Z };

fn line(a: Vec3, b: Vec3) -> (u32, Segment) {
    let way = b - a;
    let curve = Curve::Line { origin: a, direction: way / way.length() };
    (0, Segment { curve, start: 0.0, end: way.length() })
}

fn square(side: f64) -> Vec<Border> {
    let h = side / 2.0;
    let at = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Vec3::new(x, y, 0.0));
    vec![(0..4).map(|i| (i as u32, line(at[i], at[(i + 1) % 4]).1)).collect()]
}

fn finite(value: Result<f64>) -> Result<()> {
    if value?.is_finite() { Ok(()) } else { Err(Error::broken("a result that is no number")) }
}

const BOSS: Boss = Boss { diameter: 8.0, draft: 0.0, foot: 0.0, ribs: None, step: Step::None, hole: None, back: None };

fn on_the_block(f: &mut Fix, what: &Boss, place: Frame) -> Result<()> {
    let body = boss(&mut f.shapes, &f.block, &place, what);
    either(f, body, one)
}

#[test]
fn bosses_and_grilles() {
    let mut table = Table(Vec::new());
    table.add("boss, ordinary", "", |f| on_the_block(f, &BOSS, ON_TOP));
    table.each("boss diameter", "?", &BAD, |f, diameter| on_the_block(f, &Boss { diameter, ..BOSS }, ON_TOP));
    table.each("boss draft", "?", &BAD, |f, draft| on_the_block(f, &Boss { draft, ..BOSS }, ON_TOP));
    table.each("boss foot", "?", &BAD, |f, foot| on_the_block(f, &Boss { foot, ..BOSS }, ON_TOP));
    table.each("boss collar", "?", &BAD, |f, v| {
        on_the_block(f, &Boss { step: Step::Collar { diameter: v, height: 2.0 }, ..BOSS }, ON_TOP)?;
        on_the_block(f, &Boss { step: Step::Recess { diameter: 4.0, depth: v }, ..BOSS }, ON_TOP)
    });
    table.each("boss ribs", "?", &BAD, |f, v| {
        let ribs = BossRibs { count: 4, thickness: v, below: 1.0, slope: 0.5, turn: 0.0 };
        on_the_block(f, &Boss { ribs: Some(ribs), ..BOSS }, ON_TOP)
    });
    table.each("boss rib slope", "?", &BAD, |f, v| {
        let ribs = BossRibs { count: 4, thickness: 1.0, below: v, slope: v, turn: v };
        on_the_block(f, &Boss { ribs: Some(ribs), ..BOSS }, ON_TOP)
    });
    for count in [0, 1, u32::MAX] {
        table.add(format!("boss with {count} ribs"), "?", move |f| {
            let ribs = BossRibs { count, thickness: 1.0, below: 1.0, slope: 0.5, turn: 0.0 };
            on_the_block(f, &Boss { ribs: Some(ribs), ..BOSS }, ON_TOP)
        });
    }
    for (name, place) in [
        ("NaN", Frame { origin: Vec3::X * NAN, ..ON_TOP }),
        ("1e300", Frame { origin: Vec3::Z * 1e300, ..ON_TOP }),
        ("no axes", Frame { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO, ..ON_TOP }),
    ] {
        table.add(format!("boss, place {name}"), "?", move |f| on_the_block(f, &BOSS, place));
    }
    table.add("boss on a sheet", "?", |f| {
        let body = boss(&mut f.shapes, &f.sheet, &ON_TOP, &BOSS);
        either(f, body, one)
    });
    table.add("boss on another table", "?", |f| {
        let body = boss(&mut f.shapes, &f.other, &ON_TOP, &BOSS);
        either(f, body, one)
    });
    table.each("screw boss gap", "?", &BAD, |f, gap| {
        let joint = ScrewBoss { lower: BOSS, upper: BOSS, gap };
        let bodies = screw_boss(&mut f.shapes, [&f.block, &f.block], &ON_TOP, &joint);
        either(f, bodies, |b: &[Body; 2]| b.iter().collect())
    });
    let grid = Grid { start: Vec3::ZERO, step: [4.0, 4.0], shifted: false, turn: 0.0 };
    let base = Grille { opening: Opening::Round(2.0), grid, margin: 1.0, depth: None };
    let cut = |f: &mut Fix, what: &Grille, outline: &[Border]| {
        let body = grille(&mut f.shapes, &f.block, &ON_TOP, outline, what);
        either(f, body, one)
    };
    table.add("grille, ordinary", "", move |f| cut(f, &base, &square(20.0)));
    table.add("grille without outline", "?", move |f| cut(f, &base, &[]));
    table.add("openings without outline", "?", move |_| openings(&[], &base).map(drop));
    for number in [NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300, -1.0, 0.0, 1e-300, 1e-7] {
        for which in 0..7 {
            table.add(format!("grille {which} with {number:e}"), "?", move |f| {
                let mut what = base;
                match which {
                    0 => what.opening = Opening::Square(number),
                    1 => what.opening = Opening::Slot { length: number, width: 1.0 },
                    2 => what.grid.step = [number, 4.0],
                    3 => what.grid.start = Vec3::X * number,
                    4 => what.grid.turn = number,
                    5 => what.margin = number,
                    _ => what.depth = Some(number),
                }
                openings(&square(20.0), &what).map(drop)?;
                cut(f, &what, &square(20.0))
            });
        }
    }
    table.run();
}

#[test]
fn ribs_webs_rests_lips_and_snaps() {
    let mut table = Table(Vec::new());
    let across = || vec![line(Vec3::new(-20.0, 0.0, 0.0), Vec3::new(20.0, 0.0, 0.0))];
    // A plane above the block, the line in it and the rib down towards it
    const ABOVE: Frame = Frame { origin: Vec3::new(0.0, 0.0, 15.0), ..ON_TOP };
    for number in [f64::NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300, -1.0, 0.0, 1e-300, 1.0] {
        for which in 0..8 {
            table.add(format!("rib and slot {which} with {number:e}"), "?", move |f| {
                let line = across();
                let mut what =
                    Rib { place: ABOVE, line: &line, towards: -Vec3::Z, sides: [1.0, 1.0], depth: None, extend: true };
                match which {
                    0 => what.sides = [number, 1.0],
                    1 => what.depth = Some(number),
                    2 => what.towards = Vec3::Z * number,
                    3 => what.place.origin = Vec3::Z * number,
                    4 => what.sides = [number, number],
                    _ => {}
                }
                let body = rib(&mut f.shapes, &f.block, &what);
                either(f, body, one)?;
                let body = slot(&mut f.shapes, &f.block, &what);
                either(f, body, one)
            });
            table.add(format!("round rib {which} with {number:e}"), "?", move |f| {
                let line = vec![line(Vec3::new(3.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0))];
                let axis = Axis { origin: ON_TOP.origin, direction: Vec3::Z };
                let mut what = RoundRib {
                    place: ABOVE,
                    line: &line,
                    axis,
                    inwards: true,
                    depth: None,
                    angles: None,
                    extend: true,
                };
                match which {
                    0 => what.depth = Some(number),
                    1 => what.angles = Some([0.0, number]),
                    2 => what.axis.direction = Vec3::Z * number,
                    3 => what.axis.origin = Vec3::X * number,
                    4 => what.place.origin = Vec3::Z * number,
                    _ => {}
                }
                let body = round_rib(&mut f.shapes, &f.block, &what);
                either(f, body, one)?;
                let body = round_slot(&mut f.shapes, &f.block, &what);
                either(f, body, one)
            });
            table.add(format!("web {which} with {number:e}"), "?", move |f| {
                let line = across();
                let mut what =
                    Web { place: ABOVE, lines: &line, thickness: 1.0, depth: Some(6.0), draft: 0.0, extend: true };
                match which {
                    0 => what.thickness = number,
                    1 => what.depth = Some(number),
                    2 => what.draft = number,
                    3 => what.place.origin = Vec3::Z * number,
                    _ => {}
                }
                let body = web(&mut f.shapes, &f.block, &what);
                either(f, body, one)
            });
            table.add(format!("rest {which} with {number:e}"), "?", move |f| {
                let borders = square(10.0);
                let mut what = Rest { place: ON_TOP, borders: &borders, wall: None };
                match which {
                    0 => what.wall = Some(number),
                    1 => what.place.origin = Vec3::Z * number,
                    _ => {}
                }
                let body = rest(&mut f.shapes, &f.block, &what);
                either(f, body, one)
            });
        }
        table.add(format!("lip with {number:e}"), "?", move |f| {
            let base = Lip { outside: true, edges: None, width: 2.0, height: 2.0, draft: 0.0 };
            for what in [
                Lip { width: number, ..base.clone() },
                Lip { height: number, ..base.clone() },
                Lip { draft: number, ..base.clone() },
            ] {
                let body = lip(&mut f.shapes, &f.block, &f.parts, 0, &what);
                either(f, body, one)?;
                let body = groove(&mut f.shapes, &f.block, &f.parts, 0, &what, [0.1, 0.1]);
                either(f, body, one)?;
            }
            let body = groove(&mut f.shapes, &f.block, &f.parts, 0, &base, [number, number]);
            either(f, body, one)
        });
    }
    for face in PLACES {
        table.add(format!("lip on face {face}"), if face >= 6 { "face" } else { "?" }, move |f| {
            let what = Lip { outside: true, edges: None, width: 2.0, height: 2.0, draft: 0.0 };
            let body = lip(&mut f.shapes, &f.block, &f.parts, face, &what);
            either(f, body, one)
        });
    }
    for edges in [vec![], vec![0, 0], vec![99], vec![u32::MAX]] {
        table.add(format!("lip along {edges:?}"), "?", move |f| {
            let what = Lip { outside: true, edges: Some(edges.clone()), width: 2.0, height: 2.0, draft: 0.0 };
            let body = lip(&mut f.shapes, &f.block, &f.parts, 0, &what);
            either(f, body, one)
        });
    }
    let beam = Beam { length: 12.0, thickness: [1.5, 1.0], width: [5.0, 4.0] };
    let hook = Hook { beam, undercut: 1.0, hold: 1.5, lead: 0.5, land: 1.0, tip: 0.5, foot: 0.5 };
    for number in [f64::NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300, -1.0, 0.0, 1e-300] {
        for which in 0..9 {
            table.add(format!("snap {which} with {number:e}"), "?", move |f| {
                let mut what = hook;
                match which {
                    0 => what.beam.length = number,
                    1 => what.beam.thickness = [number, 1.0],
                    2 => what.beam.width = [5.0, number],
                    3 => what.undercut = number,
                    4 => what.hold = number,
                    5 => what.lead = number,
                    6 => what.land = number,
                    7 => what.tip = number,
                    _ => what.foot = number,
                }
                let body = snap_hook(&mut f.shapes, &ON_TOP, &what);
                either(f, body, one)?;
                let body = snap_window(&mut f.shapes, &f.block, &ON_TOP, &what, 0.2, None);
                either(f, body, one)
            });
        }
        table.add(format!("window room and depth {number:e}"), "?", move |f| {
            let body = snap_window(&mut f.shapes, &f.block, &ON_TOP, &hook, number, None);
            either(f, body, one)?;
            let body = snap_window(&mut f.shapes, &f.block, &ON_TOP, &hook, 0.2, Some(number));
            either(f, body, one)
        });
        table.add(format!("what a hook bears, {number:e}"), "?", move |_| {
            // Each may refuse; what comes back is a number
            for value in [
                hook.beam.strain(number),
                hook.beam.deflection(number),
                hook.beam.force(number, 2000.0),
                hook.beam.force(1.0, number),
                hook.push(number, 0.3),
                hook.push(2000.0, number),
                hook.pull(number, 0.3),
                hook.pull(2000.0, number),
            ] {
                if value.is_ok() {
                    finite(value)?;
                }
            }
            Ok(())
        });
    }
    table.run();
}
