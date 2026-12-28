// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A page in the browser that shows the designs of `maker`, builds them with the values that one chooses, and gives the
//! files. The program is the server too: it answers this computer only, and asks nobody for anything.

mod answer;
mod examples;
mod files;
mod serve;
mod work;

pub use serve::App;
