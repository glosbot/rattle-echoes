// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that took from seconds to minutes. Each is compared with a formula, and its time is printed.

use super::inputs::*;
use feature::thread::Thread;
use feature::{PathCorners, Spring, SpringEnd, Sweep, Ways, compression};
use geom::Frame;
use num::Vec3;
use std::f64::consts::{PI, TAU};

fn near(made: &Made, volume: f64) {
    let off = (made.measure.volume - volume).abs() / volume;
    println!("     by the formula {volume:.6}, {off:.1e} apart");
    // On average over the whole skin no farther off than a fifth of 0.00001 mm, within which a way is followed
    let most = 2e-6 * made.measure.area;
    assert!((made.measure.volume - volume).abs() < most, "{} is not {volume}", made.measure.volume);
}

fn rail(scale: f64, lean: f64, wall: Option<f64>, corners: PathCorners, name: &str) {
    let path = curl(scale, lean);
    let made = swept_by(
        name,
        &plain(across(&path[0]), &rings(60.0 * scale, wall.map(|wall| wall * scale)), &path),
        &Ways { corners, ..Ways::default() },
    );
    // Pappus is only right where no arc ends in a corner
    let volume = |size: f64| match lean {
        0.0 => section(size, None) * length(&path),
        _ => {
            let up = path[1].curve.tangent(0.0).expect("a line");
            let turn = path[0].length() / (140.0 * scale);
            super::random::cornered(140.0 * scale, turn, size / 2.0, path[0].end_point(), up, path[1].length())
        }
    };
    let hole = wall.map_or(0.0, |wall| volume(scale * 60.0 - 2.0 * wall * scale));
    near(&made, volume(60.0 * scale) - hole);
}

fn rings(size: f64, wall: Option<f64>) -> Vec<sketch::Border> {
    let mut result = vec![circle(size / 2.0)];
    result.extend(wall.map(|wall| super::shapes::ring(&[1.0, size / 2.0 - wall, 0.0, 0.0], true)));
    result
}

#[test]
fn a_corner_between_an_arc_and_a_line() {
    rail(1.0, 32.0, Some(4.0), PathCorners::Cut, "rail with a corner, tube");
}
#[test]
fn a_corner_between_an_arc_and_a_line_full() {
    rail(1.0, 32.0, None, PathCorners::Cut, "rail with a corner, full");
}
#[test]
fn an_arc_and_a_line_without_a_corner() {
    rail(1.0, 0.0, Some(4.0), PathCorners::Cut, "rail without a corner, tube");
}
#[test]
fn a_corner_between_an_arc_and_a_line_small() {
    rail(0.1, 32.0, Some(4.0), PathCorners::Cut, "small rail with a corner, tube");
}

#[test]
fn a_rounded_corner_between_an_arc_and_a_line() {
    let path = curl(1.0, 32.0);
    let made = swept_by(
        "rail with a rounded corner, tube",
        &plain(across(&path[0]), &rings(60.0, Some(4.0)), &path),
        &Ways { corners: PathCorners::Rounded, ..Ways::default() },
    );
    println!("{:?}", made.seconds);
}

#[test]
fn a_tapered_mast_with_a_kink() {
    let path = mast();
    let made = swept("mast", &feature::Sweep { scale: 0.5, ..plain(Frame::WORLD, &[polygon(8, 9.0)], &path) });
    println!("{:?}", made.seconds);
}

#[test]
fn a_ring_with_a_turning_square() {
    for size in [1.0, 0.5] {
        let at = |angle: f64| turned(v(27.0 * size, 0.0, 0.0), angle);
        let path = [
            super::shapes::arc(at(0.0), at(TAU / 4.0), at(TAU / 2.0)),
            super::shapes::arc(at(TAU / 2.0), at(0.75 * TAU), at(0.0)),
        ];
        let made = swept(
            "twisted ring",
            &feature::Sweep { twist: TAU / 4.0, ..plain(across(&path[0]), &[square(10.0 * size)], &path) },
        );
        near(&made, 100.0 * size * size * length(&path));
    }
}

#[test]
fn springs() {
    for (name, end) in [("open spring", SpringEnd::Open), ("closed spring", SpringEnd::Closed { turns: 1.0, gap: 0.2 })]
    {
        let spring = Spring { axis: Frame::WORLD, wire: 4.0, diameter: 40.0, left: false };
        let made = made(name, |shapes| compression(shapes, &spring, 3.0, 80.0, end, false));
        if end == SpringEnd::Open {
            // The middle climbs by the height without the leaning discs at the ends
            let mut climb = 80.0f64;
            for _ in 0..60 {
                climb = 80.0 - 4.0 * (climb / (3.0 * TAU * 20.0)).atan().cos();
            }
            near(&made, section(4.0, None) * climb.hypot(3.0 * TAU * 20.0));
        }
    }
}

#[test]
fn a_large_handrail() {
    let path = [helix(900.0, 2800.0, 1.25)];
    near(&piped("handrail", &path, 60.0, Some(3.0)), section(60.0, Some(3.0)) * length(&path));
}

#[test]
fn a_spring_along_a_helix() {
    let path = [helix(13.0, 6.0, 6.0)];
    near(&piped("spring along a helix", &path, 2.0, None), section(2.0, None) * length(&path));
}

#[test]
fn a_heating_coil() {
    for wall in [Some(2.5), None] {
        let path = coil_of_runs(6, 500.0, 40.0);
        near(&piped("heating coil", &path, 24.0, wall), section(24.0, wall) * length(&path));
    }
}

#[test]
fn along_a_conic() {
    for fullness in [0.25, 0.5, 0.75] {
        let path = [arch(fullness)];
        near(&piped(&format!("arch {fullness}"), &path, 5.0, None), section(5.0, None) * length(&path));
    }
}

#[test]
fn rods_beside_a_wave() {
    for beside in [0.0, 3.0, -3.0, 6.0, -6.0] {
        let path = [wave(beside)];
        let made = swept(&format!("rod at {beside}"), &plain(across(&path[0]), &[circle(0.5)], &path));
        near(&made, section(1.0, None) * length(&path));
    }
}

#[test]
fn along_a_drawn_curve() {
    use geom::Surface;
    let ring = Surface::Torus { frame: Frame::WORLD, major: 16.0, minor: 5.0 };
    let line = super::shapes::line(v(0.0, 0.0, 0.0), v(0.3, 6.0, 0.0));
    for limit in [0.01, 0.001, 0.0001, 0.00001] {
        let path = [ring.drawn(&line, limit).expect("a curve on the ring")];
        near(&piped(&format!("drawn within {limit}"), &path, 1.0, None), section(1.0, None) * length(&path));
    }
}

#[test]
fn a_closed_track() {
    let path = [track()];
    near(&piped("track", &path, 3.6, None), section(3.6, None) * length(&path));
}

#[test]
fn five_arcs_that_turn() {
    let mut outline = Vec::new();
    let at = |radius: f64, angle: f64| turned(v(radius, 0.0, 0.0), angle);
    for i in 0..5 {
        let from = TAU * f64::from(i) / 5.0;
        let step = TAU / 5.0;
        outline
            .push((i as u32, super::shapes::arc(at(14.0, from), at(18.0, from + step / 2.0), at(14.0, from + step))));
    }
    let path = [super::shapes::line(v(0.0, 0.0, 0.0), v(0.0, 0.0, 48.0))];
    made("five arcs", |shapes| {
        feature::sweep(shapes, &feature::Sweep { twist: 75f64.to_radians(), ..plain(Frame::WORLD, &[outline], &path) })
    });
}

/// The area of a cut across a thread, over pi. The width of a ridge falls evenly with the distance from the axis, so
/// Simpson's rule over that distance is exact.
fn mean_square(thread: &Thread) -> f64 {
    let (size, shape, air) = (&thread.size, &thread.shape, thread.air);
    let [low, high] = size.flanks;
    let (crest, root) = (shape.major / 2.0 - air, shape.minor / 2.0 - air);
    let lean = low.tan() + high.tan();
    let wide = |r: f64| size.ridge - air / low.cos() - air / high.cos() - (r - shape.pitch / 2.0) * lean;
    let middle = (root + crest) / 2.0;
    let sum = (root * wide(root) + 4.0 * middle * wide(middle) + crest * wide(crest)) * (crest - root) / 3.0;
    root * root + sum / size.pitch
}

/// Two starts, 82 mm long, and a second cut of the same length beside it: this once ended the program.
#[test]
fn a_long_thread_of_two_starts() {
    for long in [10.0, 43.0, 82.0] {
        for flat in [false, true] {
            made(&format!("spindle {long} {flat}"), |shapes| Ok(spindle(shapes, long, flat)?.0));
        }
        let mut cut = None;
        let made = made(&format!("walled {long}"), |shapes| {
            spindle(shapes, long, true)?;
            let (body, thread) = walled(shapes, long)?;
            cut = Some(thread);
            Ok(body)
        });
        let thread = cut.expect("a thread");
        let round = (thread.size.diameter / 2.0).powi(2);
        near(&made, PI * (mean_square(&thread) * long + round * thread.size.pitch));
    }
}

#[test]
fn a_turned_hyperbola() {
    let mut volume = 0.0;
    let made = made("tower", |shapes| {
        let (body, own) = tower(shapes)?;
        volume = own;
        Ok(body)
    });
    near(&made, volume);
}

/// An outline that keeps its direction only moves, so no bend is too tight for a line that stands square to all of them.
#[test]
fn an_upright_line_along_a_tight_wave() {
    let path = [through(
        &[v(0.0, 0.0, 0.0), v(3.0, -1.2, 0.0), v(6.0, 0.8, 0.0), v(9.0, -0.8, 0.0), v(12.0, 0.4, 0.0)],
        false,
    )];
    let up = [vec![(0, super::shapes::line(v(0.0, -2.5, 0.0), v(0.0, 2.5, 0.0)))]];
    let place = Frame::new(Vec3::ZERO, Vec3::X, Vec3::Y).expect("a plane");
    let made = swept("flag", &Sweep { keeps_direction: true, solid: false, ..plain(place, &up, &path) });
    let area = 5.0 * length(&path);
    assert!((made.measure.area - area).abs() < 1e-6 * area, "{} is not {area}", made.measure.area);
}

/// But a line that lies in the plane of the path would run along itself.
#[test]
fn a_level_line_along_a_tight_wave() {
    let path = [through(&[v(0.0, 0.0, 0.0), v(3.0, -4.0, 0.0), v(3.2, 4.0, 0.0), v(9.0, -0.8, 0.0)], false)];
    let level = [vec![(0, super::shapes::line(v(-1.0, 0.0, 0.0), v(1.0, 0.0, 0.0)))]];
    let place = Frame::new(Vec3::ZERO, Vec3::X, Vec3::Y).expect("a plane");
    let step = Sweep { keeps_direction: true, solid: false, ..plain(place, &level, &path) };
    let error = feature::sweep(&mut body::Shapes::default(), &step).expect_err("a wall that is folded");
    assert_eq!(error.fault, num::Fault::Refused, "{error}");
}
