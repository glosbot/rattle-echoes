// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The glass of both doors goes down into its door and touches nothing on the way.

use echoes_kernel::Vec3;
use electric_suv::check::overlap;
use electric_suv::form::belt;
use electric_suv::kit::Car;
use electric_suv::lift::{DRAWN, WAYS};
use electric_suv::trades::TRADES;

type Done = Result<(), Box<dyn std::error::Error>>;

/// The trades with everything near a door glass.
const NEAR: [&str; 5] = ["shell", "doors", "panels: sides", "panels: glass and roof", "trim"];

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

/// How the glass is drawn in and what share of its way it is lowered: closed, drawn in, and on its way down to the end.
/// The first steps are short, since the upper edge passes the seals of the roof there.
const STEPS: [(f64, f64); 9] = [
    (0.0, 0.0),
    (DRAWN, 0.0),
    (DRAWN, 0.05),
    (DRAWN, 0.1),
    (DRAWN, 0.2),
    (DRAWN, 0.4),
    (DRAWN, 0.6),
    (DRAWN, 0.8),
    (DRAWN, 1.0),
];

#[test]
fn the_door_glass_goes_down_and_touches_nothing() -> Done {
    let mut car = Car::default();
    for trade in TRADES.iter().filter(|trade| NEAR.contains(&trade.name)) {
        (trade.build)(&mut car)?;
    }
    let count = car.parts.len();
    let find = |name: &str, group: Option<u32>, times: usize| {
        let fits = |i: &usize| {
            let part = &car.parts[*i];
            part.tag.name == name && part.at.y > 0.0 && group.is_none_or(|group| part.tag.group == group)
        };
        let found: Vec<usize> = (0..count).filter(fits).collect();
        if found.len() == times { Ok(found) } else { Err(format!("{} times {name}", found.len())) }
    };
    // The right glass, the carrier that is fixed to it, and the two cheeks that are fixed to the carrier
    let mut moving = Vec::new();
    for (door, way) in (1..).zip(&WAYS) {
        let mut parts = find(way.window.name, None, 1)?;
        parts.extend(find("window carrier", Some(door), 1)?);
        parts.extend(find("window guide", Some(door), 2)?);
        moving.push((way, parts));
    }
    let boxes: Vec<(Vec3, Vec3)> = (0..count).map(|i| reach(&car, i)).collect();
    let mut hits = Vec::new();
    let (mut looked, mut lowest) = (Vec::new(), Vec::new());
    for (way, parts) in moving {
        for (drawn, share) in STEPS {
            let down = way.down * share;
            for number in parts.iter().copied() {
                let part = car.parts[number];
                // The parts keep their bodies around their own middle
                let place = echoes_kernel::Matrix { origin: part.at, ..echoes_kernel::Matrix::IDENTITY };
                let there = echoes_kernel::moved(&mut car.shapes, &car.bodies[part.body].clone(), &place)?;
                let there = way.moved(&mut car.shapes, &there, drawn, down)?;
                car.add(part.tag, &there)?;
                let new = car.parts.len() - 1;
                let (low, high) = reach(&car, new);
                if number == parts[0] && share == 1.0 {
                    lowest.push(high.z - belt(way.middle));
                }
                for (other, (from, to)) in boxes.iter().enumerate() {
                    let apart = low.x > to.x || from.x > high.x || low.y > to.y || from.y > high.y;
                    if apart || low.z > to.z || from.z > high.z || parts.contains(&other) {
                        continue;
                    }
                    let mut shapes = car.shapes.clone();
                    let (volume, at) = overlap(&car, &mut shapes, (new, other))?;
                    let name = car.parts[other].tag.name;
                    looked.push(name);
                    if volume > 1.0 {
                        let what = part.tag.name;
                        hits.push(format!("{what} {down:.0} mm lower + {name}: {volume:.0} mm3 at {at:.0?}"));
                    }
                }
            }
        }
    }
    assert!(hits.is_empty(), "{}", hits.join("\n"));
    // All that is beside the glass was looked at, and the glass is out of sight at the end
    let beside = ["window frame", "window rail", "window seal", "door sheet", "door frame", "front door skin"];
    for name in beside.into_iter().chain(["pillar seal", "belt strip", "rear door skin"]) {
        assert!(looked.contains(&name), "{name} was never near the glass: {looked:?}");
    }
    assert!(lowest.iter().all(|over| *over < 0.0), "the glass still stands out of the door: {lowest:?}");
    Ok(())
}
