// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The rules of the catalog, and that every design still has the sizes that `made` holds.

use echoes_kernel::{examine, surface::Surface};
use examples::{Example, Kind, Operation, Values, examples, groups};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn operations() -> impl Iterator<Item = &'static Operation> {
    groups().iter().flat_map(|group| group.operations)
}

#[test]
fn every_design_is_described() {
    let mut ids = HashSet::new();
    for (group, operation, example) in examples() {
        let id = operation.id_of(example);
        assert!(ids.insert(id.clone()), "{id} is there twice");
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(group.file_of(operation, example));
        assert!(file.exists(), "{id}: {} is missing", file.display());
        let sentences = |text: &str| text.trim() == text && text.len() > 60 && text.ends_with('.');
        assert!(sentences(example.about) && sentences(example.look_at), "{id}: its texts are whole sentences");
        assert!(!example.name.is_empty() && !example.name.ends_with('.'), "{id}: its name is short");
        assert!(!example.variants.is_empty(), "{id} shows no variant");
        for variant in example.variants {
            assert!(operation.built.contains(variant), "{id}: the list of operations has no variant {variant:?}");
        }
        assert!((2..=5).contains(&example.settings.len()), "{id} has two to five settings");
        for setting in example.settings {
            let sound = match setting.kind {
                Kind::Number { default, low, high, step, .. } => {
                    low <= default && default <= high && low < high && step > 0.0
                }
                Kind::Count { default, low, high } => low <= default && default <= high && low < high,
                Kind::Switch { .. } => true,
                Kind::Choice { options } => options.len() > 1,
            };
            assert!(sound, "{id}: the limits of {}", setting.key);
        }
    }
}

#[test]
fn an_operation_with_designs_says_what_it_does_and_has_three() {
    for operation in operations().filter(|operation| !operation.examples.is_empty()) {
        assert!(operation.examples.len() >= 3, "{} has only {} designs", operation.id, operation.examples.len());
        assert!(operation.about.ends_with('.'), "{} does not say what it does", operation.id);
        assert!(!operation.built.is_empty(), "{} is not built", operation.id);
    }
}

#[test]
#[ignore = "until every operation has its designs"]
fn every_operation_that_is_built_has_designs() {
    let without = operations().filter(|operation| !operation.built.is_empty() && operation.examples.is_empty());
    let without: Vec<_> = without.map(|operation| operation.id).collect();
    assert!(without.is_empty(), "no designs yet: {without:?}");
}

/// The lines of `made` about the parts of one design: its name, and what `make` wrote about it.
fn kept(operation: &Operation, id: &str) -> Vec<(String, String)> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("made").join(format!("{}.txt", operation.id));
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let lines = text.lines().filter_map(|line| {
        let mut parts = line.strip_prefix("OK")?.trim().split(" | ");
        let (name, part, sizes) = (parts.next()?, parts.next()?, parts.next()?);
        (name == id).then(|| (part.to_string(), sizes.to_string()))
    });
    lines.collect()
}

/// What is different between one design and the sizes that were kept of it: a line for each part.
fn differences(operation: &Operation, example: &Example) -> Vec<String> {
    let id = operation.id_of(example);
    let stage = match example.make(&Values::new(example.settings)) {
        Ok(stage) => stage,
        Err(error) => return vec![format!("{id}: {}", error.text)],
    };
    let (kept, mut lines) = (kept(operation, &id), Vec::new());
    if kept.len() != stage.parts().len() {
        lines.push(format!("{id}: {} parts, kept {}", stage.parts().len(), kept.len()));
    }
    for (part, (name, sizes)) in stage.parts().iter().zip(&kept) {
        let (topology, measure) = examine(&stage.shapes, &part.body).unwrap();
        let measure = measure.unwrap();
        let words: Vec<&str> = sizes.split(", ").collect();
        let number = |place: usize| words[place].split(' ').next().unwrap().parse::<f64>().unwrap();
        // The exact sizes come from the triangles and what they lack of the surface behind them. That is right to about
        // the eighth digit on a thin rod, and which triangles there are can change with the last digit of a corner.
        let near = |a: f64, b: f64| (a - b).abs() <= 2e-6 + a.abs() * 1e-7;
        let counts = format!("{} faces, {} edges", topology.faces.len(), topology.edges.len());
        let mut same = near(measure.volume, number(1)) && near(measure.area, number(2)) && sizes.ends_with(&counts);
        // `made` was written by the program that Rattle built. A lattice, a net with fewer triangles and a net read from a
        // coarse file have many places where two triangles are equally good; the last digit chooses, and that is not the
        // same in a program of another compiler. Such a net may differ by the few triangles that were chosen.
        let flat = topology
            .faces
            .iter()
            .filter(|face| matches!(stage.shapes.surfaces[face.surface as usize], Surface::Plane { .. }))
            .count();
        if flat >= 400 && flat * 10 >= topology.faces.len() * 9 {
            let about = |a: f64, b: f64, part: f64| (a - b).abs() <= part * b.abs();
            let (faces, edges) = (topology.faces.len() as f64, topology.edges.len() as f64);
            let end = words.len();
            same |= about(measure.volume, number(1), 0.005)
                && about(measure.area, number(2), 0.005)
                && about(faces, number(end - 2), 0.02)
                && about(edges, number(end - 1), 0.02);
        }
        if &part.name != name || !same {
            let ours = format!("{:.6} mm3, {:.6} mm2, {counts}", measure.volume, measure.area);
            lines.push(format!("{id} | {} | {ours} | kept {name}, {sizes}", part.name));
        }
    }
    lines
}

#[test]
#[ignore = "takes minutes: it makes every design; `make` does more"]
fn every_design_has_the_sizes_that_were_kept() {
    let all: Vec<_> = examples().map(|(_, operation, example)| (operation, example)).collect();
    let (next, found) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((operation, example)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let lines = differences(operation, example);
                    found.lock().unwrap().extend(lines);
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap();
    found.sort();
    assert!(found.is_empty(), "{} parts are not as they were kept:\n{}", found.len(), found.join("\n"));
}
