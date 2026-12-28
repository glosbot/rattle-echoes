// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Building a design into an empty document, and its files.

use cad::outside::Kept;
use cad::{Component, Model, Outside, Result, Settings, Stop};
use design::Report;
use fusion::{App, Written};
use io::json::Json;
use material::Library;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A design that was built, in a document of its own.
pub struct Made {
    /// The component of the document. All bodies and all other components are in it.
    pub root: Component,
    app: App,
    name: &'static str,
}

/// Builds a design with these settings and its defaults for all others. The materials are those that come with the crate
/// `material`.
///
/// An error of the design ends it, and so does anything that the design asked for and that was not done, even if the design
/// went on without it.
///
/// ```
/// # use echoes::*;
/// # fn build(_: &Component, _: &Settings, _: &dyn Outside) -> Result<()> { Ok(()) }
/// # const NOTHING: Model = Model { id: "nothing", schema: None, build };
/// let made = make(&NOTHING, &[("width", 80.0.json())])?;
/// assert_eq!(made.root.b_rep_bodies()?.count()?, 0);
/// # Ok::<(), Stop>(())
/// ```
pub fn make(design: &Model, settings: &[(&str, Json)]) -> Result<Made> {
    make_with(design, settings, &Kept::NOTHING)
}

/// The same for a design that reads files beside it or asks for the time.
pub fn make_with(design: &Model, settings: &[(&str, Json)], outside: &dyn Outside) -> Result<Made> {
    let library = Library::plain().map_err(|error| Stop::runtime(error.to_string()))?;
    let app = App::new(Rc::new(design::Rattle)).with_library(library);
    let root = Component::root_of(&app)?;
    let settings = settings.iter().map(|(key, value)| (key.to_string(), value.clone())).collect();
    design.run(&root, &Settings::new(settings), outside)?;
    let made = Made { root, app, name: design.id };
    complete(&made.report()?)?;
    Ok(made)
}

/// Refuses a build in which something is missing or broken, whatever the design made of it.
fn complete(report: &Report) -> Result<()> {
    match report.missing.iter().chain(&report.broken).next() {
        Some(text) => Err(Stop::runtime(text.clone())),
        None => Ok(()),
    }
}

impl Made {
    /// What a reader has to know: what the design said, what was refused on the way, and which rules nobody has compared
    /// with Fusion. Nothing is missing or broken in it.
    pub fn report(&self) -> Result<Report> {
        self.app.report().map_err(Stop::from)
    }

    /// The files, `step`, `stl`, `3mf` and `glb`, with the names of the bodies that are switched off and what is not exact.
    pub fn files(&self) -> Result<Written> {
        self.app.written(self.name).map_err(Stop::from)
    }

    /// Writes the files into a folder that is there, named after the design, and tells where they are.
    pub fn save(&self, folder: impl AsRef<Path>) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        for (kind, content) in self.files()?.files {
            let path = folder.as_ref().join(format!("{}.{kind}", self.name));
            std::fs::write(&path, content).map_err(|error| Stop::runtime(format!("{}: {error}", path.display())))?;
            paths.push(path);
        }
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_design_passed_over_is_not_passed_over_here() {
        let some = || vec!["a step".to_string()];
        let end = |report: Report| complete(&report).map_err(|stop| stop.last_line());
        assert_eq!(end(Report { refused: some(), assumed: some(), said: some(), ..Report::default() }), Ok(()));
        let stop = Err("RuntimeError: a step".to_string());
        assert_eq!(end(Report { missing: some(), ..Report::default() }), stop);
        assert_eq!(end(Report { broken: some(), ..Report::default() }), stop);
    }
}
