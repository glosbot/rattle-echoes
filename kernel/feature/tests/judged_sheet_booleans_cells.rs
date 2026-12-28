// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Every cell between bodies, and some of them picked, against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod sheet_booleans;

use body::partition::{Choice, divide, select, together};
use body::{Body, Shapes, measure, topology};
use feature::{End, cone, sphere};
use judged::{Case, Ours};
use num::{Result, Vec3};
use sheet_booleans::{block, pin, vec};
use std::collections::{BTreeMap, BTreeSet};

fn shape(shapes: &mut Shapes, kind: &str, v: &[f64]) -> Result<Body> {
    let end = |centre: Vec3, radius: f64| End { centre, radius };
    Ok(match kind {
        "block" => block(shapes, &v[..3], &v[3..])?,
        "ball" => sphere(shapes, vec(&v[1..]), v[0])?,
        "pin" => pin(shapes, v[0], v[1], &v[2..5], vec(&v[5..]))?,
        "cone" => {
            let (at, way) = (vec(&v[3..]), vec(&v[6..]).unit().expect("a direction"));
            cone(shapes, end(at, v[0]), end(at + way * v[2], v[1]))?
        }
        other => panic!("no body {other}"),
    })
}

fn inputs(shapes: &mut Shapes, case: &Case) -> Result<Vec<Body>> {
    (0..case.number("n") as usize)
        .map(|i| shape(shapes, case.word(&format!("k{i}")), &case.list(&format!("b{i}"))))
        .collect()
}

/// Choices `take-avoid` with the numbers of the bodies, several with commas.
fn choices(word: &str) -> Vec<Choice> {
    let numbers = |text: &str| text.chars().map(|c| c.to_digit(10).expect("a number of a body")).collect();
    word.split(',')
        .map(|choice| {
            let (take, avoid) = choice.split_once('-').expect("take-avoid");
            Choice { take: numbers(take), avoid: numbers(avoid) }
        })
        .collect()
}

fn base(case: &Case) -> Vec3 {
    match case.name.as_str() {
        "cells_far_away" | "materials_far_away" | "materials_pins_and_ball" => vec(&case.list("base")),
        _ => Vec3::ZERO,
    }
}

fn numbered(values: Vec<(String, f64)>) -> Ours {
    Ours { values: values.into_iter().map(|(name, x)| (name, vec![x])).collect(), ..Ours::default() }
}

/// The numbers of all cells: see `table` in `ops/sheet-booleans-cells.py`.
fn cells(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let bodies = inputs(&mut shapes, case)?;
    let parts = divide(&mut shapes, &bodies.iter().collect::<Vec<_>>())?;
    assert!(parts.sheets.is_empty(), "{}: solids give no surface parts", case.name);
    let mut found = Vec::new();
    for part in &parts.solids {
        topology(&shapes, &part.body)?;
        let size = measure(&shapes, &part.body)?;
        let name: String = part.from.iter().map(u32::to_string).collect();
        found.push((name, size.volume, size.area, size.centre));
    }
    let mut values = vec![("cells".to_string(), found.len() as f64)];
    for (name, mut all) in [
        ("volume", found.iter().map(|f| f.1).collect::<Vec<_>>()),
        ("area", found.iter().map(|f| f.2).collect::<Vec<_>>()),
    ] {
        all.sort_by(f64::total_cmp);
        values.extend(all.into_iter().enumerate().map(|(i, x)| (format!("{name}{}", i + 1), x)));
    }
    let names: BTreeSet<&String> = found.iter().map(|f| &f.0).collect();
    for name in names {
        let (mut volume, mut moment) = (0.0, Vec3::ZERO);
        for cell in found.iter().filter(|f| f.0 == *name) {
            volume += cell.1;
            moment = moment + cell.3 * cell.1;
        }
        let centre = moment / volume - base(case);
        values.push((format!("in_{name}"), volume));
        values.extend([("x", centre.x), ("y", centre.y), ("z", centre.z)].map(|(a, x)| (format!("{a}_{name}"), x)));
    }
    Ok(numbered(values))
}

fn picked(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let bodies = inputs(&mut shapes, case)?;
    let made = select(&shapes, &bodies.iter().collect::<Vec<_>>(), &[choices(case.word("choices"))])?;
    let body = together(&made);
    let mut all = ours::body(&shapes, &body)?;
    if case.name.contains("cone_tip") {
        // Around the tip of a cone the facets run to the exact moments slowly, so two more divisions than usual
        let finer = Body { mesh: ours::divided(&shapes, &ours::divided(&shapes, &body.mesh)), solid: true };
        let better = ours::moments(&shapes, &finer, &topology(&shapes, &body)?)?;
        all.values.iter_mut().filter(|value| value.0 == "inertia").for_each(|value| value.1 = better.clone());
    }
    if case.name != "pick_xor" {
        return Ok(all);
    }
    let size = measure(&shapes, &body)?;
    let pieces = all.counts.iter().find(|c| c.0 == "bodies").map_or(0, |c| c.1);
    let named = [("volume", size.volume), ("area", size.area), ("pieces", pieces as f64)];
    let named = named.into_iter().chain([("x", size.centre.x), ("y", size.centre.y), ("z", size.centre.z)]);
    Ok(numbered(named.map(|(name, x)| (name.to_string(), x)).collect()))
}

/// The three corners of a triangle to the last bit, in one order.
fn corners(body: &Body, t: u32) -> [[u64; 3]; 3] {
    let mut all = body.mesh.triangles[t as usize].map(|i| {
        let p = body.mesh.points[i as usize];
        [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]
    });
    all.sort();
    all
}

/// The area of the triangles of one body that the other has too: the wall between them, in facets.
fn shared(one: &Body, other: &Body) -> f64 {
    let theirs: BTreeSet<_> = (0..other.mesh.triangles.len() as u32).map(|t| corners(other, t)).collect();
    let own = (0..one.mesh.triangles.len() as u32).filter(|&t| theirs.contains(&corners(one, t)));
    own.map(|t| {
        let [a, b, c] = one.mesh.triangles[t as usize].map(|i| one.mesh.points[i as usize]);
        (b - a).cross(c - a).length() / 2.0
    })
    .sum()
}

fn materials(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let bodies = inputs(&mut shapes, case)?;
    let bodies: Vec<&Body> = bodies.iter().collect();
    let count = case.number("materials") as usize;
    let lists: Vec<Vec<Choice>> = (0..count).map(|i| choices(case.word(&format!("m{i}")))).collect();
    let made = select(&shapes, &bodies, &lists)?;
    assert_eq!(made.len(), count, "{}: one body for each material", case.name);
    let mut values = BTreeMap::new();
    for (i, body) in made.iter().enumerate() {
        let all = ours::body(&shapes, body)?;
        let size = measure(&shapes, body)?;
        let pieces = all.counts.iter().find(|c| c.0 == "bodies").map_or(0, |c| c.1);
        let centre = size.centre - base(case);
        let named = [("volume", size.volume), ("area", size.area), ("pieces", pieces as f64)];
        let named = named.into_iter().chain([("x", centre.x), ("y", centre.y), ("z", centre.z)]);
        values.extend(named.map(|(name, x)| (format!("{name}{}", i + 1), x)));
    }
    let outside = |lists: Vec<Vec<Choice>>| -> Result<f64> {
        let all = select(&shapes, &bodies, &[lists.concat()])?;
        Ok(measure(&shapes, &together(&all))?.area)
    };
    for i in 0..count {
        for j in i + 1..count {
            // The wall is what the two have more than both together. Their common triangles have to cover it.
            let both = outside(vec![lists[i].clone(), lists[j].clone()])?;
            let areas = measure(&shapes, &made[i])?.area + measure(&shapes, &made[j])?.area;
            let wall = (areas - both) / 2.0;
            let facets = shared(&made[i], &made[j]);
            assert!((facets - shared(&made[j], &made[i])).abs() <= 1e-9 * wall.max(1.0), "{}: walls", case.name);
            assert!((facets - wall).abs() <= 0.02 * wall + 1e-6, "{}: {facets} of a wall of {wall}", case.name);
            values.insert(format!("wall{}{}", i + 1, j + 1), wall);
        }
    }
    values.insert("outside".into(), outside(lists.clone())?);
    Ok(numbered(values.into_iter().collect()))
}

#[test]
fn every_cell() {
    judged::compare("sheet-booleans-cells", |case| match case.name.split('_').next() {
        Some("cells") => cells(case),
        Some("pick") => picked(case),
        _ => materials(case),
    });
}
