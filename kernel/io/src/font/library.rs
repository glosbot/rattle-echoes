// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::bytes::Bytes;
use super::face::{Face, Style, starts, style, tables};
use super::variation::Variation;
use super::{Error, Result, error};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// So many files are read at a time. Little of that is work: it is waiting for the disk, above all when Linux reads the
/// one of Windows, where each look can take some milliseconds and there are some hundred fonts.
const READERS: usize = 16;

/// The fonts of some folders, by family and style. It has read only their names so far.
///
/// A variable font answers for the styles that it names 'Bold', 'Italic' or 'Bold Italic' when no file of its own has that
/// style.
#[derive(Debug, Default)]
pub struct Library {
    /// By name 1, in small letters: what Windows and Fusion call the family.
    families: BTreeMap<String, Vec<Entry>>,
    /// By name 16, which answers only for a family that name 1 doesn't have.
    wide_families: BTreeMap<String, Vec<Entry>>,
    /// Files that look like fonts by their name and can't be read, with the reason.
    pub damaged: Vec<(PathBuf, Error)>,
}

#[derive(Clone, Debug)]
struct Entry {
    bold: bool,
    italic: bool,
    path: PathBuf,
    number: usize,
    /// The place on the axes of a variable font, none for the usual one.
    place: Vec<(String, f64)>,
}

/// What a file says about one face: its style, and the styles that its axes reach.
struct Found {
    style: Style,
    reached: Vec<Reached>,
}

struct Reached {
    bold: bool,
    italic: bool,
    place: Vec<(String, f64)>,
}

impl Library {
    /// Looks through the folders in this order, and through each by file name. The first file with a style wins. On
    /// Windows the folders are `%WINDIR%\Fonts` and `%LOCALAPPDATA%\Microsoft\Windows\Fonts`; one that doesn't exist is
    /// passed over.
    pub fn read(folders: &[PathBuf]) -> Result<Library> {
        let mut library = Library::default();
        // What variable fonts reach comes after all files, which win.
        let mut reached = Vec::new();
        for folder in folders {
            if !folder.is_dir() {
                continue;
            }
            let unreadable =
                |e: std::io::Error| Error::refused(format!("the font folder {} can't be read: {e}", folder.display()));
            let mut files = Vec::new();
            for entry in std::fs::read_dir(folder).map_err(unreadable)? {
                let path = entry.map_err(unreadable)?.path();
                let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase());
                if ending.is_some_and(|ending| ["ttf", "otf", "ttc", "otc"].contains(&ending.as_str())) {
                    files.push(path);
                }
            }
            files.sort();
            for (styles, path) in styles_of_all(&files).into_iter().zip(files) {
                match styles {
                    Ok(faces) => {
                        for (number, found) in faces.into_iter().enumerate() {
                            let Found { style, reached: more } = found;
                            for Reached { bold, italic, place } in more {
                                let style = Style { bold, italic, ..style.clone() };
                                reached.push((path.clone(), number, style, place));
                            }
                            library.add(&path, number, style, Vec::new());
                        }
                    }
                    Err(e) => library.damaged.push((path, e)),
                }
            }
        }
        for (path, number, style, place) in reached {
            library.add(&path, number, style, place);
        }
        Ok(library)
    }

    fn add(&mut self, path: &Path, number: usize, style: Style, place: Vec<(String, f64)>) {
        for (name, families) in [(style.family, &mut self.families), (style.wide_family, &mut self.wide_families)] {
            let Some(name) = name else { continue };
            let entries = families.entry(name.to_lowercase()).or_default();
            if !entries.iter().any(|entry| (entry.bold, entry.italic) == (style.bold, style.italic)) {
                let (bold, italic, path) = (style.bold, style.italic, path.to_path_buf());
                entries.push(Entry { bold, italic, path, number, place: place.clone() });
            }
        }
    }

    /// The families, in small letters and in order.
    pub fn families(&self) -> Vec<&str> {
        self.families.keys().map(|name| name.as_str()).collect()
    }

    /// The file of a face and its number in there. Large and small letters are the same in a family's name. Neither a
    /// missing family nor a missing style is replaced by another one, as other programs do it: both are a `Limit`.
    pub fn find(&self, family: &str, bold: bool, italic: bool) -> Result<(&Path, usize)> {
        let entry = self.entry(family, bold, italic)?;
        Ok((&entry.path, entry.number))
    }

    fn entry(&self, family: &str, bold: bool, italic: bool) -> Result<&Entry> {
        let name = family.to_lowercase();
        let Some(entries) = self.families.get(&name).or(self.wide_families.get(&name)) else {
            return Err(Error::limit(format!("the font '{family}' is not installed on this computer")));
        };
        for entry in entries {
            if (entry.bold, entry.italic) == (bold, italic) {
                return Ok(entry);
            }
        }
        let style = match (bold, italic) {
            (false, false) => "regular",
            (true, false) => "bold",
            (false, true) => "italic",
            (true, true) => "bold italic",
        };
        Err(Error::limit(format!("the font '{family}' has no {style} face")))
    }

    /// Reads a face from its file, at its place if it is one of a variable font. That takes a while, so keep it.
    pub fn face(&self, family: &str, bold: bool, italic: bool) -> Result<Face> {
        let Entry { path, number, place, .. } = self.entry(family, bold, italic)?;
        let data = std::fs::read(path).map_err(|e| in_file(path, &e.to_string()))?;
        let face = Face::read(data, *number).map_err(|e| in_file(path, &e.text))?;
        if place.is_empty() {
            return Ok(face);
        }
        let place: Vec<(&str, f64)> = place.iter().map(|(tag, value)| (tag.as_str(), *value)).collect();
        face.varied(&place).map_err(|e| in_file(path, &e.text))
    }
}

fn in_file(path: &Path, what: &str) -> Error {
    Error::refused(format!("{}: {what}", path.display()))
}

/// What `styles` says about each file, in their order.
fn styles_of_all(files: &[PathBuf]) -> Vec<Result<Vec<Found>>> {
    let mut found: Vec<_> = files.iter().map(|_| Ok(Vec::new())).collect();
    let share = files.len().div_ceil(READERS).max(1);
    std::thread::scope(|scope| {
        for (files, found) in files.chunks(share).zip(found.chunks_mut(share)) {
            scope.spawn(move || files.iter().zip(found).for_each(|(path, found)| *found = styles(path)));
        }
    });
    found
}

/// The style of each face in a file. It reads only the parts that say so, since font files can be large.
fn styles(path: &Path) -> Result<Vec<Found>> {
    let mut file = File::open(path).map_err(|e| Error::refused(e.to_string()))?;
    let size = file.metadata().map_err(|e| Error::refused(e.to_string()))?.len();
    // The list of faces of a collection and the list of tables of a face both fit in here.
    let start = piece(&mut file, size, 0, 4096)?;
    let mut out = Vec::new();
    for place in starts(Bytes::new(&start, "of faces"))? {
        let own;
        let data = if place == 0 {
            &start
        } else {
            own = piece(&mut file, size, place as u64, 4096)?;
            &own
        };
        let tables = tables(Bytes::new(data, "of tables"))?;
        let mut found = Vec::new();
        for (tag, name) in [(b"name", "name"), (b"OS/2", "OS/2")] {
            let Some(table) = tables.iter().find(|table| &table.tag == tag) else {
                return error(format!("the font is damaged: table '{name}' is missing"));
            };
            found.push(piece(&mut file, size, table.start as u64, table.length as u64)?);
        }
        let name = Bytes::new(&found[0], "name");
        let style = style(name, Bytes::new(&found[1], "OS/2"))?;
        let reached = match tables.iter().find(|table| &table.tag == b"fvar") {
            Some(table) => {
                let fvar = piece(&mut file, size, table.start as u64, table.length as u64)?;
                reached(&Variation::read(Bytes::new(&fvar, "fvar"), None, Some(name))?, &style)
            }
            None => Vec::new(),
        };
        out.push(Found { style, reached });
    }
    Ok(out)
}

/// The styles among the instances of a variable font. In a file of italic letters 'Bold' is bold and italic.
fn reached(variation: &Variation, own: &Style) -> Vec<Reached> {
    let mut out = Vec::new();
    for instance in &variation.instances {
        let (bold, italic) = match instance.name.as_deref().map(str::to_lowercase).as_deref() {
            Some("bold") => (true, own.italic),
            Some("italic") => (false, true),
            Some("bold italic") => (true, true),
            _ => continue,
        };
        let tags = variation.axes.iter().map(|axis| axis.tag.clone());
        out.push(Reached { bold, italic, place: tags.zip(instance.place.iter().copied()).collect() });
    }
    out
}

/// A part of a file, shorter where the file ends.
fn piece(file: &mut File, size: u64, start: u64, length: u64) -> Result<Vec<u8>> {
    let mut data = vec![0u8; length.min(size.saturating_sub(start)) as usize];
    file.seek(SeekFrom::Start(start)).map_err(|e| Error::refused(e.to_string()))?;
    file.read_exact(&mut data).map_err(|e| Error::refused(e.to_string()))?;
    Ok(data)
}
