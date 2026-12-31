// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the files of linked designs come from.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

/// Reads files by their path. The program decides what is behind it: a folder, a data base, a table in memory.
pub trait Files {
    /// All bytes of the file. Paths have `/` between their parts and no `..` in them.
    fn read(&self, path: &str) -> io::Result<Vec<u8>>;
}

/// The files of a folder and of the folders in it.
#[derive(Clone, Debug)]
pub struct Folder(pub PathBuf);

/// Files that are only in memory, by their path.
#[derive(Clone, Debug, Default)]
pub struct InMemory(pub BTreeMap<String, Vec<u8>>);

impl Files for Folder {
    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        std::fs::read(self.0.join(path))
    }
}

impl Files for InMemory {
    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.0.get(path).cloned().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "there is no such file"))
    }
}

/// A path as it stands in a file at `from`, counted from the folder of all files. `None` when it leads out of it.
pub(crate) fn resolved(from: &str, path: &str) -> Option<String> {
    let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    (!path.starts_with('/') && !path.contains(['\\', ':'])).then(|| parts.join("/"))
}
