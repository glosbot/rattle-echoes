// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads the files that OpenCascade wrote (`step/pmi_CASE.step`) and compares what we find with what OpenCascade finds in
//! them (`cases/judges/ops/step_pmi.py`). Then writes what was read and reads it again: nothing may change.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "step_pmi_numbers/mod.rs"]
mod numbers;

use io::step::Pmi;
use io::step::pmi::Limits;
use io::step::{read, write_with};
use judged::{Case, Ours};

fn file(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/step/pmi_{name}.step", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn offset(case: &Case) -> [f64; 3] {
    if case.name == "far_away" { case.three("offset") } else { [0.0; 3] }
}

/// What OpenCascade writes but does not read back: the parameters of the case say it.
fn check_what_only_we_read(case: &Case, step: &io::step::Step) {
    let dimensions = &step.extra.pmi.dimensions;
    let digits = |name: &str| {
        let [a, b] = case.two(name);
        Some((a as u8, b as u8))
    };
    match case.name.as_str() {
        "digits" => {
            assert_eq!(dimensions[0].digits, digits("one"));
            assert_eq!(dimensions[1].digits, digits("two"));
        }
        "several_modifiers" => assert_eq!(dimensions[0].digits, digits("digits")),
        "least_and_largest" => {
            assert_eq!(dimensions[0].limits, Limits::Least);
            assert_eq!(dimensions[1].limits, Limits::Most);
        }
        "largest_value" => assert_eq!(step.extra.pmi.tolerances[0].most, Some(case.number("most"))),
        _ => {}
    }
}

/// All that does not name faces and edges.
fn without_spots(pmi: &Pmi) -> Pmi {
    let mut pmi = pmi.clone();
    for datum in &mut pmi.datums {
        datum.on.clear();
        datum.targets.iter_mut().for_each(|target| target.on.clear());
    }
    pmi.dimensions.iter_mut().for_each(|dimension| (dimension.from, dimension.to) = (Vec::new(), Vec::new()));
    pmi.tolerances.iter_mut().for_each(|tolerance| tolerance.on.clear());
    pmi.notes.iter_mut().for_each(|note| note.on.clear());
    pmi
}

#[test]
fn step_pmi() {
    judged::compare("step_pmi", |case| {
        let step = read(&file(&case.name))?;
        check_what_only_we_read(case, &step);
        let found = numbers::numbers(&step, offset(case));
        // Written by us and read again it is the same
        let again = read(&write_with(&step.model, &step.header, &step.extra)?)?;
        assert_eq!(numbers::numbers(&again, offset(case)), found, "{}: written and read again", case.name);
        assert_eq!(without_spots(&again.extra.pmi), without_spots(&step.extra.pmi), "{}", case.name);
        // The faces and edges may have other numbers after the first writing, but not after the second
        let third = read(&write_with(&again.model, &again.header, &again.extra)?)?;
        assert_eq!(third.extra.pmi, again.extra.pmi, "{}: written and read twice", case.name);
        assert!(again.left_out.is_empty(), "{}: {:?}", case.name, again.left_out);
        // For `check_ours.py`, which lets OpenCascade read what we have written
        if let Ok(folder) = std::env::var("PMI_WRITTEN") {
            let path = format!("{folder}/{}.step", case.name);
            std::fs::write(&path, write_with(&step.model, &step.header, &step.extra)?).expect("the folder is there");
        }
        Ok::<_, num::Error>(Ours { values: found.into_iter().map(|(n, x)| (n, vec![x])).collect(), ..Ours::default() })
    });
}
