// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Views with hidden lines against OpenCascade and formulas: the cases `drawings_lines` of `kernel/cases/judged`.
//!
//! `judged.rs` asks for CARGO_MANIFEST_DIR, which Rattle gives only to a crate whose own folder names it.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../feature/tests/judged_sections/parts.rs"]
#[allow(dead_code)]
mod parts;
mod scene;

use drawing::hidden_lines;
use judged::compare;

#[test]
fn lines() {
    compare("drawings_lines", |case| {
        let (shapes, bodies) = scene::bodies(case)?;
        let found = hidden_lines(&shapes, &bodies.iter().collect::<Vec<_>>(), &scene::view(case))?;
        Ok::<_, num::Error>(scene::measured(&found))
    });
}

#[test]
fn inside() {
    compare("drawings_inside", |case| {
        let (shapes, bodies) = scene::bodies(case)?;
        let found = hidden_lines(&shapes, &bodies.iter().collect::<Vec<_>>(), &scene::view(case))?;
        Ok::<_, num::Error>(scene::measured(&found))
    });
}
