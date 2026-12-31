// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies, views and measures of the cases `drawings_*`, as `cases/judges/ops/drawings_parts.py` has them.

use crate::judged::{Case, Ours};
use crate::parts::{around, made, sizes, vector};
use body::{Body, Shapes};
use drawing::{Kind, Line, View};
use geom::Frame;
use num::{Result, Vec3};

/// The bodies of a case: lists of parts, with a row that is only 0 between two bodies.
pub fn bodies(case: &Case) -> Result<(Shapes, Vec<Body>)> {
    let mut shapes = Shapes::default();
    let rows = case.rows("parts");
    let bodies = rows.split(|row| row[..] == [0.0]).map(|rows| made(&mut shapes, rows)).collect::<Result<_>>()?;
    Ok((shapes, bodies))
}

/// The view of a case: from far away, or from an eye.
pub fn view(case: &Case) -> View {
    let [up, along] = ["up", "along"].map(|name| vector(&case.three(name)));
    let eye = case.number("eye");
    let place = Frame::new(Vec3::ZERO, up, along).expect("a place");
    View { place, eye: (eye > 0.0).then_some(eye) }
}

/// The lengths of the lines on the drawing, and the box and the centre of the visible ones. Lines right under other ones
/// do not count.
pub fn measured(lines: &[Line]) -> Ours {
    let names = ["visible", "visible_smooth", "hidden", "hidden_smooth"];
    let mut values = Vec::new();
    for (i, name) in names.into_iter().enumerate() {
        let is_it =
            |line: &&Line| !line.under && line.visible == (i < 2) && (line.kind == Kind::Smooth) == (i % 2 == 1);
        let size: f64 = lines.iter().filter(is_it).flat_map(|line| &line.flat).map(|flat| sizes(flat).0).sum();
        if size > 1e-9 {
            values.push((name.to_string(), vec![size]));
        }
    }
    let visible = || lines.iter().filter(|line| line.visible).flat_map(|line| &line.flat);
    let (size, moment) = visible().map(sizes).fold((0.0, Vec3::ZERO), |a, b| (a.0 + b.0, a.1 + b.1));
    let centre = moment / size;
    values.push(("centre".into(), vec![centre.x, centre.y, 0.0]));
    values.push(("box".into(), around(visible()).to_vec()));
    values.push(("inside".into(), vec![inside(visible())]));
    Ours { values, ..Ours::default() }
}

/// The area of everything that lines go around. Not a number where they do not close, so that no case passes by it.
fn inside<'a>(lines: impl Iterator<Item = &'a geom::Segment>) -> f64 {
    let lines: Vec<_> = (0..).zip(lines.cloned()).collect();
    area2d::enclosed(&lines).map_or(f64::NAN, |areas| areas.iter().map(|area| area.size).sum())
}
