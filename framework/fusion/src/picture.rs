// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What `Viewport.saveAsImageFile` draws: the bodies that are seen, with their looks, from where the camera stands.

use crate::aim::{Bounds, aim};
use crate::export::{is_seen, standing, worn};
use crate::{App, Result, Viewport};
use ::material::{By, Colour, Look};
use ::picture::{Camera, Floor, Item, Picture, Scene, draw};
use design::{BodyId, OccurrenceId, Session, Style, Wearer, Window};
use num::{Error, Vec3};
use std::path::Path;
use std::rc::Rc;

/// What lies behind the design, and the light on the floor under it, as Fusion's pictures have them while nobody has chosen
/// other surroundings.
const BACKGROUND: Colour = Colour([0x33, 0x3d, 0x4a]);
const FLOOR: Colour = Colour([0x4b, 0x55, 0x66]);
/// From where to where that light fades, in halves of the diagonal of the box around the design. Measured in three pictures
/// of Fusion's: it meets their background within 1 of 255.
const FADES: [f64; 2] = [1.3, 5.1];
/// The width and the height of a picture that is to be as large as the window, when nobody has opened one.
const WINDOW: [u32; 2] = [1600, 1000];
/// What the report says of each build that has saved a picture.
const OURS: &str = "the pictures are ours and not Fusion's: its light, edges and materials are only imitated";

impl Viewport {
    /// Saves a picture of the design, this many dots wide and high; 0 stands for the size of the window. The answer is
    /// false when there is none, and the report says why. It also says what of the picture is assumed: where the camera
    /// stands after a fit, and what is drawn when the design has not said it.
    pub fn save_as_image_file(&self, filename: &str, width: i64, height: i64) -> Result<bool> {
        let app = self.app()?;
        let saved = self.drawn(filename, [width, height]).and_then(|picture| {
            let bytes = io::png::write(&picture)?;
            let written = app.files()?.write(filename, &bytes);
            written.map_err(|error| Error::refused(format!("{filename} could not be written: {error}")))
        });
        if let Err(error) = &saved {
            app.not_made(filename, &app.note(error.clone()));
        }
        Ok(saved.is_ok())
    }

    fn drawn(&self, filename: &str, size: [i64; 2]) -> Result<Picture> {
        let app = self.app()?;
        let missing = |why: &str| self.missing(&format!("Viewport.saveAsImageFile for {filename}, {why},"), "fusion");
        let ending = Path::new(filename).extension().map(|ending| ending.to_ascii_lowercase());
        if ending.is_none_or(|ending| ending != "png") {
            return Err(missing("which is no PNG file"));
        }
        let window = self.window()?;
        let mut assumed = Vec::new();
        let edges = match window.style {
            Some(Style::Shaded) => false,
            Some(Style::ShadedWithEdges) => true,
            Some(Style::ShadedWithHiddenEdges) => {
                self.missing("the hidden edges in a picture", "fusion");
                true
            }
            Some(Style::Wire | Style::WireWithHiddenEdges | Style::WireWithEdges) => {
                return Err(missing("in a style without faces"));
            }
            None => {
                assumed.push("a picture shows the visible edges when nobody has set a style");
                true
            }
        };
        let [width, height] = dots(&window, size, &mut assumed);
        let (picture, more) = app.read(|session| {
            let scene = scene(app, session)?;
            let all = box_of_all(session)?;
            let shape = width as f64 / height.max(1) as f64;
            let (camera, more) = aim(&window.camera, window.camera.around.or(all).unwrap_or([Vec3::ZERO; 2]), shape);
            let style = ::picture::Style { background: BACKGROUND, floor: all.map(floor), edges, corners: true };
            Ok((draw(&scene, &camera, width, height, &style)?, more))
        })?;
        app.change(|session| {
            session.report.assume(OURS);
            assumed.into_iter().chain(more).for_each(|rule| session.report.assume(rule));
            Ok(())
        })?;
        Ok(picture)
    }
}

impl App {
    /// A picture of the bodies that are seen, with their looks, from this camera and on this ground. A design does not ask
    /// for it: `Viewport::save_as_image_file` is what a design calls.
    pub fn picture(&self, camera: &Camera, [width, height]: [usize; 2], style: &::picture::Style) -> Result<Picture> {
        self.read(|session| draw(&scene(self, session)?, camera, width, height, style))
    }
}

/// The light on the floor on which the lowest point of a design stands.
fn floor([low, high]: Bounds) -> Floor {
    let half = (high - low).length() / 2.0;
    let middle = (low + high) / 2.0;
    let [from, to] = FADES.map(|times| times * half);
    Floor { colour: FLOOR, middle: Vec3::new(middle.x, middle.y, low.z), from, to }
}

/// The width and the height of a picture; one below 0 becomes 0, which cannot be drawn.
fn dots(window: &Window, size: [i64; 2], assumed: &mut Vec<&'static str>) -> [usize; 2] {
    let own = window.size.unwrap_or_else(|| {
        if size.contains(&0) {
            assumed.push("a picture as large as the window has 1600 x 1000 dots");
        }
        WINDOW
    });
    [0, 1].map(|i| usize::try_from(if size[i] == 0 { i64::from(own[i]) } else { size[i] }).unwrap_or(0))
}

/// The bodies that are seen, at their places and with their looks.
fn scene<'a>(app: &App, session: &'a Session) -> Result<Scene<'a>> {
    let mut looks = Looks::default();
    let mut items = Vec::new();
    for (id, around) in standing(session, session.root(), &[])? {
        if !is_seen(session, id, &around)? {
            continue;
        }
        let body = &session.body(id)?.shape;
        let look = looks.number(worn(app, id, &around)?);
        let place = session.path_matrix(&around)?;
        let opacity = opacity(session, id, &around)?;
        if opacity == 0.0 {
            continue;
        }
        items.push(Item { body, place, look, own: looks.of_faces(session, id, look)?, opacity });
    }
    let look = |id: &Rc<str>| app.palette(|palette| Ok(palette.entry::<Look>(id)?.clone()));
    Ok(Scene { shapes: &session.shapes, looks: looks.known.iter().map(look).collect::<Result<_>>()?, items })
}

/// The ids of the looks of a scene, each once.
#[derive(Default)]
struct Looks {
    known: Vec<Rc<str>>,
}

impl Looks {
    fn number(&mut self, look: Rc<str>) -> usize {
        self.known.iter().position(|other| *other == look).unwrap_or_else(|| {
            self.known.push(look);
            self.known.len() - 1
        })
    }

    /// The look of each triangle of a body, when faces have looks of their own. The others have `look`.
    fn of_faces(&mut self, session: &Session, id: BodyId, look: usize) -> Result<Vec<usize>> {
        let dressed = session.dressed_faces(By::Model, id)?;
        let worn: Vec<(u32, Rc<str>)> =
            dressed.into_iter().filter_map(|(face, dress)| Some((face, Rc::from(dress.look.as_deref()?)))).collect();
        if worn.is_empty() {
            return Ok(Vec::new());
        }
        let shape = &session.body(id)?.shape;
        let topology = body::topology(&session.shapes, shape)?;
        let mut own = vec![look; shape.mesh.triangles.len()];
        for (face, worn) in worn {
            let face = topology.faces.get(face as usize);
            let face = face.ok_or_else(|| Error::broken("a look lies on a face that the body does not have"))?;
            let number = self.number(worn);
            face.triangles.iter().for_each(|&triangle| own[triangle as usize] = number);
        }
        Ok(own)
    }
}

/// How much a body hides of what is behind it, from 0 to 1. Fusion's definition files say that the opacity of a body and
/// those of the components around it "combine": they are multiplied here.
fn opacity(session: &Session, id: BodyId, around: &[OccurrenceId]) -> Result<f64> {
    let mut wearers = vec![Wearer::Body(id), Wearer::Component(session.root())];
    for occurrence in around {
        wearers
            .extend([Wearer::Occurrence(*occurrence), Wearer::Component(session.occurrence(*occurrence)?.component)]);
    }
    let mut whole = 1.0;
    for wearer in wearers {
        // What a person has set goes first
        let own = [session.dress(By::User, wearer)?, session.dress(By::Model, wearer)?];
        whole *= own.into_iter().flatten().find_map(|dress| dress.opacity).unwrap_or(1.0);
    }
    Ok(whole)
}

/// The box around all bodies of the design that are seen. Nothing without one.
pub(crate) fn box_of_all(session: &Session) -> Result<Option<Bounds>> {
    let mut all = None;
    for (id, around) in standing(session, session.root(), &[])? {
        if is_seen(session, id, &around)? {
            let place = session.path_matrix(&around)?;
            for point in &session.body(id)?.shape.mesh.points {
                let point = place.point(*point);
                let [low, high] = all.unwrap_or([point; 2]);
                let low = Vec3::new(low.x.min(point.x), low.y.min(point.y), low.z.min(point.z));
                let high = Vec3::new(high.x.max(point.x), high.y.max(point.y), high.z.max(point.z));
                all = Some([low, high]);
            }
        }
    }
    Ok(all)
}
