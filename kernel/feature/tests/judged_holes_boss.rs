// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Screw bosses against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/holes_boss.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod parts;
mod scene;

use body::Shapes;
use feature::hole::{Depth, Hole, Mouth};
use feature::plastic::{Boss, BossRibs, Step, boss};
use geom::Frame;
use judged::{Case, compare};
use num::Vec3;
use scene::scene;

fn given(case: &Case) -> Boss {
    let (ribs, [wide, deep]) = (case.list("ribs"), case.two("hole"));
    let (bore, back, step) = (case.three("bore"), case.three("back"), case.three("step"));
    let mouth = match bore[2] as u32 {
        0 => Mouth::Plain,
        1 => Mouth::Bore { diameter: bore[0], depth: bore[1] },
        _ => Mouth::Sink { diameter: bore[0], angle: bore[1].to_radians(), recess: 0.0 },
    };
    let depth = if deep > 30.0 { Depth::Through } else { Depth::Shoulder(deep) };
    let head = Mouth::Bore { diameter: back[1], depth: back[2] };
    Boss {
        diameter: case.number("d"),
        draft: case.number("lean").to_radians(),
        foot: case.number("foot"),
        ribs: (ribs[0] > 0.0).then(|| BossRibs {
            count: ribs[0] as u32,
            thickness: ribs[1],
            below: ribs[2],
            slope: ribs[3].to_radians(),
            turn: ribs[4].to_radians(),
        }),
        step: match step[0] as u32 {
            0 => Step::None,
            1 => Step::Collar { diameter: step[1], height: step[2] },
            _ => Step::Recess { diameter: step[1], depth: step[2] },
        },
        hole: (wide > 0.0).then(|| Hole { mouth, ..Hole::new(wide, depth) }),
        back: (back[0] > 0.0).then(|| Hole { mouth: head, ..Hole::new(back[0], Depth::Through) }),
    }
}

#[test]
fn bosses() {
    compare("holes_boss", |case| {
        let mut shapes = Shapes::default();
        let body = scene(&mut shapes, case)?;
        let [x, y] = case.two("at");
        let place = Frame { origin: Vec3::new(x, y, case.number("top")), ..Frame::WORLD };
        let made = boss(&mut shapes, &body, &place, &given(case))?;
        ours::body(&shapes, &made)
    });
}
