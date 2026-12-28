// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Builds a design, writes its files and says what a reader has to know.

use crate::Design;
use crate::drawer::{Drawer, write};
use cad::outside::Kept;
use cad::{BRepBody, Component, Result, Settings};
use fusion::{App, Written};
use material::Library;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What is told about a build.
#[derive(Debug, Default)]
pub struct Page {
    /// Its lines.
    pub text: String,
    /// Whether the files are written and nothing is missing.
    pub good: bool,
}

impl Page {
    fn line(&mut self, line: impl Display) {
        self.text.push_str(&format!("{line}\n"));
    }

    /// A line for each of these, all with the same word before them.
    fn list(&mut self, title: &str, lines: &[String]) {
        for line in lines {
            self.line(format!("{title}: {line}"));
        }
    }
}

/// How a design is to be built.
#[derive(Debug)]
pub struct Order {
    /// What was chosen.
    pub settings: Settings,
    /// Where the files go.
    pub folder: PathBuf,
    /// Where the fonts are.
    pub fonts: Vec<PathBuf>,
}

/// Builds the design into the folder and tells what came out.
pub fn make(design: &Design, Order { settings, folder, fonts }: Order) -> Page {
    let mut page = Page::default();
    let library = match Library::plain() {
        Ok(library) => library,
        Err(error) => {
            page.line(format!("stop: {error}"));
            return page;
        }
    };
    let app = App::new(Rc::new(::design::Rattle)).with_library(library).with_fonts(fonts);
    app.open_files(Rc::new(Drawer::new(design, &folder)));
    let root = match Component::root_of(&app) {
        Ok(root) => root,
        Err(stop) => {
            page.line(format!("stop: {}", stop.last_line()));
            return page;
        }
    };
    let built = design.model.run(&root, &settings, &Kept(design.files)).and_then(|()| tell_bodies(&mut page, &root));
    if let Err(stop) = &built {
        page.line(format!("stop: {}", stop.last_line()));
        if let Some(place) = &stop.place {
            page.line(format!("      in {place}"));
        }
    }
    // Files of half a design would only mislead.
    let written = built.is_ok() && save(&mut page, &app, design.model.id, &folder);
    page.good = tell_report(&mut page, &app) && written;
    page
}

/// Each body with its size in millimetres, its volume and the number of its faces.
fn tell_bodies(page: &mut Page, root: &Component) -> Result<()> {
    let mut bodies = root.b_rep_bodies()?.items()?;
    for occurrence in root.all_occurrences()?.items()? {
        bodies.extend(occurrence.b_rep_bodies()?.items()?);
    }
    for body in bodies {
        page.line(line(&body)?);
    }
    Ok(())
}

fn line(body: &BRepBody) -> Result<String> {
    let around = body.bounding_box()?;
    let (low, high) = (around.min_point()?, around.max_point()?);
    let sides = [high.x()? - low.x()?, high.y()? - low.y()?, high.z()? - low.z()?].map(|side| side * 10.0);
    let (volume, faces) = (body.volume()?, body.faces()?.count()?);
    let size = format!("{:.2} x {:.2} x {:.2} mm", sides[0], sides[1], sides[2]);
    Ok(format!("{:<28} {size:<28} {volume:.3} cm³, {faces} faces", body.name()?))
}

/// Writes what is seen of the design. True when all files are there.
fn save(page: &mut Page, app: &App, name: &str, folder: &Path) -> bool {
    let Written { files, hidden, notes } = match app.written(name) {
        Ok(written) => written,
        Err(error) => {
            page.line(format!("stop: {error}"));
            return false;
        }
    };
    for (kind, content) in files {
        let path = folder.join(format!("{name}.{kind}"));
        if let Err(error) = write(&path, &content) {
            page.line(format!("stop: {} could not be written: {error}", path.display()));
            return false;
        }
        page.line(format!("{} ({} bytes)", path.display(), content.len()));
    }
    page.list("hidden", &hidden);
    page.list("not exact", &notes);
    true
}

/// Tells what the build has to say. True when nothing is missing or broken.
fn tell_report(page: &mut Page, app: &App) -> bool {
    let report = match app.report() {
        Ok(report) => report,
        Err(error) => {
            page.line(format!("stop: {error}"));
            return false;
        }
    };
    page.list("said", &report.said);
    page.list("missing", &report.missing);
    page.list("broken", &report.broken);
    page.list("refused", &report.refused);
    page.list("assumed", &report.assumed);
    report.missing.is_empty() && report.broken.is_empty()
}
