// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body and the exact surfaces it lies on.

use crate::Mesh;
use crate::known::Known;
use geom::{Segment, Surface};
use std::collections::BTreeMap;

/// From so many surfaces on it is quicker to sort the table first than to go through all of it for each of them.
const MANY: usize = 16;

/// A solid or a surface body.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    /// Its triangles. An empty body has none.
    pub mesh: Mesh,
    /// A solid is closed. A surface body is open: it can be moved, thickened and used to split, never joined.
    pub solid: bool,
}

/// The exact surfaces of a design, and the curves where two of them touch. Every body of the design counts on this one
/// table, so a cut need not carry anything along but the numbers in its mesh.
#[derive(Clone, Debug, Default)]
pub struct Shapes {
    /// The surfaces. `Mesh::surfaces` holds places in this list.
    pub surfaces: Vec<Surface>,
    /// The curves that cannot be computed from the surfaces.
    pub borders: Vec<Border>,
}

/// Where two surfaces touch without crossing (the edge of a fillet), nobody can find the border afterwards. So the
/// step that makes such a surface stores it. Two surfaces from a file that do not quite meet have one, too.
#[derive(Clone, Debug, PartialEq)]
pub struct Border {
    /// The numbers of the two surfaces, the smaller one first. The free border of a surface body has the number of its
    /// one surface twice; only a spline needs to be stored, other curves are found from the triangles.
    pub surfaces: [u32; 2],
    /// Where they touch, within 1e-6 mm. Between surfaces from a file that is less exact there can be a gap; it is the
    /// curve of the file then.
    pub curve: Segment,
}

impl Shapes {
    /// The number of a surface. One that is there already keeps its number.
    ///
    /// Two surfaces that agree within 1e-6 mm are one entry; `Surface::same` says exactly when. The entry keeps the
    /// frame of the surface that came first: where u and v begin and to which side the normal points can differ from
    /// what was asked for, so whoever needs them takes the surface from the table. A flat spline surface becomes a
    /// plane.
    ///
    /// Several entries can agree with one surface when they lie more than 1e-6 mm from each other but not from it. Then
    /// the nearest one counts, and of equally near ones the first. Only such chains make it depend on the order in
    /// which the surfaces came which of them are one; otherwise the order decides about the numbers and about the last
    /// digits of what is stored, and about nothing else.
    pub fn number(&mut self, surface: Surface) -> u32 {
        self.enter(surface.plain(), None)
    }

    /// The numbers of many surfaces, the same as from `number` for one after the other. Its time grows with the length of
    /// the table and of the list, and not with one times the other.
    pub fn numbers(&mut self, surfaces: impl IntoIterator<Item = Surface>) -> Vec<u32> {
        let surfaces: Vec<Surface> = surfaces.into_iter().collect();
        if surfaces.len() < MANY {
            return surfaces.into_iter().map(|surface| self.number(surface)).collect();
        }
        let mut known = Known::default();
        for (number, surface) in (0..).zip(&self.surfaces) {
            known.add(surface, number);
        }
        let mut numbers = Vec::with_capacity(surfaces.len());
        for surface in surfaces {
            let (surface, before) = (surface.plain(), self.surfaces.len());
            let number = self.enter(surface, Some(&known));
            if self.surfaces.len() > before {
                known.add(&self.surfaces[before], number);
            }
            numbers.push(number);
        }
        numbers
    }

    /// Keeps borders, each once. Its time grows with the number of all borders, and not with its square.
    pub fn store(&mut self, borders: impl IntoIterator<Item = Border>) {
        let mut borders = borders.into_iter().peekable();
        if borders.peek().is_none() {
            return;
        }
        let mut beside: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
        for (place, border) in self.borders.iter().enumerate() {
            beside.entry(border.surfaces).or_default().push(place);
        }
        for border in borders {
            let own = beside.entry(border.surfaces).or_default();
            if !own.iter().any(|&place| self.borders[place] == border) {
                own.push(self.borders.len());
                self.borders.push(border);
            }
        }
    }

    /// The place of a surface that is plain already, a new one if no entry is the same. `known` says which ones to ask.
    fn enter(&mut self, surface: Surface, known: Option<&Known>) -> u32 {
        let mut nearest: Option<(f64, usize)> = None;
        let mut ask = |number: usize| {
            if let Some(gap) = self.surfaces[number].same(&surface)
                && nearest.is_none_or(|(least, _)| gap < least)
            {
                nearest = Some((gap, number));
            }
        };
        match known.and_then(|known| known.like(&surface)) {
            Some(few) => few.into_iter().for_each(|number| ask(number as usize)),
            None => (0..self.surfaces.len()).for_each(ask),
        }
        let number = nearest.map(|(_, number)| number).unwrap_or_else(|| {
            self.surfaces.push(surface);
            self.surfaces.len() - 1
        });
        number as u32
    }
}
