// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moving points, making parts regular, keeping symmetry and sharp edges.

use crate::bad::*;
use crate::table::{Row, run};
use form::{
    Chain, Falloff, Onto, Straight, Symmetry, along_normals, crease, crease_angle, crease_border, cylindrify,
    even_spacing, flatten, match_rim, mirrored_half, move_edges, move_faces, move_points, pull_soft, pull_surface,
    round_loop, sharp_points, smoothen, straighten, symmetric, turned_copies, uncrease, unsharp_points,
};
use geom::{Curve, Frame, Segment};
use num::{Matrix, Vec3};

fn nan_matrix() -> Matrix {
    Matrix { origin: v(NAN, 0.0, 0.0), ..Matrix::IDENTITY }
}

fn far() -> Matrix {
    Matrix { origin: v(1e300, 0.0, 0.0), ..Matrix::IDENTITY }
}

fn no_frame() -> Frame {
    Frame { z: Vec3::ZERO, ..Frame::WORLD }
}

fn piece(length: f64) -> Segment {
    let curve = Curve::Line { origin: Vec3::ZERO, direction: v(1.0, 0.0, 0.0) };
    Segment { curve, start: 0.0, end: length }
}

#[test]
fn moving() {
    let rows: &[Row] = &[
        ("move_points none", || done(move_points(&cube(), &[], &Matrix::IDENTITY)), "no points"),
        ("move_points missing", || done(move_points(&cube(), &[NO], &Matrix::IDENTITY)), "not in the cage"),
        ("move_points NaN", || done(move_points(&cube(), &[0], &nan_matrix())), "matrix"),
        ("move_points huge", || done(move_points(&cube(), &[0], &far())), "too far"),
        ("move_faces missing", || done(move_faces(&cube(), &[6], &Matrix::IDENTITY)), "not in the cage"),
        ("move_edges none", || done(move_edges(&cube(), &[], &Matrix::IDENTITY)), "no edges"),
        ("move_edges missing", || done(move_edges(&cube(), &[[NO, 0]], &Matrix::IDENTITY)), "not in the cage"),
        ("pull_soft reach NaN", || done(pull_soft(&cube(), &[0], &far(), NAN, Falloff::Round)), "reach"),
        ("pull_soft reach 0", || done(pull_soft(&cube(), &[0], &Matrix::IDENTITY, 0.0, Falloff::Linear)), "reach"),
        ("along_normals NaN", || done(along_normals(&cube(), &[0], NAN)), "distance"),
        ("along_normals huge", || done(along_normals(&cube(), &[0], 1e300)), "too far"),
        ("pull_surface none", || done(pull_surface(&cube(), &[])), "no points"),
        ("pull_surface missing", || done(pull_surface(&cube(), &[(NO, Vec3::ZERO)])), "not in the cage"),
        ("pull_surface twice", || done(pull_surface(&cube(), &[(0, Vec3::ZERO); 2])), "two places"),
        ("pull_surface NaN", || done(pull_surface(&cube(), &[(0, v(NAN, 0.0, 0.0))])), "not finite"),
        ("pull_surface huge", || done(pull_surface(&cube(), &[(0, v(1e300, 0.0, 0.0))])), ""),
    ];
    run(rows);
}

#[test]
fn making_regular() {
    let rows: &[Row] = &[
        ("flatten few", || done(flatten(&cube(), &[0, 1], Onto::Fit)), "three points"),
        ("flatten no normal", || done(flatten(&cube(), &[0], Onto::Plane(no_frame()))), "normal"),
        ("straighten one", || done(straighten(&cube(), &[0], Straight::Fit, false)), "two points"),
        (
            "straighten no direction",
            || {
                let line = Straight::Through { origin: Vec3::ZERO, direction: Vec3::ZERO };
                done(straighten(&cube(), &[0], line, false))
            },
            "direction",
        ),
        ("cylindrify radius", || done(cylindrify(&cube(), &[1], &Frame::WORLD, Some(-1.0))), "radius"),
        ("cylindrify on axis", || done(cylindrify(&cube(), &[0], &Frame::WORLD, None)), "axis"),
        ("cylindrify huge", || done(cylindrify(&cube(), &[1], &Frame::WORLD, Some(1e300))), "too far"),
        ("round_loop twice", || done(round_loop(&plate(), &[0, 1, 0])), "twice"),
        ("round_loop line", || done(round_loop(&plate(), &[0, 1, 2])), "one line"),
        ("smoothen NaN", || done(smoothen(&plate(), &[5], NAN, 1, false)), "strength"),
        ("smoothen rounds 0", || done(smoothen(&plate(), &[5], 0.5, 0, false)), "round"),
        ("smoothen rounds 4e9", || done(smoothen(&plate(), &[5], 0.5, NO, true)), "a limit"),
        ("even_spacing short", || done(even_spacing(&plate(), &[0, 1])), "three points"),
        ("even_spacing twice", || done(even_spacing(&plate(), &[0, 1, 0, 2])), "twice"),
        ("match_rim missing", || done(match_rim(&plate(), &[0, NO], &[piece(1.0)])), "not in the cage"),
        ("match_rim inner", || done(match_rim(&plate(), &[5, 6], &[piece(1.0)])), "rim"),
        ("match_rim no curve", || done(match_rim(&plate(), &[0, 1], &[])), "no curve"),
        ("match_rim no length", || done(match_rim(&plate(), &[0, 1], &[piece(0.0)])), "length"),
        ("match_rim NaN", || done(match_rim(&plate(), &[0, 1], &[piece(NAN)])), "length"),
        ("match_rim huge", || done(match_rim(&plate(), &[0, 1], &[piece(1e300)])), ""),
    ];
    run(rows);
}

#[test]
fn symmetry() {
    let rows: &[Row] = &[
        ("mirrored_half frame", || done(mirrored_half(&cube(), &no_frame())), "frame"),
        ("mirrored_half behind", || done(mirrored_half(&cube(), &at(v(0.0, 0.0, 100.0)))), "positive"),
        ("turned_copies 0", || done(turned_copies(&plate(), &Frame::WORLD, 0)), "two copies"),
        ("turned_copies 4e9", || done(turned_copies(&plate(), &Frame::WORLD, NO)), "a limit"),
        ("turned_copies apart", || done(turned_copies(&cube(), &at(v(-50.0, 0.0, 0.0)), 4)), "meet"),
        ("find tolerance", || done(Symmetry::find(&cube(), &Frame::WORLD, NAN)), "tolerance"),
        ("find none", || done(Symmetry::find(&cube(), &Frame::WORLD, 0.001)), "partner"),
        ("find_turned 4e9", || done(Symmetry::find_turned(&cube(), &Frame::WORLD, NO, 0.001)), "sectors"),
        (
            "follow another cage",
            || {
                let middle = at(v(5.0, 5.0, 5.0));
                let found = Symmetry::find(&cube(), &middle, 0.001)?;
                assert!(found.partners(NO).is_empty());
                done(found.follow(&plate(), &[0], |p| p))
            },
            "another cage",
        ),
        (
            "follow NaN",
            || {
                let middle = at(v(5.0, 5.0, 5.0));
                let found = Symmetry::find(&cube(), &middle, 0.001)?;
                done(found.follow(&cube(), &[0], |_| v(NAN, 0.0, 0.0)))
            },
            "not finite",
        ),
        ("symmetric huge tolerance", || done(symmetric(&cube(), &Frame::WORLD, 1e300)), "partner"),
    ];
    run(rows);
}

#[test]
fn sharp_edges() {
    let chain = Chain { points: vec![], closed: true };
    assert!(chain.edges().is_empty());
    let rows: &[Row] = &[
        ("crease none", || done(crease(&cube(), &[], 1.0)), "no edges"),
        ("crease missing", || done(crease(&cube(), &[[0, NO]], 1.0)), "not in the cage"),
        ("crease NaN", || done(crease(&cube(), &[[0, 1]], NAN)), "sharpness"),
        ("crease 0", || done(crease(&cube(), &[[0, 1]], 0.0)), "sharpness"),
        ("uncrease missing", || done(uncrease(&cube(), &[[3, 3]])), "not in the cage"),
        ("crease_angle NaN", || done(crease_angle(&cube(), NAN, 1.0)), "angle"),
        ("crease_angle pi", || done(crease_angle(&cube(), 4.0, 1.0)), "angle"),
        ("crease_border closed", || done(crease_border(&cube(), &[0, 1, 2, 3, 4, 5], 1.0)), "no border"),
        ("sharp_points none", || done(sharp_points(&cube(), &[], 1.0)), "no points"),
        ("sharp_points missing", || done(sharp_points(&cube(), &[NO], 1.0)), "not in the cage"),
        ("sharp_points huge", || done(sharp_points(&cube(), &[0], 1e300)), "sharpness"),
        ("unsharp missing", || done(unsharp_points(&cube(), &[8])), "not in the cage"),
    ];
    run(rows);
}
