// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The wheels turn to both stops and go up and down, and touch nothing on the way.
//!
//! What is soft or gets longer and shorter is left out, since it is drawn in one place only: the springs with their dampers,
//! the anti-roll bar with its links, all rubber boots, and, when a wheel goes up and down, the tie rod, the half shaft and the
//! brake hose, too. When a wheel is steered, its tie rod and its brake hose are drawn anew for the stop.

use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, moved};
use electric_suv::chassis::rod_ends;
use electric_suv::check::overlap;
use electric_suv::drawing::{Drawing, at};
use electric_suv::kit::{Car, Stage, tag};
use electric_suv::knuckle::{joints, steered, steering_axis};
use electric_suv::looks::Look;
use electric_suv::plan::{
    DRIVE_JOINT, FRONT, PIVOT, RACK, RACK_TRAVEL, REAR, STEER, TRACK, TRAVEL, TYRE, UPPER_PIVOT, WHEEL,
};
use electric_suv::solids::{lathe, shifted, turned};
use electric_suv::trades::TRADES;
use electric_suv::wheels::HOSE;
use std::sync::OnceLock;

type Done = std::result::Result<(), Box<dyn std::error::Error>>;

/// The trades with everything near a wheel.
const NEAR: [&str; 13] = [
    "frame",
    "drive",
    "knuckles",
    "suspension",
    "steering",
    "brakes",
    "wheels",
    "cooling",
    "harness",
    "shell",
    "wheel houses",
    "panels: wings",
    "ends: front bumper",
];

/// What stands around a wheel and has to stay so far away from its tyre.
const AROUND: [&str; 6] = [
    "front wheel house",
    "rear wheel house",
    "wheel house wall",
    "wheel house lip",
    "wheel arch cladding",
    "front wing",
];
const APART: f64 = 15.0;

/// What bends or gets longer and shorter.
const SOFT: [&str; 14] = [
    "joint boot",
    "rod end boot",
    "rack boot",
    "inner boot",
    "outer boot",
    "air spring",
    "spring top",
    "spring clamp",
    "damper tube",
    "damper rod",
    "bar link",
    "link joint",
    "anti-roll bar",
    "brake hose",
];

/// The car around its wheels, and the trade of each part.
fn car() -> &'static (Car, Vec<&'static str>) {
    static CAR: OnceLock<(Car, Vec<&'static str>)> = OnceLock::new();
    CAR.get_or_init(|| {
        let trades = TRADES.iter().filter(|trade| NEAR.contains(&trade.name)).copied().collect::<Vec<_>>();
        assert_eq!(trades.len(), NEAR.len());
        let cars = electric_suv::trades::side_by_side(&trades, |_, _| Ok(())).unwrap_or_else(|error| panic!("{error}"));
        let (mut car, mut from) = (Car::default(), Vec::new());
        for (trade, some) in trades.iter().zip(cars) {
            car.join(some);
            from.resize(car.parts.len(), trade.name);
        }
        (car, from)
    })
}

/// The box around a part.
fn reach(car: &Car, part: usize) -> (Vec3, Vec3) {
    let part = car.parts[part];
    let start = (Vec3::new(f64::MAX, f64::MAX, f64::MAX), Vec3::new(f64::MIN, f64::MIN, f64::MIN));
    car.bodies[part.body].mesh.points.iter().map(|p| *p + part.at).fold(start, |(low, high), p| {
        (
            Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
            Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
        )
    })
}

/// A part in its place in the car.
fn placed(car: &mut Car, part: usize) -> Result<Body> {
    let part = car.parts[part];
    let body = car.bodies[part.body].clone();
    moved(&mut car.shapes, &body, &Matrix { origin: part.at, ..Matrix::IDENTITY })
}

/// The tyre with so much more on every side, but without its inner side.
fn grown(shapes: &mut Shapes, axle: f64, more: f64) -> Result<Body> {
    let (radius, half) = (TYRE.0, TYRE.1 / 2.0 + 0.8 + more);
    let tread = 127.0;
    let side = [
        (300.0, half),
        (radius - 86.0, half),
        (radius - 11.0, tread + 4.0 + more),
        (radius + 0.5 * more, tread + 0.87 * more),
        (radius + 0.87 * more, tread + 0.5 * more),
        (radius + more, tread),
    ];
    let mut ring = side.to_vec();
    ring.extend(side.iter().rev().map(|(r, y)| (*r, -y)));
    let ring = lathe(shapes, Vec3::Y, &Drawing::sharp(&ring))?;
    shifted(shapes, &ring, at(axle, TRACK, WHEEL))
}

/// Common volume of new bodies and all of the car but the parts in `without`.
fn hits(
    car: &mut Car,
    new: &[(&'static str, Body)],
    without: &[usize],
    count: usize,
    what: &str,
) -> Result<Vec<String>> {
    let boxes: Vec<(Vec3, Vec3)> = (0..count).map(|i| reach(car, i)).collect();
    let mut hits = Vec::new();
    let mut near = 0;
    for (name, body) in new {
        car.add(tag(name, Look::Steel, Stage::Wheels, 0), body)?;
    }
    let mut shapes = car.shapes.clone();
    for (number, (name, _)) in (car.parts.len() - new.len()..).zip(new) {
        let (low, high) = reach(car, number);
        for (other, (from, to)) in boxes.iter().enumerate() {
            let away = low.x > to.x || from.x > high.x || low.y > to.y || from.y > high.y;
            let theirs = car.parts[other].tag.name;
            if away || low.z > to.z || from.z > high.z || without.contains(&other) || SOFT.contains(&theirs) {
                continue;
            }
            if *name == "grown tyre" && !AROUND.contains(&theirs) {
                continue;
            }
            near += 1;
            let (volume, at) = overlap(car, &mut shapes, (number, other))?;
            if volume > 1.0 {
                hits.push(format!("{what}: {name} + {theirs}: {volume:.0} mm3 at {at:.0?}"));
            }
        }
    }
    assert!(near > 0, "{what}: nothing was near");
    Ok(hits)
}

/// The parts of the right wheel of an axle that belong to it, by trade: everything of the wheel, the brake and the knuckle,
/// and what sits in the knuckle.
fn wheel(car: &Car, trades: &[&str], axle: f64) -> Vec<usize> {
    let fits = |i: &usize| {
        let (low, high) = reach(car, *i);
        if low.y < 300.0 || low.x < axle - 600.0 || high.x > axle + 600.0 {
            return false;
        }
        let name = car.parts[*i].tag.name;
        let at_knuckle = ["joint pin", "nut M16", "rod end", "rod end pin", "outer joint"].contains(&name);
        let at_rod = name == "nut M12" && low.y > 700.0;
        ["wheels", "brakes", "knuckles"].contains(&trades[*i]) && name != "brake hose" || at_knuckle || at_rod
    };
    (0..trades.len()).filter(fits).collect()
}

/// The parts with a name at the right wheel of an axle.
fn named(car: &Car, names: &[&str], axle: f64, count: usize) -> Vec<usize> {
    let fits = |i: &usize| {
        let (low, high) = reach(car, *i);
        names.contains(&car.parts[*i].tag.name) && high.y > 300.0 && low.x > axle - 600.0 && high.x < axle + 600.0
    };
    (0..count).filter(fits).collect()
}

#[test]
fn the_steering_axis_leans_as_planned() {
    let (origin, way) = steering_axis();
    let (inward, back) = ((-way.y / way.z).atan().to_degrees(), (way.x / way.z).atan().to_degrees());
    assert!((8.0..=12.0).contains(&inward) && (4.0..=6.0).contains(&back), "{inward:.2} {back:.2}");
    let ground = origin - way * (origin.z / way.z);
    let inside = TRACK - ground.y;
    assert!(
        (0.0..=60.0).contains(&inside),
        "the axis meets the ground {inside:.1} mm inside of the middle of the tyre"
    );
    // It meets the ground before the wheel, so that the wheel runs straight by itself
    assert!(ground.x < FRONT);
    // The middle of the outer joint of the half shaft lies on the axis
    assert!((origin - at(FRONT, DRIVE_JOINT, WHEEL)).length() < 0.1, "{origin:?}");
    assert_eq!(joints(REAR)[1].z, joints(FRONT)[1].z);
    // Both stops are about equal
    let stops = [steered(RACK_TRAVEL), steered(-RACK_TRAVEL)];
    assert!((stops[0] + 24.9).abs() < 0.5 && (stops[1] - 25.4).abs() < 0.5, "{stops:?}");
}

#[test]
fn the_front_wheel_turns_to_both_stops_and_touches_nothing() -> Done {
    let (car, trades) = car();
    let mut car = car.clone();
    let count = trades.len();
    let turning = wheel(&car, trades, FRONT);
    assert!(turning.len() > 40, "{}", turning.len());
    let rods = named(&car, &["tie rod", "rod joint", "rack"], FRONT, count);
    assert_eq!(rods.len(), 3);
    let (origin, way) = steering_axis();
    let mut found = Vec::new();
    for shift in [-RACK_TRAVEL, RACK_TRAVEL] {
        let angle = steered(shift).to_radians();
        let mut new = Vec::new();
        for part in &turning {
            let body = placed(&mut car, *part)?;
            new.push((car.parts[*part].tag.name, turned(&mut car.shapes, &body, origin, way, angle)?));
        }
        // The rack and the inner joint go with it, and the rod between both joints is drawn anew
        let spin = |p: Vec3| {
            let arm = p - origin;
            origin + arm * angle.cos() + way.cross(arm) * angle.sin() + way * (way.dot(arm) * (1.0 - angle.cos()))
        };
        for part in &rods[1..] {
            let body = placed(&mut car, *part)?;
            new.push((car.parts[*part].tag.name, shifted(&mut car.shapes, &body, Vec3::Y * shift)?));
        }
        let outside = spin(at(FRONT + STEER.0, STEER.1, WHEEL + STEER.2));
        let (from, to) = rod_ends(at(FRONT - RACK.0, 384.0 + shift, RACK.1), outside);
        new.push(("tie rod", electric_suv::solids::bar(&mut car.shapes, from, to, 8.0)?));
        // The hose goes from the caliper, which turns, to the body, which does not
        let [end, near, middle, fixed] = HOSE.map(|(x, y, z)| at(FRONT + x, y, z));
        let path = [spin(end), spin(near), (spin(middle) + middle) / 2.0, fixed];
        new.push(("brake hose", electric_suv::solids::bent_pipe(&mut car.shapes, &path, 5.0, 26.0, None)?));
        // Turned and pressed up or hanging at once, it still may touch nothing
        for (up, more) in [(TRAVEL.0, 0.5), (0.0, APART), (TRAVEL.1, 0.5)] {
            let tyre = grown(&mut car.shapes, FRONT, more)?;
            let tyre = turned(&mut car.shapes, &tyre, origin, way, angle)?;
            new.push(("grown tyre", shifted(&mut car.shapes, &tyre, Vec3::Z * up)?));
        }
        // The rack reaches to the left side, where its joint and its rod go with it, too
        let left = |i: &usize| ["tie rod", "rod joint"].contains(&car.parts[*i].tag.name);
        let left: Vec<usize> = (0..count).filter(left).collect();
        let without = [turning.clone(), rods.clone(), left].concat();
        found.extend(hits(&mut car, &new, &without, count, &format!("{:.0} degrees", angle.to_degrees()))?);
        car.parts.truncate(count);
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    Ok(())
}

/// How the arms and the knuckle stand when the wheel is `up` higher: the turns of the lower arm, of the upper one and of the
/// knuckle about the direction of the car, and where the lower joint is then.
fn lifted(axle: f64, up: f64) -> ([f64; 3], Vec3) {
    let [low, high] = joints(axle).map(|p| (p.y, p.z + WHEEL));
    let turn = |(y, z): (f64, f64), by: f64| (y * by.cos() - z * by.sin(), y * by.sin() + z * by.cos());
    let less = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0, a.1 - b.1);
    let angle = |a: (f64, f64)| a.1.atan2(a.0);
    let (arm, over, neck) = (less(low, PIVOT), less(high, UPPER_PIVOT), less(high, low));
    let pose = |lower: f64| {
        let by = turn(arm, lower);
        let joint = (PIVOT.0 + by.0, PIVOT.1 + by.1);
        // The upper joint keeps its distance to the upper pivot and to the lower joint
        let there = |upper: f64| {
            let by = turn(over, upper);
            (UPPER_PIVOT.0 + by.0, UPPER_PIVOT.1 + by.1)
        };
        let wrong = |upper: f64| {
            let (y, z) = less(there(upper), joint);
            y.hypot(z) - neck.0.hypot(neck.1)
        };
        let (mut from, mut to) = (-0.8, 0.8);
        for _ in 0..60 {
            let middle = (from + to) / 2.0;
            if wrong(middle) < 0.0 { from = middle } else { to = middle }
        }
        let knuckle = angle(less(there(from), joint)) - angle(neck);
        let wheel = turn(less((TRACK, WHEEL), low), knuckle);
        ([lower, from, knuckle], joint, joint.1 + wheel.1 - WHEEL)
    };
    let (mut from, mut to) = (-0.8, 0.8);
    for _ in 0..60 {
        let middle = (from + to) / 2.0;
        if pose(middle).2 < up { from = middle } else { to = middle }
    }
    let (turns, joint, _) = pose(from);
    (turns, at(axle, joint.0, joint.1))
}

#[test]
fn the_wheels_go_up_and_down_and_touch_nothing() -> Done {
    let (car, trades) = car();
    let mut car = car.clone();
    let count = trades.len();
    let mut found = Vec::new();
    for axle in [FRONT, REAR] {
        let wheel = wheel(&car, trades, axle);
        let low = joints(axle)[0];
        let start = at(axle, low.y, low.z + WHEEL);
        let arms = named(&car, &["lower arm", "upper arm", "ball joint", "damper fork"], axle, count);
        assert_eq!(arms.len(), 5);
        // The bolt that carries the fork of the damper sits in the lower arm
        let fork = arms.iter().find(|i| car.parts[**i].tag.name == "damper fork").copied();
        let (from, to) = reach(&car, fork.ok_or("no fork")?);
        let in_arm = |i: &usize| {
            let (low, high) = reach(&car, *i);
            let middle = (low + high) / 2.0;
            ["bolt M12", "nut M12"].contains(&car.parts[*i].tag.name)
                && (from.y..to.y).contains(&middle.y)
                && (from.x - 40.0..to.x + 40.0).contains(&middle.x)
                && (from.z..from.z + 60.0).contains(&middle.z)
        };
        let bolts: Vec<usize> = (0..count).filter(in_arm).collect();
        assert_eq!(bolts.len(), 2);
        let arms = [arms, bolts].concat();
        let away = named(&car, &["tie rod", "half shaft"], axle, count);
        for up in [TRAVEL.0, TRAVEL.1] {
            let ([lower, upper, knuckle], joint) = lifted(axle, up);
            let mut new = Vec::new();
            for part in &wheel {
                let body = placed(&mut car, *part)?;
                let body = turned(&mut car.shapes, &body, start, Vec3::X, knuckle)?;
                new.push((car.parts[*part].tag.name, shifted(&mut car.shapes, &body, joint - start)?));
            }
            for part in &arms {
                let high = reach(&car, *part).1.z > 560.0 && car.parts[*part].tag.name != "damper fork";
                let (about, by) = if high { (UPPER_PIVOT, upper) } else { (PIVOT, lower) };
                let body = placed(&mut car, *part)?;
                let body = turned(&mut car.shapes, &body, at(axle, about.0, about.1), Vec3::X, by)?;
                new.push((car.parts[*part].tag.name, body));
            }
            let tyre = grown(&mut car.shapes, axle, APART)?;
            let tyre = turned(&mut car.shapes, &tyre, start, Vec3::X, knuckle)?;
            new.push(("grown tyre", shifted(&mut car.shapes, &tyre, joint - start)?));
            let without = [wheel.clone(), arms.clone(), away.clone()].concat();
            let what = format!("axle at {axle:.0}, {up:+.0} mm");
            found.extend(hits(&mut car, &new, &without, count, &what)?);
            car.parts.truncate(count);
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    Ok(())
}
