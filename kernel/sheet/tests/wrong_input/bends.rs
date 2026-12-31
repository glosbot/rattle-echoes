// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flanges, hems, folds, jogs, corners and joins: edges, panels and bends that are not there, and sizes that are none.

use crate::rules::{INF, NAN, NO, done, plate};
use crate::table::{Row, run};
use geom::Frame;
use num::{Result, Vec2, Vec3};
use sheet::{
    Chain, Corner, CornerRelief, Datum, Edge, Extent, Flange, Fold, FoldLine, Hem, HemPlace, Jog, Leg, Position,
    Relief, ReliefShape, Sheet,
};

fn edge() -> Edge {
    plate().edge_at(Vec2::new(40.0, 15.0)).unwrap()
}

fn flange(flange: Flange) -> Result<()> {
    done(plate().flange(&edge(), &flange))
}

fn hem(hem: Hem) -> Result<()> {
    done(plate().hem(&edge(), &hem, &HemPlace::default()))
}

fn chain(legs: Vec<Leg>) -> Result<()> {
    let chain = Chain { legs, position: Position::Adjacent, extent: Extent::Full, relief: None, lean: [0.0; 2] };
    done(plate().chain(&edge(), &chain))
}

fn fold() -> Fold {
    Fold {
        panel: 0,
        at: Vec2::new(20.0, 0.0),
        along: Vec2::new(0.0, 1.0),
        angle: 1.0,
        radius: None,
        line: FoldLine::Middle,
    }
}

fn jog() -> Jog {
    Jog { panel: 0, at: Vec2::new(10.0, 0.0), along: Vec2::new(0.0, 1.0), height: 5.0, angle: 1.0, radius: None }
}

/// A plate with a flange at one edge.
pub fn bent() -> Sheet {
    plate().flange(&edge(), &Flange::new(10.0)).unwrap()
}

fn two_edges() -> Vec<Edge> {
    vec![edge(), plate().edge_at(Vec2::new(20.0, 30.0)).unwrap()]
}

#[test]
fn flanges_and_chains() {
    let relief = |width: f64, depth: f64| Some(Relief { shape: ReliefShape::Straight, width, depth });
    assert!(relief(1.0, 1.0).is_some());
    let rows: &[Row] = &[
        ("height 0", || flange(Flange::new(0.0)), "within its bend"),
        ("height negative", || flange(Flange::new(-5.0)), "within its bend"),
        ("height NaN", || flange(Flange::new(NAN)), "within its bend"),
        ("height huge", || flange(Flange::new(1e300)), "too"),
        ("height infinite", || flange(Flange::new(INF)), ""),
        ("angle 0", || flange(Flange { angle: 0.0, ..Flange::new(10.0) }), "a bend by"),
        ("angle NaN", || flange(Flange { angle: NAN, ..Flange::new(10.0) }), ""),
        ("angle huge", || flange(Flange { angle: 1e300, datum: Datum::Leg, ..Flange::new(10.0) }), ""),
        ("radius negative", || flange(Flange { radius: Some(-1.0), ..Flange::new(10.0) }), "a bend by"),
        ("radius huge", || flange(Flange { radius: Some(1e300), ..Flange::new(10.0) }), ""),
        ("lean NaN", || flange(Flange { lean: [NAN, 0.0], ..Flange::new(10.0) }), "leans"),
        ("lean huge", || flange(Flange { lean: [3.0, 0.0], ..Flange::new(10.0) }), "leans"),
        ("width 0", || flange(Flange { extent: Extent::Middle(0.0), ..Flange::new(10.0) }), "nothing of the edge"),
        ("width NaN", || flange(Flange { extent: Extent::Middle(NAN), ..Flange::new(10.0) }), "nothing of the edge"),
        ("width huge", || flange(Flange { extent: Extent::Middle(1e300), ..Flange::new(10.0) }), ""),
        ("offsets huge", || flange(Flange { extent: Extent::Offsets(-1e300, 0.0), ..Flange::new(10.0) }), ""),
        (
            "offsets past",
            || flange(Flange { extent: Extent::Offsets(100.0, -90.0), ..Flange::new(10.0) }),
            "does not touch",
        ),
        (
            "relief NaN",
            || {
                let relief = Some(Relief { shape: ReliefShape::Straight, width: NAN, depth: 1.0 });
                flange(Flange { relief, extent: Extent::Middle(10.0), ..Flange::new(10.0) })
            },
            "relief",
        ),
        (
            "relief negative",
            || {
                let relief = Some(Relief { shape: ReliefShape::Round, width: 1.0, depth: -1.0 });
                flange(Flange { relief, extent: Extent::Middle(10.0), ..Flange::new(10.0) })
            },
            "relief",
        ),
        (
            "edge not there",
            || done(plate().flange(&Edge { panel: NO, ..edge() }, &Flange::new(10.0))),
            "no such free edge",
        ),
        (
            "edge NaN",
            || done(plate().flange(&Edge { start: Vec2::new(NAN, 0.0), ..edge() }, &Flange::new(10.0))),
            "no such free edge",
        ),
        ("chain empty", || chain(vec![]), "without a bend"),
        ("chain leg NaN", || chain(vec![Leg { angle: 1.0, radius: 1.0, length: NAN }]), "leg"),
        ("chain leg negative", || chain(vec![Leg { angle: 1.0, radius: 1.0, length: -1.0 }]), "leg"),
        ("chain leg huge", || chain(vec![Leg { angle: 1.0, radius: 1.0, length: 1e300 }]), ""),
        ("edge_near NaN", || done(plate().edge_near(Vec3::new(NAN, 0.0, 0.0))), "no number"),
        ("edge_at infinite", || done(plate().edge_at(Vec2::new(INF, 0.0))), "no number"),
    ];
    run(rows);
}

#[test]
fn hems() {
    let rows: &[Row] = &[
        ("flat length 0", || hem(Hem::Flat { length: 0.0, gap: 0.0 }), "hem"),
        ("flat gap negative", || hem(Hem::Flat { length: 5.0, gap: -1.0 }), "hem"),
        ("flat length huge", || hem(Hem::Flat { length: 1e300, gap: 0.0 }), ""),
        ("open radius NaN", || hem(Hem::Open { radius: NAN, length: 5.0 }), "hem"),
        ("rolled angle huge", || hem(Hem::Rolled { radius: 2.0, angle: 7.0 }), "a bend by"),
        ("rolled angle 0", || hem(Hem::Rolled { radius: 2.0, angle: 0.0 }), "hem"),
        ("teardrop short", || hem(Hem::Teardrop { radius: 3.0, length: 0.1, gap: 0.0 }), "teardrop"),
        ("teardrop NaN", || hem(Hem::Teardrop { radius: 3.0, length: NAN, gap: 0.0 }), "hem"),
        ("rope gap", || hem(Hem::Rope { radius: 3.0, length: 0.1, foot: 2.0, gap: 7.0 }), "rope"),
        ("rope foot", || hem(Hem::Rope { radius: 3.0, length: 9.0, foot: INF, gap: 0.0 }), "hem"),
        ("double inner", || hem(Hem::Double { length: 5.0, inner: -1.0, gap: 0.0 }), "hem"),
    ];
    run(rows);
}

#[test]
fn folds_jogs_and_anew() {
    let rows: &[Row] = &[
        ("fold panel", || done(plate().fold(&Fold { panel: NO, ..fold() })), "no panel"),
        ("fold angle 0", || done(plate().fold(&Fold { angle: 0.0, ..fold() })), "a bend by"),
        ("fold angle NaN", || done(plate().fold(&Fold { angle: NAN, ..fold() })), "a bend by"),
        ("fold radius", || done(plate().fold(&Fold { radius: Some(-2.0), ..fold() })), "a bend by"),
        ("fold at NaN", || done(plate().fold(&Fold { at: Vec2::new(NAN, 0.0), ..fold() })), "no number"),
        ("fold along 0", || done(plate().fold(&Fold { along: Vec2::ZERO, ..fold() })), "direction"),
        ("fold beside", || done(plate().fold(&Fold { at: Vec2::new(1000.0, 0.0), ..fold() })), "panel"),
        ("fold far", || done(plate().fold(&Fold { at: Vec2::new(1e300, 0.0), ..fold() })), "too far"),
        ("jog height NaN", || done(plate().jog(&Jog { height: NAN, ..jog() })), "jog"),
        ("jog height 0", || done(plate().jog(&Jog { height: 0.0, ..jog() })), "two bends"),
        ("jog height huge", || done(plate().jog(&Jog { height: 1e300, ..jog() })), ""),
        ("jog angle", || done(plate().jog(&Jog { angle: 4.0, ..jog() })), "angle"),
        ("jog radius", || done(plate().jog(&Jog { radius: Some(NAN), ..jog() })), ""),
        ("jog panel", || done(plate().jog(&Jog { panel: 3, ..jog() })), "no panel"),
        ("anew bend", || done(bent().bent_anew(NO, 1.0, 1.0)), "no bend"),
        ("anew angle", || done(bent().bent_anew(0, NAN, 1.0)), "a bend by"),
        ("anew radius", || done(bent().bent_anew(0, 1.0, 1e300)), "a bend by"),
        ("stand_on", || done(plate().stand_on(NO)), "no panel"),
        ("panel_frame", || done(plate().panel_frame(1)), "no panel"),
        ("body_at few", || done(bent().body_at(&mut body::Shapes::default(), &[])), "share"),
        ("body_at NaN", || done(bent().body_at(&mut body::Shapes::default(), &[NAN])), "share"),
        ("body_at above", || done(bent().body_at(&mut body::Shapes::default(), &[2.0])), "share"),
        ("folded_point NaN", || done(plate().folded_point(Vec2::new(NAN, 0.0), 0.0)), "nothing"),
        ("folded_point beside", || done(plate().folded_point(Vec2::new(100.0, 0.0), 0.0)), "nothing"),
        ("folded_point height", || done(plate().folded_point(Vec2::new(1.0, 1.0), NAN)), "height"),
        ("flat_point NaN", || done(plate().flat_point(Vec3::new(NAN, 0.0, 0.0))), "not lie"),
        ("flat_point far", || done(plate().flat_point(Vec3::new(1e300, 0.0, 0.0))), "not lie"),
    ];
    run(rows);
}

#[test]
fn corners_and_joins() {
    let meet = |gap: f64| Some(Corner::Meet { gap });
    assert!(meet(1.0).is_some());
    let rows: &[Row] = &[
        ("flanges none", || done(plate().flanges(&[], &Flange::new(10.0), None, CornerRelief::Plain)), "need an edge"),
        (
            "flanges gap NaN",
            || {
                let corner = Some(Corner::Meet { gap: NAN });
                done(plate().flanges(&two_edges(), &Flange::new(10.0), corner, CornerRelief::Plain))
            },
            "gap",
        ),
        (
            "flanges share",
            || {
                let corner = Some(Corner::Overlap { gap: 0.5, share: 2.0 });
                done(plate().flanges(&two_edges(), &Flange::new(10.0), corner, CornerRelief::Plain))
            },
            "share",
        ),
        (
            "flanges relief",
            || done(plate().flanges(&two_edges(), &Flange::new(10.0), None, CornerRelief::Round(NAN))),
            "size",
        ),
        (
            "flanges relief huge",
            || done(plate().flanges(&two_edges(), &Flange::new(10.0), None, CornerRelief::Square(1e300))),
            "",
        ),
        ("close same", || done(plate().close_corner(&edge(), &edge(), &Corner::Meet { gap: 1.0 })), "two panels"),
        (
            "close not there",
            || {
                let gone = Edge { panel: NO, ..edge() };
                done(plate().close_corner(&gone, &edge(), &Corner::Meet { gap: 1.0 }))
            },
            "no such free edge",
        ),
        ("round radius 0", || done(plate().round_corners(&[Vec2::ZERO], 0.0)), "radius"),
        ("round radius NaN", || done(plate().round_corners(&[Vec2::ZERO], NAN)), "radius"),
        ("round radius huge", || done(plate().round_corners(&[Vec2::ZERO], 1e300)), ""),
        ("round nowhere", || done(plate().round_corners(&[Vec2::new(NAN, 0.0)], 1.0)), "no corner"),
        ("round twice", || done(plate().round_corners(&[Vec2::ZERO; 2], 1.0)), ""),
        ("bevel negative", || done(plate().bevel_corners(&[Vec2::ZERO], [-1.0, 1.0])), "above 0"),
        ("bevel huge", || done(plate().bevel_corners(&[Vec2::ZERO], [1e300, 1.0])), "nothing"),
        (
            "join itself thick",
            || {
                let other = Sheet::flat(
                    &sheet::Rule::new(2.0),
                    &Frame::WORLD,
                    &[crate::common::rectangle(0.0, 0.0, 10.0, 10.0)],
                )?;
                let there = other.edge_at(Vec2::new(10.0, 5.0))?;
                done(plate().joined_by_bend(&edge(), &other, &there, None))
            },
            "cannot join",
        ),
        ("join parallel", || done(plate().joined_by_bend(&edge(), &plate(), &edge(), None)), "parallel"),
        (
            "join no edge",
            || done(plate().joined_by_bend(&edge(), &plate(), &Edge { panel: NO, ..edge() }, None)),
            "no such free edge",
        ),
    ];
    run(rows);
}
