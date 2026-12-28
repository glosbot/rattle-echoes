// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parabola, hyperbola, conics by their fullness, helices and spirals, against formulas.

use geom::{Conic, Curve, Frame, Helix, Hyperbola, Parabola, Whole};
use num::Vec3;
use std::f64::consts::{FRAC_PI_4, PI, TAU};

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}, they are {:e} apart", a - b);
}

fn same(a: Vec3, b: Vec3, by: f64) {
    assert!((a - b).length() <= by, "{a:?} is not {b:?}");
}

fn tilted() -> Frame {
    Frame::new(Vec3::new(3.0, -2.0, 7.0), Vec3::new(1.0, 2.0, 2.0), Vec3::new(2.0, 1.0, -2.0)).unwrap()
}

#[test]
fn a_parabola_is_as_far_from_its_focus_as_from_its_directrix() {
    let parabola = Parabola::new(tilted(), 2.5).unwrap();
    let line = parabola.directrix();
    let piece = parabola.piece(12.0, -7.0).unwrap();
    for i in 0..=38 {
        let t = -7.0 + 0.5 * i as f64;
        let p = parabola.point(t);
        close((p - parabola.focus()).length(), (p - line.point(line.nearest(p))).length(), 1e-12);
        same(piece.curve.point(t), p, 1e-12);
        same(piece.curve.derivatives(t)[1], parabola.derivatives(t)[1], 1e-12);
    }
    same(piece.start_point(), parabola.point(12.0), 1e-12);
    // By hand: y² = 10 x, from the tip to y = 10 it is 10/2 √2·... = f (u √(1 + u²) + asinh u) with u = 2
    close(parabola.length(0.0, 10.0), 2.5 * (2.0 * 5f64.sqrt() + (2.0 + 5f64.sqrt()).ln()), 1e-12);
    close(parabola.length(12.0, -7.0), piece.length(), 1e-9);
    close(parabola.length(1e-3, -1e-3), 2e-3, 1e-10);
    let again = Parabola::from_focus(line.point(5.0), parabola.frame.y, parabola.focus()).unwrap();
    same(again.frame.origin, parabola.frame.origin, 1e-12);
    close(again.focal, 2.5, 1e-12);
    assert!(Parabola::new(tilted(), 0.0).is_err() && Parabola::new(tilted(), f64::NAN).is_err());
    assert!(Parabola::from_focus(Vec3::ZERO, Vec3::X, Vec3::new(4.0, 0.0, 0.0)).is_err());
    assert!(parabola.piece(1.0, 1.0).is_err() && parabola.piece(0.0, f64::INFINITY).is_err());
}

#[test]
fn a_hyperbola_keeps_the_difference_to_its_foci() {
    let hyperbola = Hyperbola::new(tilted(), 3.0, 4.0).unwrap();
    close(hyperbola.eccentricity(), 5.0 / 3.0, 1e-15);
    let [near, far] = hyperbola.foci();
    let piece = hyperbola.piece(-3.0, 5.0).unwrap();
    for i in 0..=40 {
        let t = -3.0 + 0.2 * i as f64;
        let p = piece.curve.point(t);
        close((p - far).length() - (p - near).length(), 6.0, 1e-9);
        let foot = hyperbola.nearest(p);
        same(hyperbola.point(foot), p, 1e-9);
    }
    same(piece.end_point(), hyperbola.point(5.0), 1e-10);
    close(piece.length(), hyperbola.length(-3.0, 5.0), 1e-7);
    // A point far out lies nearly on the asymptote
    let [up, down] = hyperbola.asymptotes();
    let away = |curve: &Curve, p: Vec3| (curve.point(curve.nearest(p)) - p).length();
    assert!(away(&up, hyperbola.point(15.0)) < 1e-5 && away(&down, hyperbola.point(-15.0)) < 1e-5);
    let [line, _] = hyperbola.directrices();
    let p = hyperbola.point(0.7);
    close((p - near).length() / away(&line, p), 5.0 / 3.0, 1e-12);
    same(hyperbola.other_branch().point(0.0), hyperbola.frame.origin - hyperbola.frame.x * 3.0, 1e-12);
    same(hyperbola.conjugate().point(0.0), hyperbola.frame.origin + hyperbola.frame.y * 4.0, 1e-12);
    let again = Hyperbola::from_centre(hyperbola.frame.origin, hyperbola.point(0.0), hyperbola.point(1.3)).unwrap();
    close(again.minor, 4.0, 1e-12);
    assert!(Hyperbola::new(tilted(), 3.0, -4.0).is_err() && Hyperbola::new(tilted(), 0.0, 4.0).is_err());
    assert!(Hyperbola::from_centre(Vec3::ZERO, Vec3::X, Vec3::new(0.5, 1.0, 0.0)).is_err());
}

#[test]
fn the_nearest_point_of_a_conic_is_the_best_of_many() {
    let (parabola, hyperbola) =
        (Parabola::new(Frame::WORLD, 1.5).unwrap(), Hyperbola::new(Frame::WORLD, 3.0, 1.0).unwrap());
    let points =
        [(5.0, 1.0), (5.0, 0.0), (1.0, 0.0), (-4.0, 0.0), (-4.0, -3.0), (0.0, 1e-9), (40.0, -0.3), (3.0, 90.0)];
    for (x, y) in points {
        let p = Vec3::new(x, y, 0.4);
        let look = |curve: &dyn Fn(f64) -> Vec3| {
            (-40_000..=40_000).map(|i| (curve(i as f64 * 1e-3) - p).length()).fold(f64::INFINITY, f64::min)
        };
        let (a, b) = (parabola.nearest(p), hyperbola.nearest(p));
        // The best of places 0.001 apart can be a little farther, never nearer
        let (own, best) = ((parabola.point(a) - p).length(), look(&|t| parabola.point(t)));
        assert!(own <= best + 1e-12 && own >= best - 1e-4, "parabola {x} {y}: {own} {best}");
        let (own, best) = ((hyperbola.point(b) - p).length(), look(&|t| hyperbola.point(t * 0.1)));
        assert!(own <= best + 1e-12 && own >= best - 1e-3, "hyperbola {x} {y}: {own} {best}");
    }
}

#[test]
fn a_conic_lies_on_its_whole_curve() {
    let (start, apex, end) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(9.0, 4.0, 1.0), Vec3::new(6.0, 11.0, 2.0));
    for i in 1..50 {
        let rho = 0.02 * i as f64;
        let conic = Conic::new(start, apex, end, rho).unwrap();
        let arc = conic.segment();
        same(arc.curve.point(0.5), conic.shoulder(), 1e-12);
        let (point, nearest, ends): (Box<dyn Fn(f64) -> Vec3>, Box<dyn Fn(Vec3) -> f64>, [f64; 2]) =
            match conic.whole().unwrap() {
                Whole::Ellipse(piece) => {
                    assert!(rho < 0.5);
                    let (curve, other) = (piece.curve.clone(), piece.curve);
                    (Box::new(move |t| curve.point(t)), Box::new(move |p| other.nearest(p)), [piece.start, piece.end])
                }
                Whole::Parabola(curve, ends) => {
                    assert!((rho - 0.5).abs() < 1e-12);
                    (Box::new(move |t| curve.point(t)), Box::new(move |p| curve.nearest(p)), ends)
                }
                Whole::Hyperbola(curve, ends) => {
                    assert!(rho > 0.5);
                    (Box::new(move |t| curve.point(t)), Box::new(move |p| curve.nearest(p)), ends)
                }
            };
        same(point(ends[0]), start, 1e-9);
        same(point(ends[1]), end, 1e-9);
        for k in 0..=10 {
            let p = arc.curve.point(k as f64 * 0.1);
            same(point(nearest(p)), p, 1e-9);
        }
        let again = Conic::through(start, apex, end, arc.curve.point(0.3)).unwrap();
        close(again.rho, rho, 1e-12);
    }
}

#[test]
fn a_quarter_of_a_circle_is_a_conic() {
    let conic = Conic::new(Vec3::X, Vec3::new(1.0, 1.0, 0.0), Vec3::Y, 2f64.sqrt() - 1.0).unwrap();
    let Whole::Ellipse(piece) = conic.whole().unwrap() else { panic!("no circle") };
    let Curve::Circle { radius, .. } = piece.curve else { panic!("not round: {piece:?}") };
    close(radius, 1.0, 1e-14);
    close(piece.length(), PI / 2.0, 1e-13);
    for rho in [0.0, 1.0, -0.3, f64::NAN] {
        assert!(Conic::new(Vec3::X, Vec3::ZERO, Vec3::Y, rho).is_err());
    }
    assert!(Conic::new(Vec3::ZERO, Vec3::X, Vec3::X * 2.0, 0.4).is_err());
    assert!(Conic::through(Vec3::X, Vec3::ZERO, Vec3::Y, Vec3::new(1.0, 1.0, 0.0)).is_err());
    assert!(Conic::through(Vec3::X, Vec3::ZERO, Vec3::Y, Vec3::new(0.3, 0.3, 0.1)).is_err());
}

#[test]
fn a_helix_on_a_cylinder() {
    let helix = Helix::cylinder(tilted(), 10.0, 3.0, 5.25).unwrap();
    close(helix.height(), 15.75, 1e-12);
    close(helix.length(0.0, helix.end()), 5.25 * (TAU * 10.0).hypot(3.0), 1e-9);
    let curve = helix.segment(1e-4).unwrap();
    close(curve.length(), helix.length(0.0, helix.end()), 1e-3);
    let climb = 3.0 / TAU;
    for i in 0..=100 {
        let t = helix.end() * i as f64 / 100.0;
        same(curve.curve.point(t), helix.point(t), 1e-4);
        let local = helix.frame.local(curve.curve.point(t));
        close(local.x.hypot(local.y), 10.0, 1e-4);
        close(local.z, climb * t, 1e-4);
        let bend = curve.curve.bend(t).unwrap();
        close(bend.curvature, 10.0 / (100.0 + climb * climb), 1e-4);
        close(bend.twist.unwrap(), climb / (100.0 + climb * climb), 1e-3);
    }
    let left = Helix::cylinder(tilted(), 10.0, 3.0, 5.25).unwrap().other_hand();
    let twist = left.segment(1e-5).unwrap().curve.bend(3.0).unwrap().twist.unwrap();
    close(twist, -climb / (100.0 + climb * climb), 1e-3);
    assert!(curve.curve.point(0.0) == helix.point(0.0));
    let flat = Helix::cylinder(Frame::WORLD, 2.0, 0.0, 1.0).unwrap();
    close(flat.length(0.0, TAU), 4.0 * PI, 1e-12);
}

#[test]
fn a_helix_on_a_cone_with_a_changing_pitch() {
    let helix = Helix::cone(Frame::WORLD, 20.0, -FRAC_PI_4 / 2.0, [6.0, 2.0], 4.0).unwrap();
    // The mean pitch counts for the height
    close(helix.height(), 16.0, 1e-12);
    let curve = helix.segment(1e-3).unwrap();
    for i in 0..=64 {
        let t = helix.end() * i as f64 / 64.0;
        let p = curve.curve.point(t);
        close(p.x.hypot(p.y), 20.0 - p.z * (FRAC_PI_4 / 2.0).tan(), 1e-3);
        // The pitch at a place is what it climbs in one turn at that speed
        close(helix.derivatives(t)[1].z * TAU, 6.0 - 4.0 * t / helix.end(), 1e-12);
    }
    for t in [1.0, 11.0] {
        let step = 1e-5;
        let [a, b] = [helix.derivatives(t - step), helix.derivatives(t + step)];
        for k in 0..3 {
            same((b[k] - a[k]) / (2.0 * step), helix.derivatives(t)[k + 1], 1e-6);
        }
    }
    assert!(Helix::cone(Frame::WORLD, 5.0, -FRAC_PI_4, [2.0, 2.0], 3.0).is_err());
    assert!(Helix::cone(Frame::WORLD, 5.0, PI / 2.0, [2.0, 2.0], 3.0).is_err());
    assert!(Helix::cone(Frame::WORLD, 5.0, 0.1, [2.0, -2.0], 3.0).is_err());
    // It may end in the tip
    let tip = Helix::cone(Frame::WORLD, 6.0, -FRAC_PI_4, [2.0, 2.0], 3.0).unwrap();
    same(tip.point(tip.end()), Vec3::Z * 6.0, 1e-12);
    same(tip.segment(1e-3).unwrap().end_point(), Vec3::Z * 6.0, 1e-9);
}

#[test]
fn a_flat_spiral() {
    let spiral = Helix::spiral(Frame::WORLD, 0.0, [4.0, 4.0], 3.0).unwrap();
    // The spiral of Archimedes r = a t has the length a / 2 (t √(1 + t²) + asinh t)
    let (a, t) = (4.0 / TAU, spiral.end());
    let long = a / 2.0 * (t * t.hypot(1.0) + (t + t.hypot(1.0)).ln());
    close(spiral.length(0.0, t), long, 1e-9);
    let curve = spiral.segment(1e-4).unwrap();
    close(curve.length(), long, 1e-3);
    close(curve.end_point().x, 12.0, 1e-12);
    let inwards = Helix::spiral(Frame::WORLD, 12.0, [-4.0, -4.0], 3.0).unwrap();
    close(inwards.length(0.0, t), long, 1e-9);
    assert!(Helix::spiral(Frame::WORLD, 12.0, [-4.0, -4.0], 3.1).is_err());
    assert!(Helix::spiral(Frame::WORLD, 0.0, [0.0, 0.0], 3.0).is_err());
    assert!(Helix::spiral(Frame::WORLD, 1.0, [1.0, 1.0], 0.0).is_err());
    assert!(spiral.segment(0.0).is_err());
}
