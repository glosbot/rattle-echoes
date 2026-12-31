// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closed splines without a seam, against `cases/judged/curves-2_periodic.txt`.

mod curves_2_told;
mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_2_told::{all_of, way};
use geom::{Periodic, Spline};
use judged::Ours;
use num::Error;

#[test]
fn curves_2_periodic() {
    judged::compare("curves-2_periodic", |case| {
        let (degree, knots) = (case.number("degree") as usize, case.list("knots"));
        let (points, weights) = (curves_told::points(case, "points"), case.list("weights"));
        let (curve, closing) = if case.word("what") == "round" {
            let weights = Some(weights).filter(|list| !list.is_empty());
            let round = Periodic { degree, knots, points, weights };
            round.check()?;
            let begin = case.number("begin");
            (if begin == 0.0 { round } else { round.beginning_at(begin)? }, false)
        } else {
            let spline = Spline { degree, knots, points, weights };
            spline.check().map_err(Error::refused)?;
            match Periodic::closing(&spline, case.number("limit")) {
                Some(round) => (round, true),
                None => return Ok(Ours::numbers(&[("closed", 0.0)])),
            }
        };
        let opened = curve.opened();
        let poles = opened.points.len() as f64;
        let segment = all_of(opened);
        let mut ours = curves_told::told(&segment, 5)?;
        ours.values.push(("way".into(), way(&segment, 200)?));
        if closing {
            ours.values.push(("closed".into(), vec![1.0]));
            ours.values.push(("smooth".into(), vec![curve.smoothness() as f64]));
        } else {
            ours.values.push(("poles".into(), vec![poles]));
        }
        Ok::<_, Error>(ours)
    });
}
