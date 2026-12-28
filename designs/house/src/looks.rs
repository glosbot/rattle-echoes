// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The materials: what each is called, its colour on a screen, how much of a metal it is, and how rough.

macro_rules! looks {
    ($($name:ident $text:literal $rgb:literal $opacity:literal $metal:literal $rough:literal;)*) => {
        /// What a part is made of.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Look {
            $(#[doc = $text] $name,)*
        }

        /// All of them, in the order of their numbers.
        pub const ALL: &[Look] = &[$(Look::$name,)*];

        impl Look {
            /// Its name, colour as 0xRRGGBB, opacity, metalness and roughness.
            pub fn facts(self) -> (&'static str, u32, f64, f64, f64) {
                match self {
                    $(Look::$name => ($text, $rgb, $opacity, $metal, $rough),)*
                }
            }
        }
    };
}

looks! {
    Concrete "concrete" 0xb4b2ac 1.0 0.0 0.92;
    Gravel "gravel" 0x8d8a84 1.0 0.0 1.0;
    Lumber "lumber" 0xdcb988 1.0 0.0 0.75;
    Treated "treated lumber" 0x9a9a68 1.0 0.0 0.8;
    Osb "osb" 0xc99e62 1.0 0.0 0.85;
    Steel "steel" 0xb9bdc2 1.0 0.9 0.38;
    Drywall "drywall" 0xeeebe4 1.0 0.0 0.95;
    Batt "insulation" 0xeaa6b0 1.0 0.0 1.0;
    Drain "drain pipe" 0xf2f2ee 1.0 0.0 0.4;
    Hot "hot water pipe" 0xc8382f 1.0 0.0 0.4;
    Cold "cold water pipe" 0x2f66c8 1.0 0.0 0.4;
    Cable "cable" 0xe8c33a 1.0 0.0 0.5;
    Outlet "outlet box" 0x3a74c9 1.0 0.0 0.5;
    Oak "oak floor" 0xc39a6b 1.0 0.0 0.5;
    Tile "tile" 0xe2ded6 1.0 0.0 0.3;
    Slate "slate tile" 0x5a6066 1.0 0.0 0.45;
    Black "black metal" 0x1f2123 1.0 0.5 0.45;
    Glass "glass" 0xbcd6dc 0.28 0.0 0.05;
    Frosted "frosted glass" 0xe6eef0 0.75 0.0 0.5;
    Door "front door" 0x8a4f2a 1.0 0.0 0.5;
    White "white paint" 0xf4f2ed 1.0 0.0 0.6;
    Siding "siding" 0xf3f1ea 1.0 0.0 0.7;
    Stone "stone" 0x9c958a 1.0 0.0 0.95;
    Cap "stone cap" 0xc9c3b6 1.0 0.0 0.85;
    Cedar "cedar" 0xa9683a 1.0 0.0 0.65;
    Shingle "shingle" 0x3d4247 1.0 0.0 0.95;
    Membrane "roof membrane" 0x4a5a68 1.0 0.0 0.8;
    Cabinet "cabinet" 0x4d6256 1.0 0.0 0.55;
    Quartz "quartz" 0xefece6 1.0 0.0 0.25;
    Brass "brass" 0xc79a4b 1.0 0.9 0.35;
    Stainless "stainless steel" 0xc4c8cb 1.0 0.85 0.32;
    Ceramic "ceramic" 0xfbfbf9 1.0 0.0 0.15;
    Mirror "mirror" 0xd5dde0 1.0 0.95 0.05;
    Walnut "walnut" 0x6b4630 1.0 0.0 0.5;
    Sofa "sofa cloth" 0x7f8c92 1.0 0.0 0.98;
    Linen "linen" 0xf1ece2 1.0 0.0 0.98;
    Blanket "blanket" 0xb9694a 1.0 0.0 0.98;
    Rug "rug" 0xd8cdbb 1.0 0.0 1.0;
    Navy "navy cloth" 0x34495e 1.0 0.0 0.98;
    Lamp "lamp" 0xffe2ad 1.0 0.0 0.6;
    Ember "ember" 0xff8a3c 1.0 0.0 0.9;
    Leaf "leaves" 0x5f7f45 1.0 0.0 0.95;
    Bark "bark" 0x6a5342 1.0 0.0 0.95;
    Lawn "lawn" 0x7f9a58 1.0 0.0 1.0;
    Soil "soil" 0x6d5743 1.0 0.0 1.0;
    Paver "paver" 0xbdb8ae 1.0 0.0 0.9;
}
