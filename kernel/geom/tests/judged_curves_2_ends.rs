// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves through points with a given direction and bend at the ends, against `cases/judged/curves-2_ends.txt`.

mod curves_2_told;
mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_2_told::{all_of, given, way};
use curves_told::{list, points};
use geom::Spline;
use num::Error;

#[test]
fn curves_2_ends() {
    judged::compare("curves-2_ends", |case| {
        let points = points(case, "points");
        let curve = all_of(Spline::fitted_with(&points, given(case.rows("ways"), case.rows("bends")))?);
        let far = (points[points.len() - 1] - points[0]).length();
        let mut ours = curves_told::told(&curve, 5)?;
        ours.values.push(("way".into(), way(&curve, 200)?));
        for (i, sign) in [-1.0, 1.0].into_iter().enumerate() {
            let end = curve.beyond(i == 1)?;
            ours.values.push((format!("way_{i}"), list(end.direction.unwrap_or(num::Vec3::ZERO) * sign)));
            ours.values.push((format!("bend_{i}"), list(end.bend.unwrap_or(num::Vec3::ZERO) * far)));
        }
        Ok::<_, Error>(ours)
    });
}
