// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a STEP file holds beside its bodies, beside what OpenCascade reads in the same file.
//!
//! The cases come from `cases/judges/ops/step_extra.py`. The files `step/theirs_*.step` are written by OpenCascade, the
//! files `step/ours_*.step` by this kernel: `WRITE_STEP=/path/of/tests/step` writes those anew, otherwise the test
//! checks that the kernel still writes the same bytes, so that what OpenCascade has read is what we write today.

#[path = "../../cases/judged.rs"]
mod judged;
mod step_extra;

use io::step::{Header, Shape, Step, Thing, Value, read, write_with};
use judged::{Case, Ours};
use num::Error;
use std::collections::BTreeSet;

fn path(name: &str) -> String {
    format!("{}/tests/step/{name}.step", env!("CARGO_MANIFEST_DIR"))
}

fn written(name: &str) -> Vec<u8> {
    let (model, extra) = step_extra::scene(name);
    let header = Header { name: format!("{name}.step"), system: "rattle".into(), ..Header::default() };
    write_with(&model, &header, &extra).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The things with faces among some spots. Curves are one shape or many in OpenCascade, as a file has them.
fn counted(spots: &[io::step::Spot]) -> usize {
    let faced = |spot: &&io::step::Spot| matches!(spot.thing, Thing::Product | Thing::Body(_) | Thing::Face(..));
    spots.iter().filter(faced).collect::<BTreeSet<_>>().len()
}

fn letters(text: &str) -> u64 {
    text.chars().map(|c| u64::from(u32::from(c))).sum()
}

/// The numbers of the cases, from what we have read.
fn measured(step: &Step) -> Vec<(&'static str, f64)> {
    let extra = &step.extra;
    let used: Vec<_> = extra.layers.iter().filter(|layer| !layer.on.is_empty()).collect();
    let made: Vec<f64> = extra.materials.iter().flat_map(|m| m.on.iter().filter_map(|_| m.density)).collect();
    let (mut volumes, mut areas, mut centres) = (0.0, 0.0, 0.0);
    for property in &extra.properties {
        // Those by which a file is checked; OpenCascade reads no others
        match (&property.value, property.name.as_str()) {
            (Value::Volume(v), "volume measure") => volumes += v,
            (Value::Area(a), "surface area measure") => areas += a,
            (Value::Place(p), "centre point") => centres += p.x + 10.0 * p.y + 100.0 * p.z,
            _ => {}
        }
    }
    let (mut length, mut points, mut point_sum, mut colored) = (0.0, 0, 0.0, 0.0);
    for single in &extra.singles {
        match &single.shape {
            Shape::Point(p) => {
                points += 1;
                point_sum += p.x + 10.0 * p.y + 100.0 * p.z;
            }
            Shape::Curve(pieces) => {
                let long: f64 = pieces.iter().map(geom::Segment::length).sum();
                length += long;
                if let Some(color) = &single.color {
                    let [r, g, b] = color.rgb;
                    colored += long * (r + 2.0 * g + 4.0 * b);
                }
            }
        }
    }
    // As the layers: a hidden curve or point has no faces
    let hidden = counted(&extra.hidden);
    let mut names = 0;
    for product in &step.model.products {
        names += letters(&product.name);
        // OpenCascade gives a place without a name its number
        names += product.parts.iter().map(|part| letters(&part.name)).sum::<u64>();
        for body in &product.bodies {
            names += body.faces.iter().map(|face| letters(&face.name)).sum::<u64>();
        }
    }
    names += used.iter().map(|layer| letters(&layer.name)).sum::<u64>();
    vec![
        ("layers", used.len() as f64),
        ("on_layers", used.iter().map(|layer| counted(&layer.on)).sum::<usize>() as f64),
        ("hidden", hidden as f64),
        ("materials", made.len() as f64),
        ("density", made.iter().sum()),
        ("volumes", volumes),
        ("areas", areas),
        ("centres", centres),
        ("length", length),
        ("points", f64::from(points)),
        ("point_sum", point_sum),
        ("colored", colored),
        ("names", names as f64),
    ]
}

fn ours(case: &Case) -> Result<Ours, Error> {
    let file = case.word("file");
    let data = std::fs::read(path(file)).unwrap_or_else(|error| panic!("{file}: {error}"));
    let step = read(&data)?;
    assert!(step.repairs.is_empty() && step.left_out.is_empty(), "{file}: {:?} {:?}", step.repairs, step.left_out);
    Ok(Ours::numbers(&measured(&step)))
}

#[test]
fn step_extra() {
    judged::compare("step_extra", ours);
}

#[test]
fn writes_the_files_that_were_judged() {
    let anew = std::env::var("WRITE_STEP").ok().filter(|folder| !folder.is_empty());
    for name in step_extra::OURS {
        let data = written(name);
        match &anew {
            Some(folder) => std::fs::write(format!("{folder}/{name}.step"), &data).unwrap(),
            None => {
                let kept = std::fs::read(path(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
                assert!(kept == data, "{name}: the file is not what the kernel writes now");
            }
        }
    }
}

/// What is read from a file that was written, and written again, is read the same.
#[test]
fn reads_what_it_writes() {
    for name in step_extra::OURS {
        let (model, extra) = step_extra::scene(name);
        let first = read(&written(name)).unwrap();
        assert!(
            first.repairs.is_empty() && first.left_out.is_empty(),
            "{name}: {:?} {:?}",
            first.repairs,
            first.left_out
        );
        assert_eq!(model.products.len(), first.model.products.len(), "{name}");
        let again = write_with(&first.model, &first.header, &first.extra).unwrap();
        let again = read(&again).unwrap();
        assert_eq!(first.extra, again.extra, "{name}");
        // And it is what was put in
        assert_eq!(extra.layers.len(), first.extra.layers.len(), "{name}");
        assert_eq!(extra.singles.len(), first.extra.singles.len(), "{name}");
        assert_eq!(extra.documents, first.extra.documents, "{name}");
        assert_eq!(extra.materials, first.extra.materials, "{name}");
        let by_value = |all: &[io::step::Property]| {
            let mut texts: Vec<String> = all.iter().map(|p| format!("{p:?}")).collect();
            texts.sort();
            texts
        };
        assert_eq!(by_value(&extra.properties), by_value(&first.extra.properties), "{name}");
        assert_eq!(
            extra.hidden.iter().collect::<BTreeSet<_>>(),
            first.extra.hidden.iter().collect::<BTreeSet<_>>(),
            "{name}"
        );
        for (mine, theirs) in extra.layers.iter().zip(&first.extra.layers) {
            assert_eq!((&mine.name, &mine.about, &mine.on), (&theirs.name, &theirs.about, &theirs.on), "{name}");
        }
    }
}
