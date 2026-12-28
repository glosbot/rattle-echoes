// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What `ExportManager.execute` writes: the bodies of a design as a STEP, STL or 3MF file. `App::written` gives a whole
//! document. The same design gives the same bytes: the file names neither the time nor the computer.

use crate::loft::assume;
use crate::{
    App, BRepBody, Base, C3MFExportOptions, Component, DistanceUnits, ExportManager, ExportOptions, Item, Object,
    Occurrence, Result, STEPExportOptions, STLExportOptions,
};
use ::body::exact::Color;
use ::material::Look as Entry;
use design::{BodyId, By, ComponentId, OccurrenceId, Session, Thing, Unit, Wearer};
use io::step::{self, Header, Made};
use io::{Assembly, Look, Part, Scene, Use, glb, stl, threemf};
use num::{Error, Fault, Matrix};
use std::rc::Rc;

/// What the files say about the program that wrote them.
const PROGRAM: &str = "Rattle CAD";
/// How far the triangles of our bodies lie beside the true shape at most, in centimetres. All that Fusion's settings call
/// high, medium and low is coarser.
const DEVIATION: f64 = 0.0002;

impl ExportManager {
    /// True when the file was written; an error says why it was not. A name without the ending of its format gets it.
    pub fn execute(&self, export_options: &ExportOptions) -> Result<bool> {
        let path = export_options.filename()?;
        if path.is_empty() {
            return Err(Error::refused("an export needs the name of its file"));
        }
        let endings: &[&str] = if STLExportOptions::cast(export_options).is_some() {
            &[".stl"]
        } else if STEPExportOptions::cast(export_options).is_some() {
            &[".step", ".stp"]
        } else if C3MFExportOptions::cast(export_options).is_some() {
            &[".3mf"]
        } else {
            let error = self.missing(&format!("exporting with {}", export_options.object_type()?), "io");
            self.app()?.not_made(&path, &error);
            return Err(error);
        };
        let path = with_ending(path, endings);
        let written = self.write(export_options, endings[0], &path);
        if let Err(error) = &written {
            self.app()?.not_made(&path, error);
        }
        written.map(|()| true)
    }

    fn write(&self, export_options: &ExportOptions, ending: &str, path: &str) -> Result<()> {
        let app = self.app()?;
        let unit = match STLExportOptions::cast(export_options) {
            Some(options) => options.checked_unit()?,
            None => Unit::MM,
        };
        let files = app.files()?;
        let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
        let wanted = Wanted::by(self, export_options.geometry()?)?;
        let (bytes, notes) = app.read(|session| {
            let mut writer = Writer::new(app, session);
            let bytes = match ending {
                ".step" => writer.step(name, &wanted)?,
                ".stl" => stl::write_in(&writer.scene(name, &wanted)?, unit.name, unit.size)?,
                _ => threemf::write(&writer.scene(name, &wanted)?, &[])?,
            };
            Ok((bytes, writer.notes))
        })?;
        app.change(|session| {
            if session.path_matrix(&wanted.through)? != Matrix::IDENTITY {
                assume(session, "what is exported through an occurrence stands in the file as in the design");
            }
            if wanted.has_hidden(session)? {
                assume(session, "a file that is exported has the hidden bodies too");
            }
            for note in notes {
                let text = format!("in the exported file {name}: {note}");
                session.report.note(&Error { fault: Fault::Missing, text, case: None });
            }
            Ok(())
        })?;
        let written = files.write(path, &bytes);
        written.map_err(|error| Error::refused(format!("{path} could not be written: {error}")))
    }
}

/// The path of a file with the first of these endings, unless it has one of them.
pub(crate) fn with_ending(mut path: String, endings: &[&str]) -> String {
    if !endings.iter().any(|ending| path.to_lowercase().ends_with(ending)) {
        path.push_str(endings[0]);
    }
    path
}

impl STLExportOptions {
    /// Stops before a file that is another than the model asked for, and gives the unit of the file.
    ///
    /// Without a unit from the model that is the millimetre, whatever unit the document has. Fusion's definitions say
    /// that it is the one of the document, but its files say otherwise: those from documents in inches and
    /// from one that a program had set to millimetres are all in millimetres.
    fn checked_unit(&self) -> Result<Unit> {
        let missing = |what: &str| Err(self.missing(what, "io"));
        if !self.is_binary_format()? {
            return missing("exporting an STL file as text");
        }
        if self.field::<Option<f64>>("maximumEdgeLength")?.is_some() {
            return missing("exporting triangles with a longest edge");
        }
        if self.field::<Option<f64>>("surfaceDeviation")?.is_some_and(|deviation| deviation < DEVIATION) {
            return missing("exporting triangles that lie closer to the shape than 0.002 mm");
        }
        let Some(unit) = self.field::<Option<DistanceUnits>>("unitType")? else {
            self.app()?.change(|session| {
                let unit = session.length_unit;
                if !["mm", "in"].contains(&unit.name) {
                    let what = "an STL file without a unit is in millimetres, although the document is in";
                    session.report.assume(format!("{what} {}", unit.name));
                }
                Ok(())
            })?;
            return Ok(Unit::MM);
        };
        let name = match unit {
            DistanceUnits::MillimeterDistanceUnits => return Ok(Unit::MM),
            DistanceUnits::CentimeterDistanceUnits => "cm",
            DistanceUnits::MeterDistanceUnits => "m",
            DistanceUnits::InchDistanceUnits => "in",
            DistanceUnits::FootDistanceUnits => "ft",
            _ => return missing("exporting an STL file in this unit"),
        };
        self.app()?.change(|session| {
            session.report.assume(format!("an STL file with the unit {name} has all lengths in it"));
            Ok(())
        })?;
        Unit::named(name)
    }
}

/// What a model asks to export, with the occurrences through which it is seen: with some, it stands in the file as in the
/// component in which they begin, and otherwise in its own coordinates.
struct Wanted {
    what: What,
    through: Vec<OccurrenceId>,
}

enum What {
    Body(BodyId),
    /// All that stands in it, at any depth.
    Component(ComponentId),
    /// The same without what is switched off.
    Seen(ComponentId),
}

/// A body with the occurrences around it, from the outside to the inside.
type Standing = (BodyId, Vec<OccurrenceId>);

/// The bodies of a component and of all that stands in it, each seen through these occurrences and its own.
pub(crate) fn standing(session: &Session, component: ComponentId, through: &[OccurrenceId]) -> Result<Vec<Standing>> {
    let own = |id: ComponentId, path: Vec<OccurrenceId>| -> Result<Vec<Standing>> {
        Ok(session.component(id)?.bodies.iter().map(|body| (*body, path.clone())).collect())
    };
    let mut found = own(component, through.to_vec())?;
    for path in session.paths(component)? {
        if let Some(last) = path.last() {
            found.extend(own(session.occurrence(*last)?.component, [through, &path].concat())?);
        }
    }
    Ok(found)
}

/// Whether every switch of a body and of these occurrences around it is on.
pub(crate) fn is_seen(session: &Session, id: BodyId, around: &[OccurrenceId]) -> Result<bool> {
    let body = session.body(id)?;
    Ok(body.visible && session.component(body.component)?.folders.bodies && session.path_visible(around)?)
}

/// The id of the look that a body wears where it is seen through these occurrences.
pub(crate) fn worn(app: &App, id: BodyId, through: &[OccurrenceId]) -> Result<Rc<str>> {
    let body = BRepBody::of(&Base::new::<BRepBody>(app, Item::Body(id)).seen_through(through));
    Ok(body.appearance()?.look()?.id.clone())
}

impl Wanted {
    fn by(manager: &ExportManager, geometry: Option<Base>) -> Result<Wanted> {
        let Some(geometry) = geometry else {
            let root = manager.app()?.root()?.component_id()?;
            return Ok(Wanted { what: What::Component(root), through: Vec::new() });
        };
        if let Some(occurrence) = Occurrence::cast(&geometry) {
            let component = occurrence.component()?.component_id()?;
            return Ok(Wanted { what: What::Component(component), through: occurrence.path()? });
        }
        let through = geometry.through().to_vec();
        if let Some(component) = Component::cast(&geometry) {
            return Ok(Wanted { what: What::Component(component.component_id()?), through });
        }
        if let Some(body) = BRepBody::cast(&geometry) {
            return Ok(Wanted { what: What::Body(body.body_id()?), through });
        }
        Err(Error::argument(format!("a {} cannot be exported", geometry.object_type()?)))
    }

    fn bodies(&self, session: &Session) -> Result<Vec<Standing>> {
        match self.what {
            What::Body(id) => Ok(vec![(id, self.through.clone())]),
            What::Component(id) => standing(session, id, &self.through),
            What::Seen(id) => Ok(parted(session, id, &self.through)?.0),
        }
    }

    /// Whether a switch of a body, or of anything between it and what is exported, is off.
    fn has_hidden(&self, session: &Session) -> Result<bool> {
        for (id, through) in self.bodies(session)? {
            if !is_seen(session, id, &through[self.through.len()..])? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// The bodies of a component and of all that stands in it: those that are seen, and those that are switched off.
fn parted(session: &Session, id: ComponentId, through: &[OccurrenceId]) -> Result<(Vec<Standing>, Vec<Standing>)> {
    let (mut seen, mut hidden) = (Vec::new(), Vec::new());
    for (body, path) in standing(session, id, through)? {
        let list = if is_seen(session, body, &path[through.len()..])? { &mut seen } else { &mut hidden };
        list.push((body, path));
    }
    Ok((seen, hidden))
}

/// A whole document as files, for a program that hands it to a person.
#[derive(Clone, Debug)]
pub struct Written {
    /// `step`, `stl`, `3mf` and `glb`, each with its content.
    pub files: Vec<(&'static str, Vec<u8>)>,
    /// The names of the bodies that are switched off. They are in none of the files.
    pub hidden: Vec<String>,
    /// What is not exact in the STEP file, in sentences.
    pub notes: Vec<String>,
}

impl App {
    /// Writes everything that is seen of the document into one file of each kind, in millimetres. The STEP file has its
    /// components too. The files are given back and stand nowhere yet; `name` is the title in them.
    pub fn written(&self, name: &str) -> Result<Written> {
        self.read(|session| {
            let root = session.root();
            let wanted = Wanted { what: What::Seen(root), through: Vec::new() };
            let mut writer = Writer::new(self, session);
            let step = writer.step(name, &wanted)?;
            let scene = writer.scene(name, &wanted)?;
            let stl = stl::write(&scene)?;
            let files =
                vec![("step", step), ("stl", stl), ("3mf", threemf::write(&scene, &[])?), ("glb", glb::write(&scene)?)];
            let mut hidden = Vec::new();
            for (id, _) in parted(session, root, &[])?.1 {
                hidden.push(session.body(id)?.name.to_string());
            }
            Ok(Written { files, hidden, notes: writer.notes })
        })
    }
}

/// A component with all that stands in it, as a STEP file has it and `io::store` keeps it. Its items are the bodies of the
/// component, and then those of every occurrence in it, in the order of `Session::paths`.
pub fn assembly_of(session: &Session, component: ComponentId) -> Result<Assembly> {
    let mut components = vec![component];
    let mut tree = Assembly::new(&*session.component(component)?.name);
    // The uses around the one that comes next
    let mut around = vec![0];
    tree.items.extend(session.component(component)?.bodies.iter().map(|_| 0));
    for path in session.paths(component)? {
        let Some(id) = path.last() else {
            continue;
        };
        let (occurrence, number) = (session.occurrence(*id)?, tree.uses.len());
        let node = session.component(occurrence.component)?;
        let component = components.iter().position(|known| *known == occurrence.component).unwrap_or(components.len());
        if component == components.len() {
            components.push(occurrence.component);
            tree.components.push(node.name.clone());
        }
        around.truncate(path.len());
        let name = session.name(Thing::Occurrence(*id))?;
        tree.uses.push(Use { name, component, around: around.last().copied(), place: occurrence.place });
        around.push(number);
        tree.items.extend(node.bodies.iter().map(|_| number));
    }
    Ok(tree)
}

struct Writer<'a> {
    app: &'a App,
    session: &'a Session,
    /// With their ids in the library.
    looks: Vec<(String, Look)>,
    notes: Vec<String>,
}

impl<'a> Writer<'a> {
    fn new(app: &'a App, session: &'a Session) -> Writer<'a> {
        Writer { app, session, looks: Vec::new(), notes: Vec::new() }
    }

    /// The bodies with their looks, and their places.
    fn scene(&mut self, name: &'a str, wanted: &Wanted) -> Result<Scene<'a>> {
        let (mut parts, mut items) = (Vec::<(BodyId, Part)>::new(), Vec::new());
        for (id, through) in wanted.bodies(self.session)? {
            let part = self.part(id, &through)?;
            let same = |(other, known): &(BodyId, Part)| {
                *other == id && (known.look, &known.faces) == (part.look, &part.faces)
            };
            let number = parts.iter().position(same).unwrap_or(parts.len());
            let place = self.session.path_matrix(&through)?;
            items.push(io::Item { name: part.name, part: number, place: (place != Matrix::IDENTITY).then_some(place) });
            if number == parts.len() {
                parts.push((id, part));
            }
        }
        let parts = parts.into_iter().map(|(_, part)| part).collect();
        Ok(Scene { name, program: PROGRAM, shapes: &self.session.shapes, looks: self.all_looks(), parts, items })
    }

    /// As Fusion writes it: a product for each component, with its name, its bodies and the components in it.
    fn step(&mut self, name: &'a str, wanted: &Wanted) -> Result<Vec<u8>> {
        let scene = self.scene(name, wanted)?;
        if scene.items.is_empty() {
            return Err(Error::refused(format!("{name}: there is no body to export")));
        }
        let faces = vec![None; scene.parts.len()];
        let Made { model, notes } = step::assembly(&scene, &faces, &self.tree(wanted)?)?;
        self.notes.extend(notes);
        let header = Header { name: name.to_string(), system: PROGRAM.to_string(), ..Header::default() };
        Ok(step::write(&model, &header)?)
    }

    /// The components in what is exported.
    fn tree(&self, wanted: &Wanted) -> Result<Assembly> {
        let mut tree = match wanted.what {
            What::Component(id) => assembly_of(self.session, id)?,
            What::Seen(id) => {
                let mut tree = assembly_of(self.session, id)?;
                let mut items = tree.items.into_iter();
                tree.items = Vec::new();
                for (body, path) in standing(self.session, id, &wanted.through)? {
                    let item = items.next().ok_or_else(|| Error::broken("the components have fewer bodies"))?;
                    if is_seen(self.session, body, &path[wanted.through.len()..])? {
                        tree.items.push(item);
                    }
                }
                tree
            }
            What::Body(id) => Assembly { items: vec![0], ..Assembly::new(&*self.session.body(id)?.name) },
        };
        let place = self.session.path_matrix(&wanted.through)?;
        if let Some(last) = wanted.through.last().filter(|_| place != Matrix::IDENTITY) {
            // A file has no place for its outermost product, so another one goes around it
            let document = Assembly::new(self.session.name(Thing::Component(self.session.root()))?);
            for one in &mut tree.uses {
                one.component += 1;
                one.around = Some(one.around.map_or(0, |around| around + 1));
            }
            tree.uses[0].name = self.session.name(Thing::Occurrence(*last))?;
            tree.uses[0].place = place;
            tree.items.iter_mut().for_each(|item| *item += 1);
            tree.components.splice(0..0, document.components);
            tree.uses.splice(0..0, document.uses);
        }
        Ok(tree)
    }

    fn all_looks(&self) -> Vec<Look> {
        self.looks.iter().map(|(_, look)| look.clone()).collect()
    }

    /// A body with its looks where it is seen through these occurrences.
    fn part(&mut self, id: BodyId, through: &[OccurrenceId]) -> Result<Part<'a>> {
        let node = self.session.body(id)?;
        let mut part = Part { name: &node.name, body: &node.shape, look: None, faces: Vec::new() };
        if !self.app.has_library() {
            return Ok(part);
        }
        part.look = Some(self.look(&worn(self.app, id, through)?)?);
        // A body has no more faces than triangles
        for face in 0..node.shape.mesh.triangles.len() as u32 {
            let worn = self.session.dress(By::Model, Wearer::Face(id, face))?;
            if let Some(look) = worn.and_then(|dress| dress.look.as_deref()) {
                part.faces.push((face, self.look(look)?));
            }
        }
        Ok(part)
    }

    /// The number of a look in the file, by its id in the library.
    fn look(&mut self, id: &str) -> Result<usize> {
        if let Some(number) = self.looks.iter().position(|(known, _)| known == id) {
            return Ok(number);
        }
        let look = self.app.palette(|palette| {
            let entry = palette.entry::<Entry>(id)?;
            let rgb = entry.colour.0.map(|value| f64::from(value) / 255.0);
            let color = Color { name: palette.named::<Entry>(id)?.name.to_string(), rgb, opacity: 1.0 };
            Ok(Look { color, metalness: entry.metalness, roughness: entry.roughness })
        })?;
        self.looks.push((id.to_string(), look));
        Ok(self.looks.len() - 1)
    }
}
