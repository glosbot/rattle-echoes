// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::Stored;
use crate::{Assembly, Error, Item, Look, Part, Scene};
use body::Topology;

/// The looks of a body at one of its places.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worn {
    /// Its number in the list of looks.
    pub look: Option<usize>,
    /// Faces with a look of their own: the number of the face in `body::Topology`, and that of the look.
    pub faces: Vec<(u32, usize)>,
}

/// A scene, and what the store and `step::assembly` take beside it.
#[derive(Clone, Debug)]
pub struct Dressed<'a> {
    /// The bodies with their looks. One that wears two looks is there as two parts.
    pub scene: Scene<'a>,
    /// The faces and edges of each part.
    pub topologies: Vec<Option<&'a Topology>>,
    /// The components of the document, where it has some.
    pub assembly: Option<Assembly>,
}

impl Stored {
    /// The scene with other looks, for a program in which these change while the bodies stay.
    ///
    /// `worn` has an entry for each item. An item with `None` is left out, such as a hidden body, and with it the
    /// components of which nothing is left. An error when there is another number of entries than of items, or when the
    /// store was changed after `read` and no longer holds together.
    pub fn dressed(&self, looks: Vec<Look>, worn: &[Option<Worn>]) -> Result<Dressed<'_>, Error> {
        self.check()?;
        if worn.len() != self.items.len() {
            let message = format!("{} places, and looks for {}", self.items.len(), worn.len());
            return Err(Error::new(&*self.name, message));
        }
        let mut parts: Vec<Part> = Vec::new();
        let mut topologies = Vec::new();
        let mut items = Vec::new();
        // The parts that each body has become
        let mut made: Vec<Vec<usize>> = vec![Vec::new(); self.parts.len()];
        for (item, worn) in self.items.iter().zip(worn) {
            let Some(Worn { look, faces }) = worn else {
                continue;
            };
            let same = |number: &&usize| (&parts[**number].look, &parts[**number].faces) == (look, faces);
            let known = made[item.part].iter().find(same).copied();
            let part = known.unwrap_or(parts.len());
            if known.is_none() {
                let stored = &self.parts[item.part];
                parts.push(Part { name: &stored.name, body: &stored.body, look: *look, faces: faces.clone() });
                topologies.push(stored.topology.as_ref());
                made[item.part].push(part);
            }
            items.push(Item { name: &item.name, part, place: item.place });
        }
        let kept: Vec<bool> = worn.iter().map(Option::is_some).collect();
        Ok(Dressed {
            scene: Scene { name: &self.name, program: &self.program, shapes: &self.shapes, looks, parts, items },
            topologies,
            assembly: self.assembly.as_ref().map(|assembly| assembly.only(&kept)),
        })
    }
}
