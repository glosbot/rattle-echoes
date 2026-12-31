// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fusion's own archive, F3D: a closed format that only its maker reads and writes. It is told apart here, not read.

use crate::Error;
use crate::zip::Archive;

/// Why this data cannot be read, in one sentence: that it is such an archive, as far as its beginning and the names in it
/// show that, or what they show instead.
///
/// Such a file is a zip archive with `Manifest.dat` and a folder `FusionAssetName[Active]`; one with several designs
/// (F3Z) has files that end in `.f3d`. Nothing in it is looked at.
pub fn refuse(data: &[u8]) -> Error {
    const PLACE: &str = "the file";
    if !data.starts_with(b"PK") {
        return Error::new(PLACE, "this is not an F3D archive: it does not begin like a zip archive");
    }
    let archive = match Archive::open(data) {
        Ok(archive) => archive,
        Err(error) => {
            return Error::new(PLACE, format!("whether this is an F3D archive cannot be seen: {}", error.message));
        }
    };
    let names: Vec<String> = archive.names().map(str::to_ascii_lowercase).collect();
    let is_design = names.iter().any(|name| name.starts_with("fusionassetname["));
    if is_design || names.iter().any(|name| name.ends_with(".f3d")) {
        let message = "this is an F3D archive, a closed format that only Fusion reads: export the design there as STEP";
        return Error::new(PLACE, message);
    }
    Error::new(PLACE, "this is a zip archive without the names that an F3D archive has")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip::{File, write};

    fn says(data: &[u8]) -> String {
        refuse(data).to_string()
    }

    #[test]
    fn only_the_beginning_and_the_names_count() {
        let archive = |names: &[&str]| {
            let files: Vec<File> = names.iter().map(|&name| File { name, data: b"x", compressed: false }).collect();
            write(&files).unwrap()
        };
        let design = archive(&["Manifest.dat", "FusionAssetName[Active]/Properties.dat"]);
        assert!(says(&design).contains("export the design there as STEP"));
        assert!(says(&archive(&["Manifest.dat", "lid.f3d"])).contains("this is an F3D archive"));
        assert!(says(&archive(&["3D/3dmodel.model"])).contains("without the names"));
        assert!(says(b"ISO-10303-21;").contains("does not begin like a zip"));
        assert!(says(b"").contains("does not begin like a zip"));
        assert!(says(&design[..design.len() / 2]).contains("cannot be seen"));
    }
}
