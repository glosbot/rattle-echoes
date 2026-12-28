// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! `icefinder_v0`: the whole pendant.

use crate::base::Base;
use crate::changes::{Change, Overlap, apply, without_xiao_bed};
use crate::flat::Span;
use crate::looks::{Look, paint, paint_clear};
use crate::mocks::Mock;
use crate::one_board::{self, OneBoard};
use crate::parameters::{Build, PlanNumbers, refuse_changed_results, schema};
use crate::parts::{add_bodies, add_body, new_component};
use crate::solids::{Bench, volume};
use crate::step_import;
use crate::two_boards::{self, TwoBoards};
use cad::*;

/// The design for the lists of the framework.
pub const ICEFINDER_V0: Model = Model { id: "icefinder_v0", schema: Some(schema), build };

const LID: &str = "lid.step";
const SHELL: &str = "shell.step";
const FACE: &str = "face.step";
/// The other bolt of the drawer's latch.
const BOLT_B: &str = "bolt_b.step";
/// These carried the wired lights of the base. The board with the lights takes their place.
const WIRED_LIGHTS: [&str; 4] = ["led_sleeve.step", "centre_led_bridge.step", "seat_3.step", "seat_diffuser_3.step"];

fn build(root: &Component, settings: &Settings, outside: &dyn Outside) -> Result<()> {
    refuse_changed_results(settings)?;
    let (numbers, chosen) = (PlanNumbers::read(settings)?, Build::read(settings)?);
    let base = Base::read(outside)?;
    let one_board = OneBoard::plan(&numbers, &base)?;
    if chosen.contract03 && chosen.s01_deltas {
        return Err(Stop::value("contract03 and s01_deltas are exclusive"));
    }
    let two_boards = if chosen.contract03 { Some(TwoBoards::read(outside)?) } else { None };
    let plan = Plan { base, numbers, chosen, one_board, two_boards };
    let Plan { base, chosen, .. } = &plan;

    let app = Application::get(root.thing())?;
    let bench = Bench::new(root.thing());
    let assembly = new_component(root, "IceFinder_v0 assembly")?.component()?;

    let mut parts = Vec::new();
    let mut files = base.files()?;
    files.sort_by_key(|(file, _)| *file);
    for (file, known) in files {
        let is_wanted = file != BOLT_B || chosen.include_bolt_b;
        if is_wanted && !(chosen.contract03 && WIRED_LIGHTS.contains(&file)) {
            let body = step_import::part(&app, root, file, known, base.extra("base_volumes_mm3")?, outside)?;
            parts.push((file, known.text("body_name")?, body));
        }
    }

    let part = |wanted: &str| {
        let found = parts.iter().find(|(file, _, _)| *file == wanted);
        found.map(|(_, _, body)| body).ok_or_else(|| Stop::key(wanted))
    };
    if !chosen.face_text {
        without_lettering(&bench, part(FACE)?)?;
    }
    apply(&bench, part(LID)?, &plan.lid_changes()?, chosen.interference_tol_mm3)?;
    apply(&bench, part(SHELL)?, &plan.shell_changes()?, chosen.interference_tol_mm3)?;

    for (file, name, body) in &parts {
        let look = if *file == FACE { Look::blue_resin() } else { Look::black_petg() };
        let body = put(&assembly, body, name, &look)?;
        // The original keeps both in its record of the build.
        body.volume()?;
        body.faces()?.count()?;
    }

    let mocks = match chosen.include_mocks {
        true => Some(place_mocks(&bench, &assembly, &plan.mocks()?)?),
        false => None,
    };
    if let Some(two_boards) = &plan.two_boards {
        front(&bench, &assembly, two_boards, chosen.diffuser_t)?;
        if let Some(mocks) = &mocks {
            front_screws(&bench, mocks, two_boards)?;
        }
    }
    Ok(())
}

/// Takes the raised letters off the Face, 56 of them. Between the iceberg and the rim nothing else stands on its flat
/// front, so one ring goes away, down to that front.
fn without_lettering(bench: &Bench, face: &BRepBody) -> Result<()> {
    /// Around the letters, which stand between 19.82 and 26.71 from the axis.
    const RING: Span = [19.55, 27.50];
    /// From the front of the Face to above the highest letter.
    const HEIGHT: Span = [15.80, 16.60];
    /// The volume of the letters.
    const LETTERS: f64 = 88.0;
    /// So much more or less may go. Otherwise it is another Face.
    const OFF: f64 = 1.0;
    let before = volume(face)?;
    bench.cut(face, &bench.ring(RING, HEIGHT)?)?;
    let gone = before - volume(face)?;
    if (gone - LETTERS).abs() <= OFF {
        return Ok(());
    }
    Err(Stop::runtime(format!(
        "IceFinder_v0 Face lettering removal took {gone:.3} mm3, expected {LETTERS:.1} +/- {OFF:.1} (base Face changed?)"
    )))
}

/// All that is decided before anything is built.
struct Plan {
    base: Base,
    numbers: PlanNumbers,
    chosen: Build,
    /// It is always there, because its checks hold for every design.
    one_board: OneBoard,
    /// Only with `contract03`, and then it is the one that is built.
    two_boards: Option<TwoBoards>,
}

impl Plan {
    fn overlap(&self) -> Overlap {
        Overlap { margin: self.chosen.removal_margin, fuse: self.chosen.fuse_depth }
    }

    /// Without both arrangements only the bed of the old controller goes, and the rest stays as in the base.
    fn lid_changes(&self) -> Result<Vec<Change>> {
        let (base, overlap) = (&self.base, self.overlap());
        if let Some(two_boards) = &self.two_boards {
            return two_boards.lid_changes(base, overlap);
        }
        let mut changes = vec![without_xiao_bed(base, overlap.margin)?];
        if self.chosen.s01_deltas {
            changes.extend(self.one_board.lid_changes(base, self.numbers.tongue_upper_r_in, overlap)?);
        }
        Ok(changes)
    }

    fn shell_changes(&self) -> Result<Vec<Change>> {
        let (base, overlap) = (&self.base, self.overlap());
        match &self.two_boards {
            Some(two_boards) => two_boards.shell_changes(base, overlap),
            None if self.chosen.s01_deltas => self.one_board.shell_changes(base, &self.numbers, &self.chosen, overlap),
            None => Ok(Vec::new()),
        }
    }

    fn mocks(&self) -> Result<Vec<Mock>> {
        match &self.two_boards {
            Some(two_boards) => two_boards::mocks(two_boards, &self.base),
            None if self.chosen.s01_deltas => self.one_board.mocks(&self.base),
            None => one_board::mocks_of_base(&self.base),
        }
    }
}

/// Puts a printed part into a component of its own.
fn put(assembly: &Component, body: &BRepBody, name: &str, look: &Look) -> Result<BRepBody> {
    let own = new_component(assembly, name)?;
    let body = add_body(&own.component()?, body, name)?;
    paint(&body, look)?;
    Ok(body)
}

/// Puts all mocks into one component and gives it back.
fn place_mocks(bench: &Bench, assembly: &Component, mocks: &[Mock]) -> Result<Component> {
    let component = new_component(assembly, "MOCK (non-printed, never exported)")?.component()?;
    for mock in mocks {
        mock.build(bench, &component)?;
    }
    Ok(component)
}

/// The clear diffuser and the black mask on it.
fn front(bench: &Bench, assembly: &Component, plan: &TwoBoards, thickness: f64) -> Result<()> {
    const DIFFUSER: &str = "IF0 16 Diffuser";
    const MASK: &str = "IF0 15 Mask Plate";
    let own = new_component(assembly, DIFFUSER)?;
    let diffuser = two_boards::diffuser(bench, &own.component()?, plan, thickness)?;
    let diffuser = add_body(&own.component()?, &diffuser, DIFFUSER)?;
    paint_clear(&diffuser)?;

    let own = new_component(assembly, MASK)?;
    let mask = two_boards::mask(bench, &own.component()?, plan, thickness)?;
    let mask = add_body(&own.component()?, &mask, MASK)?;
    if !paint(&mask, &Look::black_petg())? {
        mask.name()?;
    }

    // The original looks both up by their names, first for its list of bodies and then for its list of files.
    for body in [&diffuser, &diffuser, &mask, &mask, &diffuser, &mask] {
        body.name()?;
    }
    Ok(())
}

fn front_screws(bench: &Bench, mocks: &Component, plan: &TwoBoards) -> Result<()> {
    let (names, bodies): (Vec<String>, Vec<BRepBody>) = two_boards::front_screws(bench, plan)?.into_iter().unzip();
    let bodies = add_bodies(mocks, &bodies, "Front support hardware review envelopes")?;
    for (name, body) in names.iter().zip(&bodies) {
        body.set_name(name)?;
        paint(body, &Look::front_brass())?;
    }
    Ok(())
}
