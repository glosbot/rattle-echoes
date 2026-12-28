// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The components of a document, and how they stand in each other.

use crate::{Error, Scene};
use num::{Matrix, Vec3};

/// The tree of a document, for the formats that can hold one: to which component each item of a [`Scene`] belongs.
///
/// A component can stand in many places, and what is inside it then does so as well. Every time is a [`Use`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Assembly {
    /// The components by their names. Two of them can have the same one.
    pub components: Vec<String>,
    /// The first is the document itself.
    pub uses: Vec<Use>,
    /// For each item of the scene the number of the use whose component has the body.
    pub items: Vec<usize>,
}

/// A component in one of its places.
#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    /// The name of this use, such as "lid:2". That of the first is written nowhere.
    pub name: String,
    /// Its number in `Assembly::components`.
    pub component: usize,
    /// The number of the use in which it stands, which comes earlier in the list. The first has none, all others do.
    pub around: Option<usize>,
    /// From the coordinates of the component to those of the one around it. The first stays where it is.
    pub place: Matrix,
}

impl Assembly {
    /// A document with nothing in it.
    pub fn new(name: impl Into<String>) -> Assembly {
        let document = Use { name: String::new(), component: 0, around: None, place: Matrix::IDENTITY };
        Assembly { components: vec![name.into()], uses: vec![document], items: Vec::new() }
    }

    /// Everything that the writers rely on. The scene has passed its own check already.
    pub(crate) fn check(&self, scene: &Scene) -> Result<(), Error> {
        // From the coordinates of each use to those of the document
        let mut places: Vec<Matrix> = Vec::with_capacity(self.uses.len());
        for (number, one) in self.uses.iter().enumerate() {
            let wrong = |message| Err(Error::new(format!("component {number}, {}", one.name), message));
            if one.component >= self.components.len() {
                return wrong("it has a number that is not there");
            }
            if !corners(&one.place).iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
                return wrong("its place is not made of numbers");
            }
            places.push(match one.around {
                None if number == 0 && one.place == Matrix::IDENTITY => one.place,
                Some(around) if around < number => one.place.then(&places[around]),
                _ => return wrong("it stands in none that comes before it, and is not an unmoved first one"),
            });
        }
        if self.items.len() != scene.items.len() {
            let message = format!("{} places, and components for {}", scene.items.len(), self.items.len());
            return Err(Error::new(scene.name, message));
        }
        for (number, (item, component)) in scene.items.iter().zip(&self.items).enumerate() {
            let wrong = |message| Err(Error::new(format!("place {number}, {}", item.name), message));
            let Some(place) = places.get(*component) else {
                return wrong("it belongs to a component that is not there");
            };
            let pairs = corners(place).into_iter().zip(corners(&item.place.unwrap_or(Matrix::IDENTITY)));
            // Several matrices one after the other lose the last digits
            if !pairs.into_iter().all(|(a, b)| (a - b).length() <= 1e-9 * (1.0 + a.length())) {
                return wrong("it stands elsewhere than its component");
            }
        }
        Ok(())
    }

    /// The same without some of the items, `kept` has an entry for each, and without the components of which nothing is
    /// left. A component that had no body before stays. It has passed its check already.
    pub(crate) fn only(&self, kept: &[bool]) -> Assembly {
        // How many bodies there were and are, with those of everything inside
        let mut counts = vec![[0, 0]; self.uses.len()];
        for (component, kept) in self.items.iter().zip(kept) {
            counts[*component][0] += 1;
            counts[*component][1] += usize::from(*kept);
        }
        for (number, one) in self.uses.iter().enumerate().rev() {
            if let Some(around) = one.around {
                let [were, are] = counts[number];
                counts[around][0] += were;
                counts[around][1] += are;
            }
        }
        // The new numbers of the uses that stay
        let mut numbers: Vec<Option<usize>> = Vec::with_capacity(self.uses.len());
        let mut left = Assembly { components: self.components.clone(), ..Assembly::default() };
        for (one, [were, are]) in self.uses.iter().zip(counts) {
            let around = one.around.map(|around| numbers[around]);
            let stays = around.is_none() || (around != Some(None) && (are > 0 || were == 0));
            numbers.push(stays.then_some(left.uses.len()));
            if stays {
                left.uses.push(Use { around: around.flatten(), ..one.clone() });
            }
        }
        let items = self.items.iter().zip(kept).filter(|(_, kept)| **kept);
        left.items = items.filter_map(|(component, _)| numbers[*component]).collect();
        left
    }
}

fn corners(Matrix { x, y, z, origin }: &Matrix) -> [Vec3; 4] {
    [*x, *y, *z, *origin]
}
