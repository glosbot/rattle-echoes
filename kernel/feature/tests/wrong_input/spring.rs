// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `spring`: wire, coil, compression and tension springs.

use crate::fix::{BAD, Fix, NAN, Table, either};
use body::Body;
use feature::{Across, Beside, Coil, CoilSize, Hook, Spring, SpringEnd, Wire, coil, compression, tension, wire};
use geom::Frame;
use num::{Result, Vec3};
use sketch::Border;

fn one(body: &Body) -> Vec<&Body> {
    vec![body]
}

const SPRING: Spring = Spring { axis: Frame::WORLD, wire: 1.0, diameter: 8.0, left: false };
const ENDS: SpringEnd = SpringEnd::Closed { turns: 1.0, gap: 0.1 };

fn wound(f: &mut Fix, borders: &[Border], radius: f64, size: CoilSize, taper: f64, axis: Frame) -> Result<()> {
    let step = Coil { axis, borders, radius, size, taper, across: Across::Wire, left: false };
    let body = coil(&mut f.shapes, &step);
    either(f, body, one)
}

fn round() -> Border {
    wire(Wire::Round(1.0), Beside::On).expect("a wire")
}

const SIZE: CoilSize = CoilSize::TurnsPitch { turns: 2.0, pitch: 3.0 };

#[test]
fn wire_coil_and_springs() {
    let mut table = Table(Vec::new());
    table.each("wire size", "wire", &BAD, |_, size| {
        wire(Wire::Round(size), Beside::On).map(drop)?;
        Ok(())
    });
    table.each("square wire size", "wire", &[NAN, -1.0, 0.0, 1e-300], |_, size| {
        wire(Wire::TipIn(size), Beside::Inside).map(drop)
    });
    table.add("coil, ordinary", "", |f| wound(f, &[round()], 5.0, SIZE, 0.0, Frame::WORLD));
    table.each("coil radius", "?", &BAD, |f, radius| wound(f, &[round()], radius, SIZE, 0.0, Frame::WORLD));
    table.each("coil taper", "?", &BAD, |f, taper| wound(f, &[round()], 5.0, SIZE, taper, Frame::WORLD));
    table.each("coil turns", "?", &BAD, |f, turns| {
        wound(f, &[round()], 5.0, CoilSize::TurnsPitch { turns, pitch: 3.0 }, 0.0, Frame::WORLD)
    });
    table.each("coil pitch", "?", &BAD, |f, pitch| {
        wound(f, &[round()], 5.0, CoilSize::TurnsPitch { turns: 2.0, pitch }, 0.0, Frame::WORLD)
    });
    table.each("coil height", "?", &BAD, |f, height| {
        wound(f, &[round()], 5.0, CoilSize::HeightPitch { height, pitch: 3.0 }, 0.0, Frame::WORLD)
    });
    table.each("coil height over turns", "?", &BAD, |f, height| {
        wound(f, &[round()], 5.0, CoilSize::TurnsHeight { turns: 2.0, height }, 0.0, Frame::WORLD)
    });
    table.each("spiral pitch", "?", &BAD, |f, pitch| {
        wound(f, &[round()], 5.0, CoilSize::Spiral { turns: 2.0, pitch }, 0.0, Frame::WORLD)
    });
    table.add("coil without outline", "?", |f| wound(f, &[], 5.0, SIZE, 0.0, Frame::WORLD));
    table.add("coil of an empty border", "?", |f| wound(f, &[vec![]], 5.0, SIZE, 0.0, Frame::WORLD));
    for (name, axis) in [
        ("NaN", Frame { origin: Vec3::X * NAN, ..Frame::WORLD }),
        ("1e300", Frame { origin: Vec3::X * 1e300, ..Frame::WORLD }),
        ("none", Frame { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO, ..Frame::WORLD }),
        ("left-handed", Frame { z: -Vec3::Z, ..Frame::WORLD }),
    ] {
        table.add(format!("coil, axis {name}"), "?", move |f| wound(f, &[round()], 5.0, SIZE, 0.0, axis));
        table.add(format!("spring, axis {name}"), "?", move |f| {
            let body = compression(&mut f.shapes, &Spring { axis, ..SPRING }, 3.0, 20.0, ENDS, false);
            either(f, body, one)
        });
    }
    table.each("spring wire", "?", &BAD, |f, size| {
        let body = compression(&mut f.shapes, &Spring { wire: size, ..SPRING }, 3.0, 20.0, ENDS, false);
        either(f, body, one)
    });
    table.each("spring diameter", "?", &BAD, |f, diameter| {
        let body = compression(&mut f.shapes, &Spring { diameter, ..SPRING }, 3.0, 20.0, ENDS, true);
        either(f, body, one)
    });
    table.each("spring turns", "?", &BAD, |f, turns| {
        let body = compression(&mut f.shapes, &SPRING, turns, 20.0, ENDS, false);
        either(f, body, one)
    });
    table.each("spring length", "?", &BAD, |f, length| {
        let body = compression(&mut f.shapes, &SPRING, 3.0, length, ENDS, true);
        either(f, body, one)
    });
    table.each("closed turns", "?", &BAD, |f, turns| {
        let end = SpringEnd::Closed { turns, gap: 0.1 };
        let body = compression(&mut f.shapes, &SPRING, 3.0, 20.0, end, false);
        either(f, body, one)
    });
    table.each("closed gap", "?", &BAD, |f, gap| {
        let end = SpringEnd::Closed { turns: 1.0, gap };
        let body = compression(&mut f.shapes, &SPRING, 3.0, 20.0, end, false);
        either(f, body, one)
    });
    table.each("tension turns", "?", &BAD, |f, turns| {
        let body = tension(&mut f.shapes, &SPRING, turns, 0.1, [Hook::None; 2]);
        either(f, body, one)
    });
    table.each("tension gap", "?", &BAD, |f, gap| {
        let body = tension(&mut f.shapes, &SPRING, 3.0, gap, [Hook::None; 2]);
        either(f, body, one)
    });
    for number in BAD {
        for which in 0..5 {
            table.add(format!("hook {which} with {number:e}"), "?", move |f| {
                let hook = match which {
                    0 => Hook::Leg(number),
                    1 => Hook::Side(number),
                    2 => Hook::Centre { bend: number, rise: 4.0, angle: 3.0 },
                    3 => Hook::Centre { bend: 2.0, rise: number, angle: 3.0 },
                    _ => Hook::Centre { bend: 2.0, rise: 4.0, angle: number },
                };
                let body = tension(&mut f.shapes, &SPRING, 3.0, 0.1, [hook, Hook::None]);
                either(f, body, one)
            });
        }
    }
    table.run();
}
