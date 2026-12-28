// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The windscreen with the dark cover before it, and the roof.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::form::{cabin, cap, cowl, eaves, hollow, screen};
use crate::kit::{Car, Stage, tag};
use crate::looks::Look;
use crate::panels::{PAINTED, cut_of};
use crate::plan::GAP;
use crate::skin::{ease, lid, panel, ray, shell};
use crate::solids::{less, push};
use crate::windows::{BORDER, MORE, SEAL, foot, post, windows};
use echoes_kernel::{Body, Result, Shapes, Vec3, common};
use std::f64::consts::FRAC_PI_2;

/// All glass above the belt, and the roof.
pub fn above(car: &mut Car) -> Result<()> {
    car.both(windows)?;
    windscreen(car)?;
    roof(car)
}

/// Where the brackets below the cover before the windscreen stand on the beam behind the front wall, from and to, on both
/// sides.
pub const COWL_BRACKETS: [Flat; 2] = [(180.0, 184.0), (520.0, 524.0)];

/// The windscreen, and the dark cover in the hollow between it and the bonnet.
fn windscreen(car: &mut Car) -> Result<()> {
    let top = eaves(1_020.0) - GAP - MORE;
    let rays = |u: f64, v: f64| {
        let z = 1_150.0 + (top - 1_150.0) * v;
        let y = (post(z) - GAP / 2.0) * (2.0 * u - 1.0);
        ray(at(screen(y, z) + 160.0, y, z), -Vec3::X)
    };
    let made = panel(&mut car.shapes, cabin, (0.0, -6.0), &[], &rays)?;
    // The knife is wider than the glass is at its foot, so that nothing of it stays beside the knife
    let mut below: Vec<Flat> = (-22..=22).map(|i| 40.0 * f64::from(i)).map(|y| (y, foot(y))).collect();
    below.extend([(880.0, 1_100.0), (-880.0, 1_100.0)]);
    let knife = push(&mut car.shapes, Axis::X, &[Drawing::sharp(&below)], 300.0, 900.0)?;
    let made = less(&car.shapes, &made, &[knife])?;
    car.add(tag("windscreen", Look::Glass, Stage::Glass, 1), &made)?;
    // The border that is printed on it, and the rubber over its upper edge
    let (reach, (upper, lower)) = BORDER;
    let print = panel(&mut car.shapes, cabin, (upper - 6.0, lower - 6.0), &[], &rays)?;
    let edge = |z: f64| post(z) - GAP / 2.0;
    let mut inner: Vec<Flat> = (-15..=15).map(|i| 44.0 * f64::from(i)).map(|y| (y, foot(y) + reach)).collect();
    let [low, high] = [1_225.0, top - reach].map(|z| (edge(z) - reach, z));
    inner.extend([low, high, (-high.0, high.1), (-low.0, low.1)]);
    let mut below: Vec<Flat> = (-22..=22).map(|i| 40.0 * f64::from(i)).map(|y| (y, foot(y) + 0.5)).collect();
    below.extend([(880.0, 1_100.0), (-880.0, 1_100.0)]);
    let knives = [Drawing::sharp(&inner), Drawing::sharp(&below)];
    let knives: Vec<_> = knives
        .into_iter()
        .map(|drawing| push(&mut car.shapes, Axis::X, &[drawing], 300.0, 1_300.0))
        .collect::<Result<_>>()?;
    let print = less(&car.shapes, &print, &knives)?;
    car.add(tag("glass border", Look::Black, Stage::Glass, 1), &print)?;
    let seam = |u: f64, v: f64| {
        let (y, z) = (600.0 * (2.0 * u - 1.0), top + 0.3 + (GAP + MORE - 0.8) * v);
        ray(at(screen(y, z) + 160.0, y, z), -Vec3::X)
    };
    let made = panel(&mut car.shapes, cabin, (SEAL, -6.0), &[], &seam)?;
    car.add(tag("windscreen seal", Look::Rubber, Stage::Glass, 1), &made)?;
    // Its upper edge is glued to a flange that goes forward from the beam under the roof
    let flange = |u: f64, v: f64| {
        let turn = 0.17 + (FRAC_PI_2 - 0.17) * v;
        ray(at(1_150.0, 560.0 * (2.0 * u - 1.0), 1_690.0), at(-turn.cos(), 0.0, turn.sin()))
    };
    let outer = |_: f64, v: f64| -11.0 - 2.5 * ease(v, 0.5, 0.9);
    let inner = |u: f64, v: f64| outer(u, v) - 2.5 - 4.0 * ease(v, 0.75, 0.95);
    let made = shell(&mut car.shapes, cabin, (&outer, &inner), (&[], &[]), &flange)?;
    let beam = crate::pillars::windscreen_header(&mut car.shapes, 0.25)?;
    let made = less(&car.shapes, &made, &[beam])?;
    car.add(tag("windscreen flange", Look::Frame, Stage::Shell, 0), &made)?;
    let upper = |u: f64, v: f64| {
        let (y, z) = (556.0 * (2.0 * u - 1.0), top - 16.0 + 8.0 * v);
        ray(at(screen(y, z) + 160.0, y, z), -Vec3::X)
    };
    let made = panel(&mut car.shapes, cabin, (-7.0, -10.75), &[], &upper)?;
    car.add(tag("windscreen bead", Look::Rubber, Stage::Glass, 1), &made)?;
    let made = cowl_cover(&mut car.shapes, (-16.0, -19.0))?;
    // The front pillars come up through it
    let [right, left] = crate::pillars::front_spaces(&mut car.shapes, 3.0)?;
    let made = less(&car.shapes, &made, &[right, left])?;
    car.add(tag("cowl cover", Look::Black, Stage::Trim, 4), &made)?;
    // It stands on brackets on the beam behind the front wall
    let beyond = over_cowl(&mut car.shapes)?;
    car.both(|car| {
        for (from, to) in COWL_BRACKETS {
            car.shape(tag("cowl bracket", Look::Black, Stage::Trim, 4), |shapes| {
                let foot = Drawing::sharp(&[
                    (500.0, 1_146.0),
                    (530.0, 1_146.0),
                    (530.0, 1_152.0),
                    (458.0, 1_192.0),
                    (458.0, 1_230.0),
                    (416.0, 1_230.0),
                    (416.0, 1_188.0),
                ]);
                let foot = push(shapes, Axis::Y, &[foot], from, to)?;
                less(shapes, &foot, std::slice::from_ref(&beyond))
            })?;
        }
        Ok(())
    })
}

/// The space of the cover in the hollow and everything over it.
pub fn over_cowl(shapes: &mut Shapes) -> Result<Body> {
    cowl_cover(shapes, (60.0, -19.25))
}

/// A layer in the hollow before the windscreen, from side to side.
fn cowl_cover(shapes: &mut Shapes, (upper, lower): (f64, f64)) -> Result<Body> {
    // At the sides it goes on below the feet of the pillars and below the bonnet, over the shoulder and as far as the doors
    let share = |u: f64| (2.0 * u - 1.0).abs().min(0.9) / 0.9;
    let rays = |u: f64, v: f64| {
        let hand = (2.0 * u - 1.0).signum();
        let (far, turn) = (share(u), ((2.0 * u - 1.0).abs() - 0.9).max(0.0) / 0.1);
        let y = (850.0 * far + 60.0 * turn) * hand;
        let (from, to) = (376.0 + 0.000_1 * y * y, screen(y, 1_216.0) + 36.0 * ease(y.abs(), 700.0, 850.0));
        ray(at(from + (to - from) * v, 850.0 * far * hand, 1_100.0), at(0.0, turn.sin() * hand, turn.cos()))
    };
    let level = |face: f64| move |u: f64, _: f64| face - hollow(850.0 * share(u));
    shell(shapes, cowl, (&level(upper), &level(lower)), (&[], &[]), &rays)
}

/// The roof is one piece that lies over the windows like a lid, with a pane of glass in it and an edge over the rear
/// window.
fn roof(car: &mut Car) -> Result<()> {
    let base = |u: f64, v: f64| {
        let x = 1_110.0 + 2_690.0 * v;
        at(x, 1_160.0 * (u - 0.5), eaves(x) - 24.0)
    };
    let made = lid(&mut car.shapes, cap, PAINTED, &base, [true; 4])?;
    let low = |x: f64| (x, eaves(x));
    let keep = [low(600.0), low(4_300.0), (4_300.0, 2_000.0), (600.0, 2_000.0)];
    let keep = push(&mut car.shapes, Axis::Y, &[Drawing::sharp(&keep)], -1_100.0, 1_100.0)?;
    let hole = push(&mut car.shapes, Axis::Z, &[sky(0.0)], 1_600.0, 2_000.0)?;
    let made = common(&car.shapes, &[&made, &keep])?;
    let made = less(&car.shapes, &made, &[hole])?;
    car.add(tag("roof", Look::Roof, Stage::Panels, 6), &made)?;
    let flat = |u: f64, v: f64| ray(at(1_230.0 + 2_200.0 * v, 1_180.0 * (u - 0.5), 1_600.0), Vec3::Z);
    let edge = GAP + MORE;
    let (reach, (upper, lower)) = BORDER;
    let mut slice = |name, look, levels: (f64, f64), drawings: &[Drawing]| -> Result<()> {
        let made = cut_of(&mut car.shapes, cap, levels, &flat, Axis::Z, drawings, (1_600.0, 2_000.0))?;
        car.add(tag(name, look, Stage::Glass, 2), &made)
    };
    slice("roof glass", Look::Glass, (-0.5, -6.0), &[sky(edge)])?;
    slice("glass border", Look::Black, (upper - 6.0, lower - 6.0), &[sky(edge + 0.5), sky(edge + reach)])?;
    slice("roof glass seal", Look::Rubber, (SEAL - 0.5, -6.0), &[sky(0.3), sky(edge - 0.3)])
}

/// The outline of the glass in the roof, seen from above.
fn sky(less: f64) -> Drawing {
    Drawing::rectangle((1_250.0 + less, -570.0 + less), (3_410.0 - less, 570.0 - less), 60.0 - less)
}
