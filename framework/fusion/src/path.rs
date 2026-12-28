// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Paths, and the outlines that a loft goes through and a sweep carries along.

use crate::base::class;
use crate::entity::{between, put, run, spot};
use crate::outline::{Outline, outline, parts};
use crate::table::table;
use crate::table::{Class, call_class};
use crate::{
    BASE, Base, ChainedCurveOptions, Collection, Error, Give, Item, Object, ObjectCollection, Result, SketchCurve, Take,
};
use design::ComponentId;
use geom::{Frame, Segment};
use num::Matrix;
use sketch::Border;

class!(
    /// Curves one after the other, for sweeps and planes. The first one says which way it goes.
    Path: Base, PATH
);

pub static PATH: Class = table!(
    fusion,
    "Path",
    Some(&BASE),
    &[call_class("create", &["curves", "chainOptions"], |_, _, a| Path::create(&a.at::<Base>(0)?, a.at(1)?).give())],
);

impl Path {
    /// One curve with those that hang together with it, or all curves of an `ObjectCollection` and no others.
    pub fn create(curves: &impl Object, chain_options: ChainedCurveOptions) -> Result<Path> {
        let curves = match ObjectCollection::cast(curves) {
            Some(list) => list.all()?,
            None => chain(curves.base(), chain_options)?,
        };
        let Some(first) = curves.first() else {
            return Err(Error::refused("a path needs a curve"));
        };
        let path: Path = first.other(Item::list(curves.iter().map(Object::as_value).collect()))?;
        if curves.len() > 1 {
            path.outline()?;
        }
        Ok(path)
    }

    fn curves(&self) -> Result<Vec<Base>> {
        self.list()?.borrow().iter().map(Base::take).collect()
    }

    /// Takes the coordinates of the component with its sketch to those of `home`.
    fn between(&self, home: ComponentId) -> Result<Matrix> {
        let curves = self.curves()?;
        let first = curves.first().ok_or_else(|| self.strange())?;
        if curves.iter().any(|curve| curve.through() != first.through()) {
            return Err(self.missing("a path of curves seen through different occurrences", "feature"));
        }
        between(first, home)
    }

    /// Its curves as one border, open or closed, on the plane of their sketch.
    fn outline(&self) -> Result<(Frame, Vec<Border>)> {
        let mut numbers = Vec::new();
        let mut sketch = None;
        for curve in self.curves()? {
            match *curve.item() {
                Item::SketchCurve(id, number) if sketch.is_none_or(|sketch| sketch == id) => {
                    sketch = Some(id);
                    numbers.push(number);
                }
                _ => return Err(self.missing("an outline or a chain of edges or of several sketches", "feature")),
            }
        }
        let sketch = sketch.ok_or_else(|| self.strange())?;
        self.app()?.read(|session| {
            let node = session.sketch(sketch)?;
            let borders = session.kernel.paths(&node.drawing, &numbers)?;
            if borders.len() > 1 {
                return Err(Error::refused("the curves of the path do not hang together"));
            }
            Ok((node.place, borders))
        })
    }
}

/// The curve, and after it the others of its chain.
fn chain(curve: &Base, options: ChainedCurveOptions) -> Result<Vec<Base>> {
    let mut curves = vec![curve.clone()];
    let tangent = match options {
        ChainedCurveOptions::noChainedCurves => return Ok(curves),
        ChainedCurveOptions::connectedChainedCurves => false,
        ChainedCurveOptions::tangentChainedCurves => true,
        _ => return Err(curve.missing("a path along the open edges of a surface", "feature")),
    };
    let Item::SketchCurve(sketch, number) = *curve.item() else {
        return Err(curve.missing(&format!("a chain that begins with a {}", curve.class().name), "feature"));
    };
    let found = curve.app()?.read(|session| session.kernel.chain(&session.sketch(sketch)?.drawing, number, tangent))?;
    for other in found.into_iter().filter(|other| *other != number) {
        curves.push(curve.other::<SketchCurve>(Item::SketchCurve(sketch, other))?.base().clone());
    }
    Ok(curves)
}

/// A curve of a sketch, an edge or a path: pieces that follow each other, in the coordinates of the component.
pub(crate) fn way(entity: &Base, home: ComponentId) -> Result<Vec<Segment>> {
    let Some(path) = Path::cast(entity) else {
        return run(entity, home);
    };
    if let [curve] = &path.curves()?[..] {
        return run(curve, home);
    }
    let (frame, borders) = path.outline()?;
    let Frame { origin, x, y, z } = put(&frame, &path.between(home)?)?;
    let place = Matrix { x, y, z, origin };
    let moved = borders.iter().flatten().map(|(_, piece)| piece.moved(&place));
    moved.collect::<Option<_>>().ok_or_else(|| Error::broken("a path cannot be moved into the component of its sketch"))
}

/// What a section of a loft or the profile of a sweep stands for: areas and flat faces, a path, or a point, which is
/// an outline without borders.
pub(crate) fn outlines(entity: &Base, home: ComponentId) -> Result<Vec<(Frame, Vec<Border>)>> {
    if matches!(entity.item(), Item::SketchPoint(..) | Item::ConstructionPoint(_)) {
        return Ok(vec![(Frame { origin: spot(entity, home)?, ..Frame::WORLD }, Vec::new())]);
    }
    if let Some(path) = Path::cast(entity) {
        let (frame, borders) = path.outline()?;
        return Ok(vec![(put(&frame, &path.between(home)?)?, borders)]);
    }
    let parts = parts(entity)?;
    parts[0].app()?.change(|session| {
        parts
            .iter()
            .map(|part| {
                let Outline { place, borders, .. } = outline(session, home, part)?;
                Ok((place, borders))
            })
            .collect()
    })
}
