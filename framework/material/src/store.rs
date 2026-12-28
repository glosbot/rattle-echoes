// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The user's files and what a web service answers from them: three lists that are read and changed one request at a time.

use crate::change;
use crate::entry::Stored;
use crate::error::{Error, Why};
use crate::layout::lay_out;
use crate::library::{self, Library};
use crate::look::Look;
use crate::material::Material;
use crate::old;
use crate::stock::Stock;
use io::json::Json;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// The three lists.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum List {
    /// The materials of the library and the user's own.
    Materials,
    /// The looks of the library and the user's own.
    Looks,
    /// What the user has on the shelf. It is private.
    Stock,
}

/// The answer to a request. The body holds private things when the list is the stock, so it belongs in no log.
#[derive(Clone, PartialEq)]
pub struct Answer {
    /// The status of HTTP: 200, or that of the error.
    pub status: u16,
    /// JSON: the whole list, or the error.
    pub body: String,
}

/// The library with the user's own files: `materials.json`, `looks.json` and `stock.json`. Only one `Store` may be open
/// for a folder at a time.
pub struct Store {
    library: Library,
    /// A fault in the file of the stock keeps nobody from using materials.
    stock: Result<Stock, Error>,
    documents: PathBuf,
    exports: PathBuf,
}

const STOCK: &str = "stock.json";
/// The folder beside the library with what a new user has as own entries, until the first change.
const START: &str = "start";
/// The folder for what the user has changed or removed. Stock never goes there.
const ARCHIVE: &str = "archive";

impl Store {
    /// `built_in` is the folder of the library, `documents` the one with the user's files, `exports` the one for exports.
    /// The last two need not exist yet. A user without a `materials.json` starts with that of the folder `start`
    /// beside the library, or with none if there is no such file.
    pub fn open(built_in: &Path, documents: &Path, exports: &Path) -> Result<Store, Error> {
        let materials = match read(&documents.join(library::own_file::<Material>()))? {
            Some(text) => Some(text),
            None => read(&built_in.with_file_name(START).join(library::own_file::<Material>()))?,
        };
        let looks = read(&documents.join(library::own_file::<Look>()))?;
        Ok(Store {
            library: Library::open(built_in, materials.as_deref(), looks.as_deref())?,
            stock: read(&documents.join(STOCK)).and_then(|text| Stock::read(text.as_deref())),
            documents: documents.to_path_buf(),
            exports: exports.to_path_buf(),
        })
    }

    /// The materials and looks as they are now.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Answers a `GET`.
    pub fn get(&self, list: List) -> Answer {
        self.answer(list, Ok(None))
    }

    /// Answers a `POST`: does one change, saves it and gives the whole list. `in_use` are the ids that documents name: of
    /// materials if the list is `Materials`, of looks if it is `Looks`. These cannot be removed.
    pub fn post(&mut self, list: List, body: &str, in_use: &[&str]) -> Answer {
        let done = match Json::read(body.as_bytes()) {
            // Even a wrong text may have the stock in it.
            Err(_) => Err(Error::new(Why::Json, "the request is not JSON")),
            Ok(request) => match list {
                List::Materials => self.change::<Material>(request, in_use),
                List::Looks => self.change::<Look>(request, in_use),
                List::Stock => self.change_stock(request),
            },
        };
        self.answer(list, done)
    }

    fn answer(&self, list: List, done: Result<Option<String>, Error>) -> Answer {
        let answer = done.and_then(|exported| {
            let body = match list {
                List::Materials => change::answer::<Material>(&self.library, exported),
                List::Looks => change::answer::<Look>(&self.library, exported),
                List::Stock => self.stock.as_ref().map_err(|error| error.clone())?.answer(),
            };
            Ok(Answer { status: 200, body: lay_out(&body) })
        });
        answer.unwrap_or_else(|error| {
            let (status, body) = error.answer(match list {
                List::Materials => "material",
                List::Looks => "look",
                List::Stock => "stock",
            });
            Answer { status, body }
        })
    }

    fn change<E: Stored>(&mut self, request: Json, in_use: &[&str]) -> Result<Option<String>, Error> {
        let mut in_use: Vec<String> = in_use.iter().map(|id| id.to_string()).collect();
        if let Ok(stock) = &self.stock {
            in_use.extend(if E::list() == "looks" { stock.looks() } else { stock.materials() });
        }
        let mut library = self.library.clone();
        if let Some(text) = change::change::<E>(&mut library, request, &in_use)? {
            return write_new(&self.exports, E::list(), &text).map(Some);
        }
        let file = self.documents.join(library::own_file::<E>());
        self.keep_old(&file)?;
        self.keep_entries::<E>(&library)?;
        let mut files = vec![(file, library::own_text::<E>(&library))];
        // An import of materials can bring looks along.
        if E::list() != "looks" && library.looks.revision != self.library.looks.revision {
            files.insert(0, (self.documents.join(library::own_file::<Look>()), library::own_text::<Look>(&library)));
        }
        save(&files)?;
        self.library = library;
        Ok(None)
    }

    fn change_stock(&mut self, request: Json) -> Result<Option<String>, Error> {
        let stock = self.stock.as_ref().map_err(|error| error.clone())?.change(request, &self.library)?;
        save(&[(self.documents.join(STOCK), stock.write())])?;
        self.stock = Ok(stock);
        Ok(None)
    }

    /// Before an own entry changes or goes, it is written into the archive, with the revision of the list it was in.
    fn keep_entries<E: Stored>(&self, after: &Library) -> Result<(), Error> {
        let shelf = E::shelf(&self.library);
        for entry in shelf.own().filter(|entry| !E::shelf(after).own().any(|other| other == *entry)) {
            let name = format!("{}-{}-{}", E::kind(), entry.head().id, shelf.revision);
            write_new(&self.documents.join(ARCHIVE), &name, &library::text_of(entry))?;
        }
        Ok(())
    }

    /// Before a list of the former form is written over, it goes into the archive.
    fn keep_old(&self, file: &Path) -> Result<(), Error> {
        let copy = self.documents.join(ARCHIVE).join("materials-before-1.2.json");
        match read(file)? {
            Some(text) if !copy.exists() && Json::read(text.as_bytes()).is_ok_and(|value| old::is_old(&value)) => {
                save(&[(copy, text)])
            }
            _ => Ok(()),
        }
    }
}

/// The text of a file, or nothing if there is no such file.
fn read(file: &Path) -> Result<Option<String>, Error> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(wrong("read", file, error)),
    }
}

/// Writes files whole or not at all: all of them under other names first, then renamed. The folders are made.
fn save(files: &[(PathBuf, String)]) -> Result<(), Error> {
    let temporary = |file: &Path| {
        let mut name = file.as_os_str().to_owned();
        name.push(".tmp");
        PathBuf::from(name)
    };
    for (file, text) in files {
        let write = || {
            fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
            let mut out = File::create(temporary(file))?;
            out.write_all(text.as_bytes())?;
            out.sync_all()
        };
        write().map_err(|error| wrong("save", file, error))?;
    }
    for (file, _) in files {
        fs::rename(temporary(file), file).map_err(|error| wrong("save", file, error))?;
    }
    Ok(())
}

/// Writes `<name>.json`, or `<name>-2.json` and so on. No file is written over.
fn write_new(folder: &Path, name: &str, text: &str) -> Result<String, Error> {
    let mut number = 1;
    loop {
        let file_name = if number == 1 { format!("{name}.json") } else { format!("{name}-{number}.json") };
        let file = folder.join(&file_name);
        let write = || {
            fs::create_dir_all(folder)?;
            File::create_new(&file)?.write_all(text.as_bytes())
        };
        match write() {
            Ok(()) => return Ok(file_name),
            Err(error) if error.kind() == ErrorKind::AlreadyExists && file.exists() => number += 1,
            Err(error) => return Err(wrong("save", &file, error)),
        }
    }
}

/// Names a file without the folders of this computer.
fn wrong(what: &str, file: &Path, error: std::io::Error) -> Error {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Error::new(Why::Store, format!("cannot {what} {name}: {error}"))
}
