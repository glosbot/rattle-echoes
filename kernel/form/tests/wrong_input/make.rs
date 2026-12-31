// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The cages that are made from sizes, outlines and networks.

use crate::bad::*;
use crate::table::{Row, run};
use form::{
    Ends, Meets, Node, PipeOptions, Station, ball, cuboid, cylinder, extruded, lofted, pipe, quad_ball, ring, sheet,
    swept, turned,
};
use geom::Frame;
use num::{Vec2, Vec3};
use std::f64::consts::TAU;

fn square() -> Vec<Vec3> {
    vec![v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(10.0, 10.0, 0.0), v(0.0, 10.0, 0.0)]
}

fn outline() -> Vec<Vec2> {
    vec![Vec2::new(0.0, 0.0), Vec2::new(2.0, 0.0), Vec2::new(2.0, 2.0)]
}

fn path() -> Vec<Vec3> {
    vec![v(0.0, 0.0, 0.0), v(0.0, 0.0, 10.0), v(0.0, 5.0, 20.0)]
}

fn bent_frame() -> Frame {
    Frame { x: v(2.0, 0.0, 0.0), ..Frame::WORLD }
}

fn nodes() -> [Node; 2] {
    [Node { place: v(0.0, 0.0, 0.0), radius: 1.0 }, Node { place: v(10.0, 0.0, 0.0), radius: 1.0 }]
}

fn one() -> PipeOptions {
    PipeOptions::default()
}

#[test]
fn sizes_and_counts_of_the_first_cages() {
    let rows: &[Row] = &[
        ("cuboid flat", || done(cuboid(Vec3::ZERO, v(1.0, 1.0, 0.0), [1; 3])), "above 0"),
        ("cuboid NaN", || done(cuboid(v(NAN, 0.0, 0.0), v(1.0, 1.0, 1.0), [1; 3])), "finite"),
        ("cuboid huge", || done(cuboid(Vec3::ZERO, v(1e300, 1e300, 1e300), [1; 3])), "too far"),
        ("cuboid count 0", || done(cuboid(Vec3::ZERO, v(1.0, 1.0, 1.0), [0, 1, 1])), "is 0"),
        ("cuboid count 4e9", || done(cuboid(Vec3::ZERO, v(1.0, 1.0, 1.0), [NO, 1, 1])), "from 1"),
        ("cuboid too many faces", || done(cuboid(Vec3::ZERO, v(1.0, 1.0, 1.0), [1000; 3])), "a limit"),
        ("sheet size 0", || done(sheet(&Frame::WORLD, [0.0, 1.0], [1, 1])), "above 0"),
        ("sheet count 4e9", || done(sheet(&Frame::WORLD, [1.0, 1.0], [1, NO])), "from 1"),
        ("sheet frame", || done(sheet(&bent_frame(), [1.0, 1.0], [1, 1])), "frame"),
        ("sheet huge", || done(sheet(&Frame::WORLD, [1e300, 1.0], [1, 1])), "too far"),
        ("cylinder radius", || done(cylinder(&Frame::WORLD, -1.0, 1.0, 8, 1, Ends::Open, Meets::Cage)), "above 0"),
        ("cylinder height", || done(cylinder(&Frame::WORLD, 1.0, INF, 8, 1, Ends::Open, Meets::Cage)), "above 0"),
        ("cylinder around 2", || done(cylinder(&Frame::WORLD, 1.0, 1.0, 2, 1, Ends::Open, Meets::Cage)), "from 3"),
        ("cylinder along", || done(cylinder(&Frame::WORLD, 1.0, 1.0, 8, 0, Ends::Open, Meets::Cage)), "from 1"),
        ("cylinder tiny", || done(cylinder(&Frame::WORLD, 1e-300, 1.0, 8, 1, Ends::Open, Meets::Surface)), "above 0"),
        ("ball radius NaN", || done(ball(&Frame::WORLD, NAN, 8, 4, Meets::Cage)), "above 0"),
        ("ball along 1", || done(ball(&Frame::WORLD, 1.0, 8, 1, Meets::Cage)), "from 2"),
        ("quad_ball centre", || done(quad_ball(v(INF, 0.0, 0.0), 1.0, 2, Meets::Cage)), "centre"),
        ("quad_ball divide", || done(quad_ball(Vec3::ZERO, 1.0, 0, Meets::Cage)), "from 1"),
        ("quad_ball many", || done(quad_ball(Vec3::ZERO, 1.0, 1000, Meets::Cage)), "a limit"),
        ("ring tube", || done(ring(&Frame::WORLD, 1.0, 2.0, 8, 8, Meets::Cage)), "below that"),
        ("ring around", || done(ring(&Frame::WORLD, 5.0, 1.0, NO, 8, Meets::Cage)), "from 3"),
        ("ring huge", || done(ring(&Frame::WORLD, 1e300, 1.0, 8, 8, Meets::Cage)), "too far"),
    ];
    run(rows);
}

#[test]
fn outlines_paths_and_networks() {
    let rows: &[Row] = &[
        ("extruded empty", || done(extruded(&[], true, v(0.0, 0.0, 1.0), 1, false)), "number of points"),
        ("extruded point twice", || done(extruded(&[Vec3::ZERO; 3], true, v(0.0, 0.0, 1.0), 1, false)), "one place"),
        ("extruded way 0", || done(extruded(&square(), true, Vec3::ZERO, 1, false)), "length"),
        ("extruded way in plane", || done(extruded(&square(), true, v(1.0, 0.0, 0.0), 1, false)), "no area"),
        ("extruded divide", || done(extruded(&square(), true, v(0.0, 0.0, 1.0), NO, false)), "from 1"),
        ("extruded huge", || done(extruded(&square(), true, v(0.0, 0.0, 1e300), 1, true)), "too far"),
        ("turned angle 0", || done(turned(&square(), true, &Frame::WORLD, 0.0, 8, false)), "angle"),
        ("turned angle NaN", || done(turned(&square(), true, &Frame::WORLD, NAN, 8, false)), "angle"),
        ("turned around 4e9", || done(turned(&square(), true, &Frame::WORLD, TAU, NO, false)), "from 3"),
        ("turned frame", || done(turned(&square(), true, &bent_frame(), TAU, 8, false)), "frame"),
        ("turned empty", || done(turned(&[], true, &Frame::WORLD, TAU, 8, false)), "number of points"),
        ("lofted none", || done(lofted(&[], true, false, false)), "number of sections"),
        ("lofted unequal", || done(lofted(&[square(), vec![Vec3::ZERO]], true, false, false)), "same number"),
        ("lofted same", || done(lofted(&[square(), square()], true, false, false)), "one place"),
        ("swept empty path", || done(swept(&outline(), true, &[], false, None, false)), "number of points"),
        ("swept path twice", || done(swept(&outline(), true, &[Vec3::ZERO; 2], false, None, false)), "one place"),
        ("swept outline NaN", || done(swept(&[Vec2::new(NAN, 0.0); 3], true, &path(), false, None, false)), "finite"),
        ("swept stations", || done(swept(&outline(), true, &path(), false, Some(&[]), false)), "station"),
        (
            "swept scale",
            || {
                let s = [Station { scale: 0.0, twist: 0.0 }; 3];
                done(swept(&outline(), true, &path(), false, Some(&s), false))
            },
            "scale",
        ),
        ("pipe nothing", || done(pipe(&[], &[], &one())), "without links"),
        ("pipe node missing", || done(pipe(&nodes(), &[[0, NO]], &one())), "not there"),
        ("pipe self", || done(pipe(&nodes(), &[[1, 1]], &one())), "itself"),
        ("pipe twice", || done(pipe(&nodes(), &[[0, 1], [1, 0]], &one())), "twice"),
        ("pipe along 0", || done(pipe(&nodes(), &[[0, 1]], &PipeOptions { along: 0 })), "from 1"),
        ("pipe along 4e9", || done(pipe(&nodes(), &[[0, 1]], &PipeOptions { along: NO })), "from 1"),
        (
            "pipe radius NaN",
            || {
                let mut n = nodes();
                n[0].radius = NAN;
                done(pipe(&n, &[[0, 1]], &one()))
            },
            "radius",
        ),
        (
            "pipe huge",
            || {
                let mut n = nodes();
                n[1].place = v(1e300, 0.0, 0.0);
                done(pipe(&n, &[[0, 1]], &one()))
            },
            "too far",
        ),
    ];
    run(rows);
}
