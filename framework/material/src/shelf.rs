// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::entry::{Entry, Form};
use crate::error::{Error, Why};
use crate::look::Look;

/// What the id of a built-in entry ends in while an own entry has the same id.
pub(crate) const LIBRARY: &str = "_library";

/// What the id of a look or a material ends in that a design has made. No entry has such an id, so the two never meet.
pub(crate) const MODEL: &str = "_model";

/// All materials, or all looks: the built-in ones, which never change, and the user's own.
///
/// A later library may bring an id or a name that an own entry has already. Then both stay. The documents of the user
/// mean the own one, so it keeps the id and is found first, and the built-in one is found with "_library" behind its id.
#[derive(Clone, Debug)]
pub struct Shelf<E> {
    items: Vec<Item<E>>,
    favourites: Vec<String>,
    /// One more with every change that the user makes.
    pub(crate) revision: i64,
}

#[derive(Clone, Debug)]
struct Item<E> {
    entry: E,
    built_in: bool,
}

impl<E: Entry> Shelf<E> {
    pub(crate) fn new() -> Shelf<E> {
        Shelf { items: Vec::new(), favourites: Vec::new(), revision: 1 }
    }

    pub(crate) fn add(&mut self, entry: E, built_in: bool) {
        self.items.push(Item { entry, built_in });
    }

    fn place(&self, id: &str) -> Result<usize, Error> {
        let at = |id: &str| self.items.iter().position(|item| item.entry.head().id == id);
        let found = at(id).or_else(|| at(id.strip_suffix(LIBRARY)?).filter(|at| self.items[*at].built_in));
        found.ok_or_else(|| Error::new(Why::Missing, format!("there is no {} {id:?}", E::kind())))
    }

    /// The place of an entry that may be changed.
    fn own_place(&self, id: &str) -> Result<usize, Error> {
        let at = self.place(id)?;
        if self.items[at].built_in {
            let fault = format!("the {} {id:?} is built in and cannot be changed; duplicate it first", E::kind());
            return Err(Error::new(Why::BuiltIn, fault));
        }
        Ok(at)
    }

    /// Every entry, in the order of the files, those of the user behind those of the library.
    pub fn all(&self) -> impl Iterator<Item = &E> {
        self.items.iter().map(|item| &item.entry)
    }

    /// The user's own entries.
    pub fn own(&self) -> impl Iterator<Item = &E> {
        self.those(false)
    }

    fn those(&self, built_in: bool) -> impl Iterator<Item = &E> {
        self.items.iter().filter(move |item| item.built_in == built_in).map(|item| &item.entry)
    }

    /// The user's own entries before those of the library.
    fn own_first(&self) -> impl Iterator<Item = &E> {
        self.those(false).chain(self.those(true))
    }

    pub(crate) fn built_in_mut(&mut self) -> impl Iterator<Item = &mut E> {
        self.items.iter_mut().filter(|item| item.built_in).map(|item| &mut item.entry)
    }

    /// The entry with this id. When the user and the library have one each, it is the user's.
    pub fn find(&self, id: &str) -> Result<&E, Error> {
        Ok(&self.items[self.place(id)?].entry)
    }

    /// An entry that may be changed.
    pub(crate) fn own_entry(&self, id: &str) -> Result<&E, Error> {
        Ok(&self.items[self.own_place(id)?].entry)
    }

    /// Every entry with what the library knows about it.
    pub(crate) fn answers(&self) -> impl Iterator<Item = (&E, Form)> {
        self.items.iter().map(|item| self.answer_of(item))
    }

    /// The same for one entry.
    pub(crate) fn answer(&self, id: &str) -> Result<(&E, Form), Error> {
        Ok(self.answer_of(&self.items[self.place(id)?]))
    }

    fn answer_of<'s>(&self, item: &'s Item<E>) -> (&'s E, Form) {
        let id = &item.entry.head().id;
        let shared = !item.built_in && self.is_shared(id);
        (&item.entry, Form::Answer { built_in: item.built_in, favourite: self.favourites.contains(id), shared })
    }

    /// Whether the entry belongs to the library, so that nobody can change it.
    pub fn is_built_in(&self, id: &str) -> Result<bool, Error> {
        Ok(self.items[self.place(id)?].built_in)
    }

    /// Finds by the name that people see. Capital letters do not count.
    pub fn by_name(&self, name: &str) -> Option<&E> {
        self.own_first().find(|entry| same(&entry.head().name, name))
    }

    /// Finds by a name that Fusion or a design uses. Capital letters count, as in Fusion. A full name wins
    /// over one that ends in `*`, and of those the longest wins.
    pub fn by_fusion_name(&self, name: &str) -> Option<&E> {
        let full = self.own_first().find(|entry| entry.head().names().any(|other| other == name));
        full.or_else(|| {
            let mut best: Option<(usize, &E)> = None;
            for entry in self.own_first() {
                for start in entry.head().names().filter_map(|other| other.strip_suffix('*')) {
                    if name.starts_with(start) && best.is_none_or(|(length, _)| start.len() > length) {
                        best = Some((start.len(), entry));
                    }
                }
            }
            best.map(|(_, entry)| entry)
        })
    }

    /// The entries that have every one of the words in a name, the category or the id. Those whose own name has them all
    /// come first. No word finds everything.
    pub fn search(&self, words: &str) -> Vec<&E> {
        let words: Vec<String> = words.split_whitespace().map(|word| word.to_lowercase()).collect();
        let has_all = |text: &str| words.iter().all(|word| text.contains(word.as_str()));
        let (mut first, mut second) = (Vec::new(), Vec::new());
        for entry in self.all() {
            let head = entry.head();
            let name = head.name.to_lowercase();
            let mut text = format!("{name}\n{}\n{}", head.category, head.id);
            for other in head.names() {
                text.push('\n');
                text.push_str(other);
            }
            if has_all(&name) {
                first.push(entry);
            } else if has_all(&text.to_lowercase()) {
                second.push(entry);
            }
        }
        first.extend(second);
        first
    }

    /// Every category in the order of the alphabet, with the number of its entries. "metal" counts those of
    /// "metal/titanium" too.
    pub fn categories(&self) -> Vec<(String, usize)> {
        let mut found: Vec<(String, usize)> = Vec::new();
        for entry in self.all() {
            let category = &entry.head().category;
            let ends = category.match_indices('/').map(|(end, _)| end).chain([category.len()]);
            for part in ends.map(|end| &category[..end]) {
                match found.iter_mut().find(|(name, _)| name == part) {
                    Some((_, count)) => *count += 1,
                    None => found.push((part.to_string(), 1)),
                }
            }
        }
        found.sort();
        found
    }

    /// The entries of a category and of those below it.
    pub fn in_category(&self, category: &str) -> Vec<&E> {
        let below = format!("{category}/");
        self.all()
            .filter(|entry| entry.head().category == category || entry.head().category.starts_with(&below))
            .collect()
    }

    /// Makes an own copy and returns its id. The names in Fusion and in designs stay with the original, so that a name always
    /// leads to one entry.
    pub fn duplicate(&mut self, id: &str, name: &str) -> Result<String, Error> {
        let mut copy = self.find(id)?.clone();
        let head = copy.head_mut();
        head.id = self.free_id(name);
        head.name = name.to_string();
        head.fusion_names.clear();
        head.design_names.clear();
        let id = head.id.clone();
        self.put_new(copy)?;
        Ok(id)
    }

    /// Adds an own entry whose id is free.
    pub(crate) fn put_new(&mut self, entry: E) -> Result<(), Error> {
        Error::unless_empty(Why::Wrong, entry.check())?;
        Error::unless_empty(Why::Taken, self.taken_names(&entry))?;
        self.add(entry, false);
        Ok(())
    }

    /// Gives an own entry another name. Its id stays, so documents still find it.
    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), Error> {
        let mut entry = self.items[self.own_place(id)?].entry.clone();
        entry.head_mut().name = name.to_string();
        self.put(entry)
    }

    /// Replaces the own entry that has the same id. Names that it already shared with a built-in entry may stay.
    pub(crate) fn put(&mut self, entry: E) -> Result<(), Error> {
        let at = self.own_place(&entry.head().id)?;
        Error::unless_empty(Why::Wrong, entry.check())?;
        let mut taken = self.taken_names(&entry);
        let before = self.taken_names(&self.items[at].entry);
        taken.retain(|fault| !before.contains(fault));
        Error::unless_empty(Why::Taken, taken)?;
        self.items[at].entry = entry;
        Ok(())
    }

    pub(crate) fn remove(&mut self, id: &str) -> Result<(), Error> {
        let at = self.own_place(id)?;
        self.items.remove(at);
        self.favourites.retain(|other| other != id);
        Ok(())
    }

    /// The names of an entry that another one has already. An entry with the same id does not count.
    fn taken_names(&self, entry: &E) -> Vec<String> {
        let others = self.all().filter(|other| other.head().id != entry.head().id);
        others.flat_map(|other| same_names(entry, other)).collect()
    }

    /// What two entries of the library's own files, or two of the user's, may not have in common.
    pub(crate) fn clashes(&self, entry: &E, built_in: bool) -> Vec<String> {
        let mut faults: Vec<String> = self.those(built_in).flat_map(|other| same_names(entry, other)).collect();
        if self.those(built_in).any(|other| other.head().id == entry.head().id) {
            faults.push("its id comes twice".to_string());
        }
        faults
    }

    /// What the user should know about each own entry that has something in common with a built-in one.
    pub(crate) fn shared(&self) -> Vec<String> {
        let mut found = Vec::new();
        for entry in self.own() {
            let id = &entry.head().id;
            let library = format!("{id}{LIBRARY}");
            let mut shared: Vec<String> = self.those(true).flat_map(|other| same_names(entry, other)).collect();
            if self.those(true).any(|other| other.head().id == library) {
                shared.push(format!("the library has the id {id:?} too; its entry is found as {library:?}"));
            }
            if !shared.is_empty() {
                found.push(format!("your own {} {:?}: {}", E::kind(), entry.head().name, shared.join("; ")));
            }
        }
        found
    }

    /// Whether an own entry shares its id or a name with a built-in one.
    pub fn is_shared(&self, id: &str) -> bool {
        let Some(entry) = self.own().find(|entry| entry.head().id == id) else { return false };
        let library = format!("{id}{LIBRARY}");
        self.those(true).any(|other| other.head().id == library || !same_names(entry, other).is_empty())
    }

    /// Gives every built-in entry its own id back, or the longer one if the user has that id. Returns the old and the new
    /// id of each one that changed.
    pub(crate) fn settle(&mut self) -> Vec<(String, String)> {
        let own: Vec<String> = self.own().map(|entry| entry.head().id.clone()).collect();
        let mut changed = Vec::new();
        for entry in self.built_in_mut() {
            let id = &mut entry.head_mut().id;
            let short = id.strip_suffix(LIBRARY).unwrap_or(id).to_string();
            let new = if own.contains(&short) { format!("{short}{LIBRARY}") } else { short };
            if new != *id {
                changed.push((std::mem::replace(id, new.clone()), new));
            }
        }
        // A favourite "x" is the user's own. A favourite "x_library" follows its entry.
        for (old, new) in changed.iter().filter(|(old, _)| old.ends_with(LIBRARY)) {
            for favourite in self.favourites.iter_mut().filter(|id| *id == old) {
                *favourite = new.clone();
            }
        }
        changed
    }

    /// An id that no entry has yet, made from a name.
    pub(crate) fn free_id(&self, name: &str) -> String {
        let is_taken = |id: &str| self.place(id).is_ok() || self.all().any(|entry| entry.head().name == id);
        first_free(&id_of(name).unwrap_or_else(|| E::kind().to_string()), "-", is_taken)
    }

    /// A name that no entry has yet: the given one, or with a number behind it.
    pub(crate) fn free_name(&self, name: &str) -> String {
        first_free(name, " ", |name| self.by_name(name).is_some() || self.place(name).is_ok())
    }

    /// The ids of the entries that the user has marked, in the order in which that was done.
    pub fn favourites(&self) -> &[String] {
        &self.favourites
    }

    pub(crate) fn set_favourite(&mut self, id: &str, favourite: bool) -> Result<(), Error> {
        let id = self.items[self.place(id)?].entry.head().id.clone();
        self.favourites.retain(|other| *other != id);
        if favourite {
            self.favourites.push(id);
        }
        Ok(())
    }

    /// Takes favourites as they are in the user's file, even if one of them is gone.
    pub(crate) fn set_favourites(&mut self, ids: Vec<String>) {
        self.favourites = ids;
    }

    pub(crate) fn lost_favourites(&self) -> impl Iterator<Item = &String> {
        self.favourites.iter().filter(|id| self.place(id).is_err())
    }

    /// The entries that a document uses, each once and in the order of the library. `ids` are all the ids that it names.
    pub fn in_document(&self, ids: &[&str]) -> Result<Vec<&E>, Error> {
        let mut places = Vec::new();
        for id in ids {
            places.push(self.place(id)?);
        }
        let named = self.items.iter().enumerate().filter(|(at, _)| places.contains(at));
        Ok(named.map(|(_, item)| &item.entry).collect())
    }
}

impl Shelf<Look> {
    /// Does what designs do with Fusion's looks: takes the first whose name in Fusion contains the first word, or else the
    /// second word, and so on. Capital letters do not count. A word that is in no name is looked up in `search_words`.
    pub fn containing(&self, words: &[&str]) -> Option<&Look> {
        words.iter().find_map(|word| {
            let word = word.to_lowercase();
            let by_name =
                self.all().find(|look| look.head.fusion_names.iter().any(|name| name.to_lowercase().contains(&word)));
            by_name
                .or_else(|| self.all().find(|look| look.search_words.iter().any(|other| other.to_lowercase() == word)))
        })
    }
}

/// The names that belong to both. The older documents of this program name a material by its id or by its name, so the
/// name of one may not be the id of another either.
fn same_names<E: Entry>(entry: &E, other: &E) -> Vec<String> {
    let (kind, head, other) = (E::kind(), entry.head(), other.head());
    let mut faults = Vec::new();
    if other.id != head.id && (other.id == head.name || other.name == head.id) {
        faults.push(format!("the id of one is the name of the other: {kind} {:?} and {kind} {:?}", head.id, other.id));
    }
    if same(&other.name, &head.name) {
        faults.push(format!("{kind} {:?} already has the name {:?}", other.id, head.name));
    }
    for name in head.names().filter(|name| other.names().any(|taken| taken == *name)) {
        faults.push(format!("{kind} {:?} already stands for {name:?}", other.id));
    }
    faults
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The small letters and digits of a name, with a - for everything between them. Nothing when it has none.
pub(crate) fn id_of(name: &str) -> Option<String> {
    let mut id = String::new();
    for c in name.to_lowercase().chars() {
        match c {
            'a'..='z' | '0'..='9' => id.push(c),
            'ä' | 'à' | 'á' | 'â' | 'å' => id.push('a'),
            'è' | 'é' | 'ê' | 'ë' => id.push('e'),
            'ö' | 'ò' | 'ó' | 'ô' | 'ø' => id.push('o'),
            'ü' | 'ù' | 'ú' | 'û' => id.push('u'),
            'ß' => id.push_str("ss"),
            _ if !id.is_empty() && !id.ends_with('-') => id.push('-'),
            _ => {}
        }
    }
    let id = id.trim_end_matches('-');
    (!id.is_empty()).then(|| id.to_string())
}

/// `start`, or the first of `start` with 2, 3 and so on behind it that is not taken.
pub(crate) fn first_free(start: &str, between: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = start.to_string();
    let mut number = 2;
    while taken(&name) {
        name = format!("{start}{between}{number}");
        number += 1;
    }
    name
}
