// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::extrude::Ends;
use crate::feature::{MadeFace, Seen, faces_on};
use crate::first_edge::{FirstEdge, FirstEdges};
use crate::font::Fonts;
use crate::letters::{Letters, LettersOf};
use crate::logged::LoggedRounding;
use crate::palette::Palette;
use crate::reach::Named;
use crate::{Base, Component, FeatureOperations, Files, Item, Object};
use ::body::Body;
use ::body::measure::Tree;
use design::{BodyId, FeatureId, Kernel, Report, Session, SketchId, Unit, UnitFrom};
use io::font::Face;
use material::{Library, SceneLook, SceneMaterial};
use num::{Error, Matrix, Result};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// One running Fusion, seen from one of its documents: the design of this document and everything in it. A copy is the same
/// Fusion and the same document, not a second one.
#[derive(Clone)]
pub struct App {
    fusion: Rc<Fusion>,
    open: Rc<State>,
}

/// What all documents share.
struct Fusion {
    kernel: Rc<dyn Kernel>,
    /// The library as it was given, without what a design has made of it.
    library: RefCell<Option<Library>>,
    fonts: RefCell<Fonts>,
    letters: Cell<LettersOf>,
    files: RefCell<Option<Rc<dyn Files>>>,
    /// The unit that a new document begins with. None when nobody has set one.
    new_unit: Cell<Option<Unit>>,
    /// The roundings of which a log of Fusion tells something, and that nobody has asked for yet.
    logged: RefCell<Vec<LoggedRounding>>,
    /// All that were ever open, in the order in which they were opened. The closed ones stay for the report.
    documents: RefCell<Vec<Rc<State>>>,
    /// Those that are open, in the order in which they last came to the front. The active one is the last.
    front: RefCell<Vec<Rc<State>>>,
}

/// The faces that a feature made, and the bodies as they were then.
type Answered = (Vec<Seen>, Rc<[MadeFace]>);
/// The search tree of a body, and the body as it was then.
type Searched = (Rc<Body>, Rc<Tree>);

/// One document.
struct State {
    /// Which one it is of all that were opened, from 0. Things of two documents can have the same id.
    number: usize,
    session: RefCell<Session>,
    closed: Cell<bool>,
    /// What `Feature.faces` finds the faces with that a feature made.
    tools: RefCell<Vec<(FeatureId, Tools)>>,
    /// The last answer of `Feature.faces` for each feature, with the bodies for which it was worked out.
    made: RefCell<HashMap<FeatureId, Answered>>,
    ways: RefCell<HashMap<FeatureId, Way>>,
    ends: RefCell<HashMap<FeatureId, Ends>>,
    first_edges: RefCell<HashMap<BodyId, FirstEdges>>,
    /// None when nobody has given a library.
    palette: RefCell<Option<Palette>>,
    /// Nothing is left in the place of a text that was deleted, so that the others keep their numbers.
    texts: RefCell<HashMap<SketchId, Vec<Option<Rc<Letters>>>>>,
    /// The search tree of a body, with the shape that it was made for.
    trees: RefCell<HashMap<BodyId, Searched>>,
    /// The bodies that are gone: a combine used them up, or they moved to another component.
    gone: RefCell<HashMap<BodyId, Gone>>,
    /// How often each base feature was finished.
    finishes: RefCell<HashMap<FeatureId, u32>>,
}

impl State {
    fn new(number: usize, session: Session, library: Option<Library>) -> Rc<State> {
        Rc::new(State {
            number,
            session: RefCell::new(session),
            closed: Cell::new(false),
            tools: RefCell::default(),
            made: RefCell::default(),
            ways: RefCell::default(),
            ends: RefCell::default(),
            first_edges: RefCell::default(),
            palette: RefCell::new(library.map(Palette::new)),
            texts: RefCell::default(),
            trees: RefCell::default(),
            gone: RefCell::default(),
            finishes: RefCell::default(),
        })
    }
}

/// What a body that is gone still says about itself.
#[derive(Clone)]
pub(crate) struct Gone {
    pub name: String,
    /// In the coordinates of its component, if it was a combine that used it up.
    pub shape: Option<Rc<Body>>,
}

/// What a feature brought along.
#[derive(Clone)]
pub(crate) enum Tools {
    /// Its solids, in the coordinates of its component.
    Own(Rc<[Body]>),
    /// Solids or faces that are already in the coordinates of the bodies that it changed.
    OfBodies(Rc<[Body]>),
}

/// What a feature does with its solids, and the bodies that it names for that.
pub(crate) type Way = (FeatureOperations, Option<Vec<Named>>);

impl App {
    /// A Fusion with one empty document. The product passes `design::Rattle`; tests may pass a stand-in. A model that asks
    /// for a look, a material or a text gets an error as long as nobody has called `with_library` and `with_fonts`.
    pub fn new(kernel: Rc<dyn Kernel>) -> App {
        let open = State::new(0, Session::new(kernel.clone()), None);
        let fusion = Fusion {
            kernel,
            library: RefCell::default(),
            fonts: RefCell::default(),
            letters: Cell::default(),
            files: RefCell::default(),
            new_unit: Cell::new(None),
            logged: RefCell::default(),
            documents: RefCell::new(vec![open.clone()]),
            front: RefCell::new(vec![open.clone()]),
        };
        App { fusion: Rc::new(fusion), open }
    }

    /// Gives the design the looks and materials that Fusion's libraries stand for. Documents that are opened later have
    /// them too.
    pub fn with_library(self, library: Library) -> App {
        self.open.palette.replace(Some(Palette::new(library.clone())));
        self.fusion.library.replace(Some(library));
        self
    }

    /// Gives all documents the fonts in these folders. When two of them have the same font, the first one counts.
    pub fn with_fonts(self, folders: Vec<PathBuf>) -> App {
        self.fusion.fonts.replace(Fonts::of(folders));
        self
    }

    /// The unit that documents have which a design file opens later, as in Fusion's preferences. Without this they have
    /// millimetres. Either way the report names each kind of place where the unit decides, until the file sets a unit.
    pub fn with_unit_of_new_documents(self, unit: Unit) -> App {
        self.fusion.new_unit.set(Some(unit));
        self
    }

    /// Draws letters as this Fusion does, in all documents. Without this call it is `LettersOf::Today`, and the report of the
    /// build says when it is another one. Only for tests beside old files: no program that builds designs calls it.
    pub fn with_letters_of(self, of: LettersOf) -> App {
        self.fusion.letters.set(of);
        self
    }

    pub(crate) fn letters_of(&self) -> LettersOf {
        self.fusion.letters.get()
    }

    /// From now on models can import and export files. Without this there are none for them.
    pub fn open_files(&self, files: Rc<dyn Files>) {
        *self.fusion.files.borrow_mut() = Some(files);
    }

    pub(crate) fn files(&self) -> Result<Rc<dyn Files>> {
        self.fusion.files.borrow().clone().ok_or_else(|| Error::limit("models cannot reach files here"))
    }

    pub(crate) fn logged(&self) -> &RefCell<Vec<LoggedRounding>> {
        &self.fusion.logged
    }

    /// Nothing that lies under this path is what the model just asked for.
    pub(crate) fn not_made(&self, path: &str, error: &Error) {
        if let Ok(files) = self.files() {
            files.not_made(path, &error.text);
        }
    }

    /// This Fusion, seen from each document that is open, in the order in which they were opened.
    pub fn documents(&self) -> Vec<App> {
        let all = self.fusion.documents.borrow();
        all.iter().filter(|document| !document.closed.get()).map(|document| self.seen_from(document)).collect()
    }

    /// This Fusion, seen from the document that is in front.
    pub fn active(&self) -> App {
        self.fusion.front.borrow().last().map_or_else(|| self.clone(), |document| self.seen_from(document))
    }

    fn seen_from(&self, document: &Rc<State>) -> App {
        App { fusion: self.fusion.clone(), open: document.clone() }
    }

    /// Opens an empty document and brings it to the front.
    pub(crate) fn add_document(&self) -> App {
        let mut session = Session::new(self.fusion.kernel.clone());
        (session.length_unit, session.unit_from) = match self.fusion.new_unit.get() {
            Some(unit) => (unit, UnitFrom::Setting),
            None => (Unit::MM, UnitFrom::Nobody),
        };
        let number = self.fusion.documents.borrow().len();
        let new = State::new(number, session, self.fusion.library.borrow().clone());
        self.fusion.documents.borrow_mut().push(new.clone());
        self.fusion.front.borrow_mut().push(new.clone());
        self.seen_from(&new)
    }

    /// Brings this document to the front.
    pub(crate) fn activate(&self) -> Result<()> {
        self.check_open()?;
        let mut front = self.fusion.front.borrow_mut();
        front.retain(|document| !Rc::ptr_eq(document, &self.open));
        front.push(self.open.clone());
        Ok(())
    }

    /// Closes this document without saving it. Fusion always has one: in place of the last one it opens an empty one.
    pub(crate) fn close(&self) -> Result<()> {
        self.check_open()?;
        self.open.closed.set(true);
        self.fusion.front.borrow_mut().retain(|document| !Rc::ptr_eq(document, &self.open));
        if self.fusion.front.borrow().is_empty() {
            self.add_document();
        }
        Ok(())
    }

    /// Gives back the memory of all documents: what stands in them, their history, and all that was worked out for them.
    /// Whoever asks one of them afterwards finds it empty, without a library, fonts and files.
    ///
    /// For a program that builds many designs one after the other. After a design file has run it is not enough to let go
    /// of the `App`: the objects of a design file can hold each other for ever, and each of Fusion's among them holds it.
    pub fn clear(&self) {
        let Fusion { kernel, library, fonts, letters: _, files, new_unit: _, logged, documents, front: _ } =
            &*self.fusion;
        drop((library.take(), fonts.take(), files.take(), logged.take()));
        for document in documents.borrow().iter() {
            // Named one by one, so that a new field is not forgotten here.
            let State {
                number: _,
                session,
                closed: _,
                tools,
                made,
                ways,
                ends,
                first_edges,
                palette,
                texts,
                trees,
                gone,
                finishes,
            } = &**document;
            session.replace(Session::new(kernel.clone()));
            drop((tools.take(), made.take(), ways.take(), ends.take(), first_edges.take(), palette.take()));
            drop((texts.take(), trees.take(), gone.take(), finishes.take()));
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        !self.open.closed.get()
    }

    fn check_open(&self) -> Result<()> {
        if self.is_open() {
            return Ok(());
        }
        let name = self.open.session.try_borrow().map(|session| session.document.clone()).unwrap_or_default();
        Err(self.note(Error::refused(format!("the document \"{name}\" is closed"))))
    }

    pub(crate) fn is_same_document(&self, other: &App) -> bool {
        Rc::ptr_eq(&self.open, &other.open)
    }

    /// The token of a thing with the number of its document, unless that is the first one.
    pub(crate) fn token_here(&self, token: String) -> String {
        match self.open.number {
            0 => token,
            number => format!("document-{number}/{token}"),
        }
    }

    /// The token without the number of the document, or None when it is one of another document.
    pub(crate) fn token_of_here<'a>(&self, token: &'a str) -> Option<&'a str> {
        let named = token.strip_prefix("document-").and_then(|rest| rest.split_once('/'));
        let (number, own) = named.map_or((Some(0), token), |(number, own)| (number.parse().ok(), own));
        (number == Some(self.open.number)).then_some(own)
    }

    /// False as long as nobody has opened a second one.
    pub(crate) fn has_several_documents(&self) -> bool {
        self.fusion.documents.borrow().len() > 1
    }

    /// Whether the look or the material with this id is one of the library, and so the same in all documents.
    pub(crate) fn is_in_library(&self, id: &str) -> bool {
        let library = self.fusion.library.borrow();
        library.as_ref().is_some_and(|library| library.looks.find(id).is_ok() || library.materials.find(id).is_ok())
    }

    /// The root component of this document.
    pub fn root(&self) -> Result<Component> {
        let root = self.read(|session| Ok(session.root()))?;
        Ok(Component::wrap(Base::new::<Component>(self, Item::Component(root))))
    }

    /// Looks something up in the design. An error is also written into the report, because models catch errors. A document
    /// that was closed refuses this and `change`.
    pub fn read<T>(&self, look: impl FnOnce(&Session) -> Result<T>) -> Result<T> {
        self.check_open()?;
        let found = match self.open.session.try_borrow() {
            Ok(session) => look(&session),
            Err(_) => {
                return Err(Error::broken("the design was read while it was being changed"));
            }
        };
        found.map_err(|error| self.note(error))
    }

    /// Changes the design, or asks for something that is computed once and then kept.
    pub fn change<T>(&self, change: impl FnOnce(&mut Session) -> Result<T>) -> Result<T> {
        self.check_open()?;
        let done = match self.open.session.try_borrow_mut() {
            Ok(mut session) => change(&mut session),
            Err(_) => return Err(Error::broken("the design was changed while it was in use")),
        };
        done.map_err(|error| self.note(error))
    }

    /// Without a library nothing has a look.
    pub(crate) fn has_library(&self) -> bool {
        self.open.palette.try_borrow().is_ok_and(|palette| palette.is_some())
    }

    /// Reads the library of looks and materials. The materials that the design has made are among its own entries, its
    /// looks are not: those are `scene_looks`.
    pub fn library<T>(&self, look: impl FnOnce(&Library) -> Result<T>) -> Result<T> {
        self.palette(|palette| look(palette.library()))
    }

    /// The looks that the design has made with `addByCopy`, as they are to be shown, with everything that the design has
    /// set on them. They come in the order in which it made them, whether a part wears them or not. A part that does has
    /// the id of the look in `design::Dress`; it ends in `_model`, and the library does not know it.
    ///
    /// The design itself may read other values: Fusion's copy starts from the look that was copied, and what is shown
    /// starts from the entry that our library has for the name, when there is one.
    pub fn scene_looks(&self) -> Result<Vec<SceneLook>> {
        if !self.has_library() {
            return Ok(Vec::new());
        }
        self.palette(|palette| Ok(palette.scene_looks()))
    }

    /// The materials that the design has made with `addByCopy`, with its values, in the order in which it made them,
    /// whether a part is made of one or not. In front of each stands the id that it has in `design::Dress` and in
    /// `library`. In a scene it has another one, which ends in `_model`, because the library that the scene is shown
    /// with may have an entry of the first id.
    pub fn scene_materials(&self) -> Result<Vec<(Rc<str>, SceneMaterial)>> {
        if !self.has_library() {
            return Ok(Vec::new());
        }
        self.palette(Palette::scene_materials)
    }

    pub(crate) fn palette<T>(&self, look: impl FnOnce(&Palette) -> Result<T>) -> Result<T> {
        self.change_palette(|palette| look(palette))
    }

    pub(crate) fn change_palette<T>(&self, change: impl FnOnce(&mut Palette) -> Result<T>) -> Result<T> {
        let done = match self.open.palette.try_borrow_mut() {
            Ok(mut palette) => match palette.as_mut() {
                Some(palette) => change(palette),
                None => Err(Error::broken("this design was opened without a library of looks and materials")),
            },
            Err(_) => Err(Error::broken("the library was changed while it was in use")),
        };
        done.map_err(|error| self.note(error))
    }

    /// Writes an error into the report and hands it back.
    pub fn note(&self, error: Error) -> Error {
        if let Ok(mut session) = self.open.session.try_borrow_mut() {
            session.report.note(&error);
        }
        error
    }

    /// Writes something that the model tells the person at Fusion into the report.
    pub fn say(&self, text: String) -> Result<()> {
        self.active().change(|session| {
            session.report.said.push(text);
            Ok(())
        })
    }

    /// The rules that were assumed since the last call with this `told`, which holds how many of each document the
    /// caller knows and begins empty. Two documents can tell the same one.
    pub fn newly_assumed(&self, told: &mut Vec<usize>) -> Vec<String> {
        let mut new = Vec::new();
        let documents = self.fusion.documents.borrow();
        told.resize(documents.len(), 0);
        for (document, told) in documents.iter().zip(told) {
            // One that is being changed right now tells the next time.
            if let Ok(session) = document.session.try_borrow() {
                let rules = &session.report.assumed;
                new.extend(rules.iter().skip(*told).cloned());
                *told = rules.len();
            }
        }
        new
    }

    /// What the builds in all documents have to tell, those that were closed included.
    pub fn report(&self) -> Result<Report> {
        let mut whole = Report::default();
        for document in self.fusion.documents.borrow().iter() {
            let session = document.session.try_borrow_mut();
            let mut session = session.map_err(|_| Error::broken("the report was read while the design was in use"))?;
            session.tell_order();
            whole.join(&session.report);
        }
        self.letters_of().rule().into_iter().for_each(|rule| whole.assume(rule));
        Ok(whole)
    }

    pub(crate) fn font(&self, family: &str, bold: bool, italic: bool) -> Result<Rc<Face>> {
        self.fusion.fonts.borrow_mut().face(family, bold, italic)
    }

    /// Looks up or changes the texts of a sketch.
    pub(crate) fn texts<T>(&self, sketch: SketchId, work: impl FnOnce(&mut Vec<Option<Rc<Letters>>>) -> T) -> T {
        work(self.open.texts.borrow_mut().entry(sketch).or_default())
    }

    /// A feature gets its tools when it is made, and they never change.
    pub(crate) fn keep_tools(&self, feature: FeatureId, tools: Vec<Body>) {
        self.open.tools.borrow_mut().push((feature, Tools::Own(tools.into())));
    }

    /// The same for a feature that works in the coordinates of the bodies that it changes.
    pub(crate) fn keep_made(&self, feature: FeatureId, made: Vec<Body>) {
        self.open.tools.borrow_mut().push((feature, Tools::OfBodies(made.into())));
    }

    pub(crate) fn tools(&self, feature: FeatureId) -> Tools {
        let kept = self.open.tools.borrow();
        kept.iter().find(|(id, _)| *id == feature).map_or_else(|| Tools::Own(Rc::from([])), |(_, tools)| tools.clone())
    }

    pub(crate) fn keep_ends(&self, extrusion: FeatureId, ends: Ends) {
        self.open.ends.borrow_mut().insert(extrusion, ends);
    }

    pub(crate) fn keep_first_edges(&self, body: BodyId, version: u32, edges: Rc<[FirstEdge]>) {
        self.open.first_edges.borrow_mut().insert(body, (version, edges));
    }

    /// None as soon as the body has changed.
    pub(crate) fn first_edges(&self, body: BodyId, version: u32) -> Option<Rc<[FirstEdge]>> {
        let kept = self.open.first_edges.borrow();
        kept.get(&body).filter(|(then, _)| *then == version).map(|(_, edges)| edges.clone())
    }

    pub(crate) fn ends(&self, extrusion: FeatureId) -> Ends {
        self.open.ends.borrow().get(&extrusion).cloned().unwrap_or_default()
    }

    /// The faces that a feature made, on the bodies that are still there. A body of another component counts where it
    /// stands now, so none is found once one of the two components was moved.
    /// Models ask for all of them again for each one that they look at, so they are worked out only once as long as no
    /// body gets another shape or another place.
    pub(crate) fn made_faces(&self, feature: FeatureId) -> Result<Rc<[MadeFace]>> {
        let tools = self.tools(feature);
        self.change(|session| {
            let home = session.feature(feature)?.component;
            let seen = session.feature_bodies(feature)?.into_iter().map(|id| {
                let body = session.body(id)?;
                let place = match tools {
                    Tools::Own(_) if body.component != home => session.between(body.component, &[], home)?,
                    _ => Matrix::IDENTITY,
                };
                Ok(Seen { body: id, version: body.version, place })
            });
            let seen = seen.collect::<Result<Vec<_>>>()?;
            let mut kept = self.open.made.borrow_mut();
            if let Some((_, made)) = kept.get(&feature).filter(|(old, _)| *old == seen) {
                return Ok(made.clone());
            }
            let (Tools::Own(solids) | Tools::OfBodies(solids)) = &tools;
            let made: Rc<[MadeFace]> = faces_on(session, &seen, solids)?.into();
            kept.insert(feature, (seen, made.clone()));
            Ok(made)
        })
    }

    /// For questions about points of a body. Models ask thousands about one shape, so its tree is made only once.
    pub(crate) fn tree(&self, id: BodyId) -> Result<Rc<Tree>> {
        let shape = self.read(|session| Ok(session.body(id)?.shape.clone()))?;
        let mut trees = self.open.trees.borrow_mut();
        if let Some((_, tree)) = trees.get(&id).filter(|(old, _)| Rc::ptr_eq(old, &shape)) {
            return Ok(tree.clone());
        }
        let tree = Rc::new(Tree::new(&shape.mesh)?);
        trees.insert(id, (shape, tree.clone()));
        Ok(tree)
    }

    /// Remembers what a body says when it is gone.
    pub(crate) fn keep_gone(&self, id: BodyId, last: Gone) {
        self.open.gone.borrow_mut().insert(id, last);
    }

    /// None for a body that is still there, and for one that was deleted.
    pub(crate) fn gone(&self, id: BodyId) -> Result<Option<Gone>> {
        let there = self.read(|session| Ok(session.body(id).is_ok()))?;
        Ok(self.open.gone.borrow().get(&id).filter(|_| !there).cloned())
    }

    pub(crate) fn finish(&self, base: FeatureId) {
        *self.open.finishes.borrow_mut().entry(base).or_default() += 1;
    }

    pub(crate) fn finishes(&self, base: FeatureId) -> u32 {
        self.open.finishes.borrow().get(&base).copied().unwrap_or_default()
    }

    /// Remembers how a feature brought in its tools. Only then can a pattern repeat it.
    pub(crate) fn keep_way(&self, feature: FeatureId, operation: FeatureOperations, bodies: Option<Vec<Named>>) {
        self.open.ways.borrow_mut().insert(feature, (operation, bodies));
    }

    pub(crate) fn way(&self, feature: FeatureId) -> Option<Way> {
        self.open.ways.borrow().get(&feature).cloned()
    }
}
