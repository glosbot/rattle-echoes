// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body and the exact surfaces it lies on.

use crate::Mesh;
use geom::{Segment, Surface};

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
        let surface = surface.plain();
        let mut nearest: Option<(f64, usize)> = None;
        for (number, known) in self.surfaces.iter().enumerate() {
            if let Some(gap) = known.same(&surface)
                && nearest.is_none_or(|(least, _)| gap < least)
            {
                nearest = Some((gap, number));
            }
        }
        let number = nearest.map(|(_, number)| number).unwrap_or_else(|| {
            self.surfaces.push(surface);
            self.surfaces.len() - 1
        });
        number as u32
    }
}
