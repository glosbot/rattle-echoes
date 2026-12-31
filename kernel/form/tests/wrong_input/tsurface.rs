// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages with T-junctions, the smooth surface and its body, fitting, meshes and exact bodies.

use crate::bad::*;
use crate::table::{Row, run};
use body::{Mesh, Shapes};
use form::{
    CageOptions, Cut, Division, Faces, FitOptions, Limits, QuadOptions, TCage, cage_of, fit, fit_points, pulled_onto,
    quads_of, smooth, smooth_body,
};
use num::Vec3;

fn tcube() -> TCage {
    TCage::of(&cube()).unwrap()
}

fn solid(cage: &form::Cage, distance: f64, angle: f64) -> num::Result<()> {
    let mut shapes = Shapes::default();
    done(smooth_body(&mut shapes, cage, Faces::Large, &Limits { distance, angle }))
}

fn mesh(points: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Mesh {
    let surfaces = vec![0; triangles.len()];
    Mesh { points, triangles, surfaces }
}

fn corner() -> Vec<Vec3> {
    vec![v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)]
}

fn options() -> FitOptions {
    FitOptions::default()
}

#[test]
fn t_junctions() {
    assert_eq!(tcube().step(NO, 0), 1.0);
    assert!(TCage::default().junctions().is_empty());
    let rows: &[Row] = &[
        ("of broken", || done(TCage::of(&missing_point())), "not there"),
        ("check empty", || TCage::default().check(), "without faces"),
        (
            "check point missing",
            || {
                let mut t = tcube();
                t.faces[0].sides[0][0] = NO;
                t.check()
            },
            "not there",
        ),
        (
            "check side empty",
            || {
                let mut t = tcube();
                t.faces[0].sides[2].clear();
                t.to_cage().map(drop)
            },
            "without a corner",
        ),
        (
            "check step NaN",
            || {
                let mut t = tcube();
                t.steps.insert([0, 1], NAN);
                t.check()
            },
            "step",
        ),
        (
            "to_cage large steps",
            || {
                let mut t = tcube();
                let edges = t.to_cage()?.edges();
                edges.into_iter().for_each(|e| {
                    let _ = t.steps.insert(e, 1024.0);
                });
                done(t.to_cage())
            },
            "a limit",
        ),
        ("divided none", || done(tcube().divided(&[], Cut::Both)), "no face"),
        ("divided missing", || done(tcube().divided(&[NO], Cut::Both)), "not in the cage"),
        ("divided twice", || done(tcube().divided(&[0, 0], Cut::First)), "twice"),
    ];
    run(rows);
}

#[test]
fn surfaces_and_bodies() {
    let rows: &[Row] = &[
        ("smooth empty", || done(smooth(&empty(), Faces::Each, &Limits::default())), "without faces"),
        ("smooth NaN", || done(smooth(&not_a_number(), Faces::Each, &Limits::default())), "not finite"),
        ("smooth huge", || solid(&huge(), 0.0005, 0.005), "too far"),
        ("smooth distance 0", || solid(&cube(), 0.0, 0.005), "limits"),
        ("smooth angle NaN", || solid(&cube(), 0.0005, NAN), "limits"),
        ("smooth distance tiny", || solid(&cube(), 1e-300, 1e-300), "a limit"),
        ("refined 4e9", || done(cube().refined(NO)), "a limit"),
        ("on_surface broken", || done(no_corners().on_surface()), "fewer than three"),
        ("normals broken", || done(missing_point().normals_on_surface()), "not there"),
        ("through broken", || done(empty().through()), "without faces"),
    ];
    run(rows);
}

#[test]
fn targets_and_bodies() {
    let rows: &[Row] = &[
        ("fit no triangles", || done(fit(&cube(), &mesh(corner(), vec![]), &options())), "without triangles"),
        ("fit point missing", || done(fit(&cube(), &mesh(corner(), vec![[0, 1, NO]]), &options())), "not there"),
        ("fit NaN", || done(fit(&cube(), &mesh(vec![v(NAN, 0.0, 0.0); 3], vec![[0, 1, 2]]), &options())), "finite"),
        (
            "fit huge",
            || done(fit(&cube(), &mesh(corner().iter().map(|p| *p * 1e300).collect(), vec![[0, 1, 2]]), &options())),
            "too far",
        ),
        ("fit rounds 0", || done(fit_points(&cube(), &corner(), &FitOptions { rounds: 0, ..options() })), "round"),
        (
            "fit smooth NaN",
            || done(fit_points(&cube(), &corner(), &FitOptions { smooth: NAN, ..options() })),
            "smoothness",
        ),
        ("fit_points none", || done(fit_points(&cube(), &[], &options())), "without points"),
        ("fit_points NaN", || done(fit_points(&cube(), &[v(INF, 0.0, 0.0)], &options())), "not finite"),
        ("fit_points huge", || done(fit_points(&cube(), &[v(1e300, 0.0, 0.0)], &options())), "too far"),
        ("fit broken cage", || done(fit_points(&missing_point(), &corner(), &options())), "not there"),
        ("pulled_onto none", || done(pulled_onto(&cube(), &mesh(vec![], vec![]))), "without triangles"),
        ("pulled_onto broken", || done(pulled_onto(&missing_point(), &mesh(corner(), vec![[0, 1, 2]]))), "not there"),
        ("quads none", || done(quads_of(&corner(), &[], &QuadOptions::default())), "without triangles"),
        ("quads missing", || done(quads_of(&corner(), &[[0, 1, NO]], &QuadOptions::default())), "not there"),
        ("quads twice", || done(quads_of(&corner(), &[[0, 1, 1]], &QuadOptions::default())), "twice"),
        ("quads angle", || done(quads_of(&corner(), &[[0, 1, 2]], &QuadOptions { sharp: NAN })), "angle"),
        (
            "quads huge",
            || {
                let points: Vec<Vec3> = corner().iter().map(|p| *p * 1e300).collect();
                done(quads_of(&points, &[[0, 1, 2]], &QuadOptions::default()))
            },
            "too far",
        ),
        (
            "cage_of other shapes",
            || {
                let mut shapes = Shapes::default();
                let (body, _) = smooth_body(&mut shapes, &cube(), Faces::Each, &Limits::default())?;
                done(cage_of(&Shapes::default(), &body, &CageOptions::default()))
            },
            "",
        ),
        (
            "cage_of side",
            || {
                let mut shapes = Shapes::default();
                let (body, _) = smooth_body(&mut shapes, &cube(), Faces::Each, &Limits::default())?;
                let options = CageOptions { division: Division::Side(NAN), ..CageOptions::default() };
                done(cage_of(&shapes, &body, &options))
            },
            "size",
        ),
        (
            "cage_of side tiny",
            || {
                let mut shapes = Shapes::default();
                let (body, _) = smooth_body(&mut shapes, &cube(), Faces::Each, &Limits::default())?;
                let options = CageOptions { division: Division::Side(1e-300), ..CageOptions::default() };
                done(cage_of(&shapes, &body, &options))
            },
            "a limit",
        ),
        (
            "cage_of steps 4e9",
            || {
                let mut shapes = Shapes::default();
                let (body, _) = smooth_body(&mut shapes, &cube(), Faces::Each, &Limits::default())?;
                let options = CageOptions { division: Division::Steps(NO), ..CageOptions::default() };
                done(cage_of(&shapes, &body, &options))
            },
            "a limit",
        ),
        (
            "cage_of angle",
            || {
                let mut shapes = Shapes::default();
                let (body, _) = smooth_body(&mut shapes, &cube(), Faces::Each, &Limits::default())?;
                let options = CageOptions { crease_angle: NAN, ..CageOptions::default() };
                done(cage_of(&shapes, &body, &options))
            },
            "angle",
        ),
    ];
    run(rows);
}
