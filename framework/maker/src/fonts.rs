// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where the fonts of this computer are.

use std::path::PathBuf;

/// The folders in which systems keep the fonts that everybody can use. One that is not there does no harm.
const FOLDERS: [&str; 5] = [
    // Windows, and the same seen from Linux on Windows
    "C:/Windows/Fonts",
    "/mnt/c/Windows/Fonts",
    // macOS
    "/System/Library/Fonts/Supplemental",
    "/Library/Fonts",
    // Linux, with the fonts that Microsoft gives away
    "/usr/share/fonts/truetype/msttcorefonts",
];

/// These folders first, then those of the system. Of two files with the same font the first one counts.
pub fn folders(own: Vec<PathBuf>) -> Vec<PathBuf> {
    own.into_iter().chain(FOLDERS.map(PathBuf::from)).collect()
}
