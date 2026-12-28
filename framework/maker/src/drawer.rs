// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where a design finds its files, and where it leaves those that it writes.

use crate::Design;
use cad::outside::Kept;
use fusion::Files;
use std::path::{Component as Step, Path, PathBuf};
use std::{fs, io};

/// The files that a design names in its calls: it imports what its crate keeps, and what it exports goes into a folder.
pub struct Drawer {
    kept: Kept,
    folder: PathBuf,
}

impl Drawer {
    /// With what the design keeps, and the folder for what it writes.
    pub fn new(design: &Design, folder: &Path) -> Drawer {
        Drawer { kept: Kept(design.files), folder: folder.to_path_buf() }
    }

    /// The place of a file in the folder. A path that leads out of it is refused.
    fn place(&self, path: &str) -> io::Result<PathBuf> {
        let path = PathBuf::from(path.replace('\\', "/"));
        if path.components().all(|step| matches!(step, Step::Normal(_) | Step::CurDir)) {
            return Ok(self.folder.join(path));
        }
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "a design writes only into the folder of its files"))
    }
}

impl Files for Drawer {
    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        match self.kept.0.iter().find(|(name, _)| *name == path) {
            Some((_, content)) => Ok(content.as_bytes().to_vec()),
            None => fs::read(self.place(path)?),
        }
    }

    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        write(&self.place(path)?, bytes)
    }
}

/// Writes a file, and makes its folders.
pub(crate) fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, content)
}
