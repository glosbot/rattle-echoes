// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a feature starts from: areas, open runs of curves and texts of sketches, and flat faces of bodies, as borders
//! on a plane. They may belong to another component than the feature, and then lie where that one stands.

use crate::entity::put;
use crate::loft::assume;
use crate::{Base, Collection, Component, Error, Item, Object, ObjectCollection, Profile, Result, SketchText};
use design::{ComponentId, Session};
use geom::Frame;
use num::{Matrix, Vec3};
use sketch::{Area, Border, Drawing};

pub(crate) struct Outline {
    pub place: Frame,
    pub borders: Vec<Border>,
    /// The centre of the area, or a point on an open run, in the component.
    pub centre: Vec3,
}

impl Outline {
    fn new(place: Frame, area: Area) -> Outline {
        let place = area.place_in(&place);
        Outline { place, borders: area.borders, centre: place.point(area.centre) }
    }

    fn put(self, place: &Matrix) -> Result<Outline> {
        if *place == Matrix::IDENTITY {
            return Ok(self);
        }
        Ok(Outline { place: put(&self.place, place)?, borders: self.borders, centre: place.point(self.centre) })
    }
}

impl Component {
    /// Curves of one sketch that hang together end to end, for a surface body. One curve brings along all that hang
    /// together with it when `chain_curves` is true.
    pub fn create_open_profile(&self, curves: &impl Object, chain_curves: bool) -> Result<Profile> {
        let list = ObjectCollection::cast(curves);
        if list.is_some() && chain_curves {
            return Err(self.missing("Component.createOpenProfile of a list with chainCurves", "sketch"));
        }
        let given = match list {
            Some(list) => list.all()?,
            None => vec![curves.base().clone()],
        };
        let mut home = None;
        let mut numbers = Vec::new();
        for curve in &given {
            if curve.through() != given[0].through() {
                return Err(curve.missing("an open profile from curves seen through different occurrences", "sketch"));
            }
            let Item::SketchCurve(sketch, number) = *curve.item() else {
                return Err(curve.missing(&format!("an open profile from a {}", curve.class().name), "sketch"));
            };
            if *home.get_or_insert(sketch) != sketch {
                return Err(Error::missing("an open profile from curves of several sketches", "sketch"));
            }
            numbers.push(number);
        }
        let Some(id) = home else { return Err(Error::refused("an open profile needs at least one curve")) };
        let version = self.app()?.read(|session| {
            let sketch = session.sketch(id)?;
            if chain_curves {
                numbers = session.kernel.chain(&sketch.drawing, numbers[0], false)?;
            }
            run(session, &sketch.drawing, &numbers)?;
            Ok(sketch.version)
        })?;
        let profile: Profile = self.other(Item::Run(id, version, numbers.into()))?;
        Ok(if given[0].through().is_empty() { profile } else { Profile::of(&profile.seen_through(given[0].through())) })
    }
}

/// The curves in walking order. Refused when they do not hang together.
fn run(session: &Session, drawing: &Drawing, curves: &[u32]) -> Result<Border> {
    let mut runs = session.kernel.paths(drawing, curves)?;
    match runs.pop() {
        Some(run) if runs.is_empty() => Ok(run),
        _ => Err(Error::refused("the curves of an open profile do not hang together end to end")),
    }
}

/// The parts of a profile: the thing itself, or what an `ObjectCollection` holds.
pub(crate) fn parts(profile: &Base) -> Result<Vec<Base>> {
    let parts = match ObjectCollection::cast(profile) {
        Some(list) => list.all()?,
        None => vec![profile.clone()],
    };
    if parts.is_empty() {
        return Err(Error::refused("the list of profiles is empty"));
    }
    for part in &parts {
        if !matches!(part.item(), Item::Area(_) | Item::Run(..) | Item::Face(..) | Item::SketchText(..)) {
            return Err(part.missing(&format!("a feature from a {}", part.class().name), "feature"));
        }
    }
    Ok(parts)
}

/// The outlines of one part, in the coordinates of a component. A text has one for every letter, or more: an i has two.
pub(crate) fn outlines(session: &mut Session, component: ComponentId, part: &Base) -> Result<Vec<Outline>> {
    let Item::SketchText(id, _) = *part.item() else { return Ok(vec![outline(session, component, part)?]) };
    let sketch = session.sketch(id)?;
    let place = put(&sketch.place, &session.between(sketch.component, part.through(), component)?)?;
    let letters = SketchText::of(part).letters(session)?;
    Ok(letters.drawn.areas.iter().map(|area| Outline::new(place, area.clone())).collect())
}

/// The outlines of all parts of a profile for a solid. Areas of one sketch that share a border are one, in the place of
/// the first of them.
///
/// They are put together between the curves of their sketch, not as bodies. An area for itself has a border that closes,
/// so where curves miss each other by up to 1e-5 mm one of them is turned by as much. The walls on both sides of a third
/// area would then lie in two planes, with slivers between them.
pub(crate) fn together(session: &mut Session, component: ComponentId, parts: &[Base]) -> Result<Vec<Outline>> {
    struct Group<'a> {
        first: &'a Base,
        areas: Vec<usize>,
        outlines: Vec<Outline>,
    }
    let mut groups: Vec<Group> = Vec::new();
    for part in parts {
        let outlines = outlines(session, component, part)?;
        let area = if let Item::Area(id) = *part.item() { Some(id) } else { None };
        let is_beside = |group: &&mut Group| {
            matches!((area, group.first.item()), (Some(id), Item::Area(first)) if first.sketch == id.sketch)
                && group.first.through() == part.through()
        };
        let index = area.map(|id| id.index as usize);
        if let Some(group) = groups.iter_mut().find(is_beside) {
            group.areas.extend(index);
            group.outlines.extend(outlines);
        } else {
            groups.push(Group { first: part, areas: index.into_iter().collect(), outlines });
        }
    }
    for Group { first, areas, outlines } in &mut groups {
        if let (Item::Area(id), [_, _, ..]) = (first.item(), &areas[..]) {
            let sketch = session.sketch(id.sketch)?;
            let place = session.between(sketch.component, first.through(), component)?;
            let areas = session.kernel.areas_together(&sketch.drawing, areas)?.into_iter();
            *outlines = areas.map(|area| Outline::new(sketch.place, area).put(&place)).collect::<Result<_>>()?;
        }
    }
    Ok(groups.into_iter().flat_map(|group| group.outlines).collect())
}

/// The borders of one area, open run or face, in the coordinates of a component. They have to be as they were when the
/// model looked at them.
pub(crate) fn outline(session: &mut Session, component: ComponentId, part: &Base) -> Result<Outline> {
    let (outline, home) = match *part.item() {
        Item::Area(id) => {
            let sketch = session.sketch(id.sketch)?;
            if sketch.version != id.version {
                return Err(Error::refused("the profile is out of date: its sketch changed"));
            }
            let (place, home) = (sketch.place, sketch.component);
            let areas = session.areas(id.sketch)?;
            let area = areas.get(id.index as usize).ok_or_else(|| Error::broken("there is no such area"))?;
            session.use_area(id)?;
            if area.place != Frame::WORLD {
                assume(session, "an area beside the plane of its sketch, in the plane of its curves");
            }
            if (area.place.z - Vec3::Z).length() > 1e-6 {
                assume(session, "the side to which an area across the plane of its sketch looks");
            }
            (Outline::new(place, area.clone()), home)
        }
        Item::Run(id, version, ref curves) => {
            let sketch = session.sketch(id)?;
            if sketch.version != version {
                return Err(Error::refused("the profile is out of date: its sketch changed"));
            }
            let border = run(session, &sketch.drawing, curves)?;
            let (place, home) = (sketch.place, sketch.component);
            let centre = border.first().map_or(place.origin, |(_, first)| place.point(first.start_point()));
            (Outline { place, borders: vec![border], centre }, home)
        }
        Item::Face(id, version, face) => {
            let body = session.body(id)?;
            if body.version != version {
                return Err(Error::refused("the face is out of date: its body changed"));
            }
            let home = body.component;
            let topology = session.topology(id)?;
            let (place, area) = session.kernel.area_of_face(&session.shapes, &topology, face)?;
            (Outline::new(place, area), home)
        }
        Item::SketchText(..) => return Err(part.missing("this feature from a text", "fusion")),
        _ => return Err(part.strange()),
    };
    outline.put(&session.between(home, part.through(), component)?)
}

/// The same outlines, with those that overlap or share a border as one.
pub(crate) fn joined(session: &Session, outlines: Vec<Outline>) -> Result<Vec<Outline>> {
    let [first, _, ..] = &outlines[..] else { return Ok(outlines) };
    let place = first.place;
    if outlines.iter().any(|outline| outline.place != place) {
        return Err(Error::missing("a taper on areas of several sketches or faces", "feature"));
    }
    let borders: Vec<Border> = outlines.into_iter().flat_map(|outline| outline.borders).collect();
    let areas = session.kernel.join_areas(&borders)?;
    Ok(areas.into_iter().map(|area| Outline::new(place, area)).collect())
}
