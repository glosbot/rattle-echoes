// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bus shelter with a corrugated roof: the surveyed surface has far too many points and is made lean.

use crate::draw::{block, border, dots, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    examine, moved,
    surface::SplineSurface,
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "shelter",
    name: "Bus shelter with a corrugated roof",
    about: "Each wave of the old roof was surveyed as a surface through 25 points. A surface with far fewer control \
            points is made that stays within the tolerance everywhere, and the sheet of the new roof is cut to its shape.",
    look_at: "Above the roof stand both nets: the grey one of the surveyed surface is crowded, the orange one of the \
              lean surface has a few beads for each wave. Open the tolerance and beads go away.",
    variants: &["curve or surface with fewer points, within a tolerance"],
    settings: &[
        Setting::length("tolerance", "Tolerance", 0.2, 0.05, 1.0),
        Setting::count("waves", "Waves", 5, 4, 7),
        Setting::length("height", "Height of the waves", 4.0, 3.0, 6.0),
    ],
    build,
};

/// Half the width of the roof, its depth, the thickness of the sheet and the height of the posts.
const HALF: f64 = 90.0;
const DEPTH: f64 = 70.0;
const SHEET: f64 = 1.5;
const POSTS: f64 = 110.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tolerance, waves) = (values.number("tolerance")?, f64::from(values.count("waves")?));
    let height = values.number("height")?;

    stage.step("Survey", "25 points across one wave of the old roof, and the surface through them, front to back.");
    let width = 2.0 * HALF / waves;
    let points: Vec<Vec3> = (0..=24)
        .map(|number| {
            let share = f64::from(number) / 24.0;
            let x = width * share - HALF;
            Vec3::new(x, 0.0, POSTS + 10.0 + height * (TAU * share).cos())
        })
        .collect();
    // Level at both ends, so that one wave goes over into the next.
    let surveyed = Spline::through(&points, Some(Vec3::X), Some(Vec3::X)).map_err(Error::refused)?;
    let surveyed = SplineSurface::extruded(&surveyed, Vec3::Y * DEPTH);

    stage.step("Fewer points", format!("A surface with as few points as are found within {tolerance} mm."));
    let lean = surveyed.simpler(tolerance)?;

    stage.step(
        "Roof",
        "The front edge of the lean surface and a copy 1.5 mm higher bound a panel, one after the other.",
    );
    let section = lean.line_at_v(lean.domain_v().0);
    let panel = corrugated(&mut stage.shapes, &section)?;
    let volume = examine(&stage.shapes, &panel)?.1?.volume;
    let count = values.count("waves")?;
    for number in 0..count {
        let along = Matrix { origin: Vec3::X * (width * f64::from(number)), ..Matrix::IDENTITY };
        let solid = moved(&mut stage.shapes, &panel, &along)?;
        let look = if number % 2 == 0 { Look::Blue } else { Look::Aluminium };
        stage.show(format!("Roof panel {}", number + 1), look, solid)?;
    }

    stage.step("Shelter", "Four posts, a back wall of clear plastic and a bench.");
    let mut posts = Vec::new();
    let (start, end) = section.domain();
    let under: Vec<Vec3> = (0..=600).map(|i| section.point(start + (end - start) * f64::from(i) / 600.0)).collect();
    for x in [-HALF + 10.0, HALF - 10.0] {
        // A post reaches up to the lowest place of the wave above it; every wave repeats the first one.
        let above = |p: &&Vec3| ((p.x - x + width / 2.0).rem_euclid(width) - width / 2.0).abs() <= 3.2;
        let low = under.iter().filter(above).map(|p| p.z).fold(f64::MAX, f64::min) - 0.1;
        for y in [8.0, DEPTH - 8.0] {
            posts.push(rod(&mut stage.shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, low), 3.0)?);
        }
    }
    stage.show("Posts", Look::Steel, together(&posts)?)?;
    let wall = block(
        &mut stage.shapes,
        Vec3::new(-HALF + 14.0, DEPTH - 9.0, 25.0),
        Vec3::new(HALF - 14.0, DEPTH - 7.0, 85.0),
    )?;
    stage.show("Back wall", Look::Clear, wall)?;
    let mut bench = vec![block(&mut stage.shapes, Vec3::new(-55.0, 30.0, 32.0), Vec3::new(55.0, 52.0, 37.0))?];
    for x in [-48.0, 44.0] {
        bench.push(block(&mut stage.shapes, Vec3::new(x, 36.0, 0.0), Vec3::new(x + 4.0, 46.0, 31.5))?);
    }
    stage.show("Bench", Look::Wood, together(&bench)?)?;
    let ground =
        block(&mut stage.shapes, Vec3::new(-HALF - 10.0, -15.0, -6.0), Vec3::new(HALF + 10.0, DEPTH + 10.0, -0.2))?;
    stage.show("Pavement", Look::Grey, ground)?;

    stage.step("Both nets", "The control points above the front edge: surveyed higher up, lean just above the roof.");
    // The front row of a net, repeated wave after wave.
    let above = |net: &SplineSurface, lift: f64| -> Vec<Vec3> {
        let mut row: Vec<Vec3> = Vec::new();
        for number in 0..count {
            let by = Vec3::new(width * f64::from(number), 0.0, lift);
            let points = net.points.iter().step_by(net.count_v()).skip(usize::from(number > 0));
            row.extend(points.map(|p| *p + by));
        }
        row
    };
    for (name, look, surface, lift, bead) in
        [("Surveyed net", Look::Grey, &surveyed, 42.0, 1.3), ("Lean net", Look::Mark, &lean, 18.0, 3.2)]
    {
        let points = above(surface, lift);
        let beads = dots(&mut stage.shapes, &points, bead)?;
        stage.show(name, look, beads)?;
        // Rods between the beads of the lean net; each ends before the next one.
        if bead > 2.0 {
            let mut rods = Vec::new();
            for pair in points.windows(2) {
                let Some(way) = (pair[1] - pair[0]).unit() else { continue };
                rods.push(rod(&mut stage.shapes, pair[0] + way * 1.9, pair[1] - way * 1.9, 0.4)?);
            }
            stage.show(format!("{name}, rods"), look, together(&rods)?)?;
        }
    }

    stage.note("Control points of one wave, surveyed", surveyed.points.len() as f64, "");
    stage.note("Control points of one wave, made lean", lean.points.len() as f64, "");
    stage.note("Farthest the surface moved, on a grid", apart(&surveyed, &lean), "mm");
    // Upright, the sheet is 1.5 mm thick everywhere, so its volume does not depend on the shape of the waves.
    stage.proof("Volume of one panel", volume, "mm³", width * SHEET * DEPTH);
    Ok(())
}

/// One wave of the roof: the area between the section curve and the same curve higher up, pushed from back to front.
fn corrugated(shapes: &mut Shapes, section: &Spline) -> Result<Body> {
    let (start, end) = section.domain();
    let at_height = |lift: f64| {
        let mut flat = section.clone();
        flat.points = section.points.iter().map(|p| Vec3::new(p.x, p.z + lift, 0.0)).collect();
        Segment { curve: Curve::Spline(Arc::new(flat)), start, end }
    };
    let (low, high) = (at_height(0.0), at_height(SHEET));
    let outline = border([
        low.clone(),
        line(low.end_point(), high.end_point())?,
        high.reversed(),
        line(high.start_point(), low.start_point())?,
    ]);
    let back = Frame { origin: Vec3::Y * DEPTH, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &back, &[outline], DEPTH)
}

/// The largest distance between two surfaces at equal parameters, on a fine grid.
fn apart(one: &SplineSurface, other: &SplineSurface) -> f64 {
    let ((a, b), (c, d)) = (one.domain_u(), one.domain_v());
    let mut most: f64 = 0.0;
    for i in 0..=2000 {
        for j in 0..=2 {
            let (u, v) = (a + (b - a) * f64::from(i) / 2000.0, c + (d - c) * f64::from(j) / 2.0);
            most = most.max((one.point(u, v) - other.point(u, v)).length());
        }
    }
    most
}
