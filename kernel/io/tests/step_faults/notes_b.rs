// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Inputs of the notes about threads.

use crate::make::{block, polygon, rod, v, whole, without};
use body::{Body, Shapes, cut, intersect, join};
use feature::plastic::{self, Rest};
use feature::thread::{self, Finish, Side, Thread, Tip};
use feature::{Axis, End, Extrude};
use geom::{Curve, Frame};
use num::Vec3;
use std::f64::consts::PI;

const BIG: f64 = 19.2;

fn flat(thread: &mut Thread) {
    (thread.shape.at_major, thread.shape.at_minor) = (Tip::Flat, Tip::Flat);
}

/// A six-sided bar around the z axis with a width of `BIG` between two flat sides.
fn hexagon(shapes: &mut Shapes, from: f64, to: f64) -> Body {
    let corner = BIG / 3f64.sqrt();
    let corners: Vec<[f64; 2]> =
        (0..6).map(|i| (f64::from(i) * PI / 3.0).sin_cos()).map(|(sin, cos)| [corner * cos, corner * sin]).collect();
    let step = Extrude {
        place: Frame { origin: v(0.0, 0.0, from), ..Frame::WORLD },
        borders: &[polygon(&corners)],
        start: 0.0,
        end: to - from,
        taper: [0.0; 2],
        solid: true,
    };
    feature::extrude(shapes, &step).unwrap()
}

/// With the corners turned off at 30 degrees at one end, `out` along z.
fn chamfered(shapes: &mut Shapes, body: &Body, height: f64, out: f64) -> Body {
    let end = |back: f64| End { centre: v(0.0, 0.0, height - out * back), radius: BIG * 0.48 + back * 3f64.sqrt() };
    let tool = feature::cone(shapes, end(-0.01), end(2.0 * BIG)).unwrap();
    intersect(shapes, body, &tool).unwrap()
}

/// M12 with flat tips and a gap of 0.15 mm, cut from the tip of a bolt with a hexagon head, running out.
pub fn run_out_bolt(shapes: &mut Shapes, run: f64, smaller: f64) -> Body {
    let size = thread::find("M12").unwrap();
    let mut thread = Thread::new(Frame::WORLD, size, Side::Outside, 25.0).unwrap();
    flat(&mut thread);
    thread.shape.major -= smaller;
    thread.air = 0.15;
    thread.finish = [Finish::Through, Finish::RunOut(run)];
    let pin = rod(shapes, Vec3::ZERO, v(0.0, 0.0, 40.1), 6.0);
    let head = hexagon(shapes, 40.0, 47.8);
    let blank = join(shapes, &[&pin, &head]).unwrap();
    thread::cut(shapes, &blank, &thread).unwrap()
}

/// A rod of 1/2-13 UNC that is all thread, with a gap of 0.1 mm and a chamfer at both ends.
pub fn unc_rod(shapes: &mut Shapes, length: f64, chamfer: f64) -> Body {
    let size = thread::find("1/2-13 UNC").unwrap();
    let mut thread = Thread::new(Frame::WORLD, size, Side::Outside, length).unwrap();
    flat(&mut thread);
    // As the turnbuckle has it: the crests a little lower
    thread.shape.major -= 0.2 * thread.size.pitch;
    thread.air = 0.1;
    thread::rod(shapes, &thread, [chamfer; 2]).unwrap()
}

/// The bolt of the bolted joint, M12x1.75 with 20 mm of plates.
fn joint_thread() -> Thread {
    let size = thread::find("M12").unwrap();
    let pitch = size.pitch;
    // 2 pitches, the nut of 0.85 d, the washer of 0.2 d, then 3.5 pitches
    let threaded = 2.0 * pitch + 1.05 * 12.0 + 3.5 * pitch;
    let mut thread = Thread::new(Frame::WORLD, size, Side::Outside, threaded).unwrap();
    flat(&mut thread);
    thread.shape.major -= 0.2 * pitch;
    thread.air = 0.15;
    thread.finish = [Finish::Through, Finish::RunOut(2.0 * pitch)];
    thread
}

/// Its nut, 10.2 mm high, with the thread through both faces, chamfered.
pub fn joint_nut(shapes: &mut Shapes) -> Body {
    let outside = joint_thread();
    let pitch = outside.size.pitch;
    let (from, to) = (2.0 * pitch, 2.0 * pitch + 0.85 * 12.0);
    let mut inside = Thread { side: Side::Inside, shape: outside.size.inside.unwrap(), ..outside.clone() };
    flat(&mut inside);
    inside.shape.minor += 0.2 * pitch;
    (inside.ends, inside.finish) = ([from, to], [Finish::Through; 2]);
    let prism = hexagon(shapes, from, to);
    let nut = thread::cut(shapes, &prism, &inside).unwrap();
    let nut = chamfered(shapes, &nut, from, -1.0);
    chamfered(shapes, &nut, to, 1.0)
}

/// Its bolt, whole.
pub fn joint_bolt(shapes: &mut Shapes) -> Body {
    let thread = joint_thread();
    let (d, pitch) = (12.0, thread.size.pitch);
    let under_head = 2.0 * pitch + 1.05 * d + 20.0;
    let pin = rod(shapes, Vec3::ZERO, v(0.0, 0.0, under_head + 0.1), d / 2.0);
    let top = hexagon(shapes, under_head, under_head + 0.65 * d);
    let top = chamfered(shapes, &top, under_head + 0.65 * d, 1.0);
    let blank = join(shapes, &[&pin, &top]).unwrap();
    let bolt = thread::cut(shapes, &blank, &thread).unwrap();
    let end = |radius: f64, z: f64| End { centre: v(0.0, 0.0, z), radius };
    let point =
        feature::cone(shapes, end(d / 2.0 - 0.9 * pitch, 0.0), end(d / 2.0 + 0.6 * pitch, 1.5 * pitch)).unwrap();
    let above = rod(shapes, v(0.0, 0.0, 1.5 * pitch), v(0.0, 0.0, under_head + 0.65 * d), BIG);
    let keep = join(shapes, &[&point, &above]).unwrap();
    intersect(shapes, &bolt, &keep).unwrap()
}

/// The same nut without a quarter.
pub fn quarter_nut(shapes: &mut Shapes) -> Body {
    let nut = joint_nut(shapes);
    without(shapes, &nut, v(0.0, -24.0, 0.0), v(24.0, 0.0, 108.0))
}

/// A screw of Tr 20x8 P4, two starts, cut into a pin over `length` mm and running out, and a plain piece beside it.
pub fn long_screw(shapes: &mut Shapes, length: f64) -> Body {
    let size = thread::find("Tr 20x8 P4").unwrap();
    let pitch = size.pitch;
    let mut screw = Thread::new(Frame::WORLD, size, Side::Outside, length).unwrap();
    flat(&mut screw);
    screw.air = 0.1;
    screw.finish = [Finish::Through, Finish::RunOut(pitch)];
    let pin = rod(shapes, Vec3::ZERO, v(0.0, 0.0, length + 10.0), 10.0);
    thread::cut(shapes, &pin, &screw).unwrap()
}

/// Half of a body behind the plane y = 0.
pub fn half_bolt(shapes: &mut Shapes) -> Body {
    let bolt = run_out_bolt(shapes, 3.5, 0.0);
    let front = block(shapes, v(-30.0, -30.0, -30.0), v(30.0, 0.0, 70.0));
    cut(shapes, &bolt, &[&front]).unwrap()
}

/// A thick ring that is the eye at the end of a round body: a ring with one hole in its skin.
fn eye(shapes: &mut Shapes) -> Body {
    let end = |x: f64| End { centre: v(x, 0.0, 0.0), radius: 35.0 };
    let tube = feature::cone(shapes, end(-18.0), end(0.0)).unwrap();
    let axis = Axis { origin: v(-35.0, 0.0, 0.0), direction: Vec3::Y };
    let ring = feature::torus(shapes, &axis, 16.0, 7.0).unwrap();
    join(shapes, &[&tube, &ring]).unwrap()
}

/// The same eye without its half with y < 0. The border along the end of the round body leaves its corners along the ring.
fn half_eye(shapes: &mut Shapes) -> Body {
    let whole = eye(shapes);
    without(shapes, &whole, v(-80.0, -50.0, -50.0), v(20.0, 0.0, 50.0))
}

/// Half of a round pit in a block that is open to one side, too: there the border leaves its corners straight down.
fn open_pit(shapes: &mut Shapes) -> Body {
    let part = block(shapes, v(-10.0, -20.0, -20.0), v(20.0, 20.0, 0.0));
    let ball = feature::sphere(shapes, Vec3::ZERO, 12.0).unwrap();
    cut(shapes, &part, &[&ball]).unwrap()
}

/// A ball that a string of 0.6 mm touches: its skin is whole but for a hole that is too small for a pole in its middle.
fn ball_with_string(shapes: &mut Shapes) -> Body {
    let ball = feature::sphere(shapes, Vec3::ZERO, 12.0).unwrap();
    let string = rod(shapes, v(0.0, -20.0, 12.0), v(0.0, 20.0, 12.0), 0.3);
    join(shapes, &[&ball, &string]).unwrap()
}

/// A round grip of 36 mm with a ball of the same radius at its end, which it touches along a whole circle. With `flat` it has
/// two flat places.
fn domed_grip(shapes: &mut Shapes, flat: bool) -> Body {
    let mut grip = rod(shapes, Vec3::ZERO, v(120.0, 0.0, 0.0), 18.0);
    if flat {
        let place = Frame { origin: Vec3::Z * 16.0, ..Frame::WORLD };
        let corners = [[28.0, -10.0], [78.0, -10.0], [78.0, 10.0], [28.0, 10.0]];
        let spot = whole(Curve::Circle { frame: Frame { origin: Vec3::X * 98.0, ..Frame::WORLD }, radius: 9.0 });
        for borders in [polygon(&corners), spot] {
            grip = plastic::rest(shapes, &grip, &Rest { place, borders: &[borders], wall: None }).unwrap();
        }
    }
    let dome = feature::sphere(shapes, v(120.0, 0.0, 0.0), 18.0).unwrap();
    join(shapes, &[&grip, &dome]).unwrap()
}

type Make = fn(&mut Shapes) -> Body;

pub fn all() -> Vec<(&'static str, Make)> {
    let mut all: Vec<(&'static str, Make)> = vec![
        ("run out bolt 3.5", |shapes| run_out_bolt(shapes, 3.5, 0.0)),
        ("run out bolt 5.25", |shapes| run_out_bolt(shapes, 5.25, 0.35)),
        ("run out bolt half", half_bolt),
        ("unc rod 20", |shapes| unc_rod(shapes, 20.0, 1.5)),
        ("unc rod 38", |shapes| unc_rod(shapes, 38.0, 1.5)),
        ("unc rod 20 plain", |shapes| unc_rod(shapes, 20.0, 0.0)),
        ("joint nut", joint_nut),
        ("joint nut quarter", quarter_nut),
        ("joint bolt", joint_bolt),
        ("eye", eye),
        ("domed grip plain", |shapes| domed_grip(shapes, false)),
        ("domed grip flat", |shapes| domed_grip(shapes, true)),
        ("half eye", half_eye),
        ("open pit", open_pit),
        ("ball with string", ball_with_string),
        ("screw 43", |shapes| long_screw(shapes, 43.0)),
    ];
    // These take gigabytes or minutes: only when STEP_BIG is set
    if std::env::var_os("STEP_BIG").is_some() {
        let big: [(&'static str, Make); 2] = [
            ("screw 82", |shapes| long_screw(shapes, 82.0)),
            ("balls 257", |shapes| crate::notes_c::balls(shapes, 257)),
        ];
        all.extend(big);
    }
    all
}
