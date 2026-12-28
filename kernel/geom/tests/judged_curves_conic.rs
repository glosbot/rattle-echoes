// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parabolas, hyperbolas and conic arcs against `cases/judged/curves_conic.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, told, vec};
use geom::{Conic, Frame, Hyperbola, Parabola};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};

fn frame(case: &Case) -> Result<Frame> {
    let [origin, z, x] = ["origin", "z", "x"].map(|name| vec(case.three(name)));
    Frame::new(origin, z, x).ok_or_else(|| Error::refused("the axes of the place"))
}

#[test]
fn curves_conic() {
    judged::compare("curves_conic", |case| {
        let point = |name| vec(case.three(name));
        let with = |mut ours: Ours, name: &str, values: Vec<f64>| {
            ours.values.push((name.into(), values));
            ours
        };
        let far = |curve: Vec3| Ours::numbers(&[("distance", (curve - point("to")).length())]);
        Ok::<Ours, Error>(match case.word("what") {
            "parabola" => {
                let curve = Parabola::new(frame(case)?, case.number("focal"))?;
                let ours = told(&curve.piece(case.number("at"), case.number("to"))?, 5)?;
                with(ours, "focus", list(curve.focus()))
            }
            "hyperbola" => {
                let curve = Hyperbola::new(frame(case)?, case.number("major"), case.number("minor"))?;
                let ours = told(&curve.piece(case.number("at"), case.number("to"))?, 5)?;
                with(with(ours, "focus", list(curve.foci()[0])), "eccentricity", vec![curve.eccentricity()])
            }
            "through" => {
                let curve = Hyperbola::from_centre(point("centre"), point("tip"), point("point"))?;
                told(&curve.piece(case.number("at"), case.number("to"))?, 5)?
            }
            "conic" => {
                let conic = Conic::new(point("start"), point("apex"), point("end"), case.number("rho"))?;
                with(told(&conic.segment(), 5)?, "shoulder", list(conic.shoulder()))
            }
            "near_parabola" => {
                let curve = Parabola::new(Frame::WORLD, case.number("sizes"))?;
                far(curve.point(curve.nearest(point("to"))))
            }
            "near_hyperbola" => {
                let [major, minor] = case.two("sizes");
                let curve = Hyperbola::new(Frame::WORLD, major, minor)?;
                far(curve.point(curve.nearest(point("to"))))
            }
            other => panic!("{other}"),
        })
    });
}
