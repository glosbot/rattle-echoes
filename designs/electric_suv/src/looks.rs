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
    Paint "paint" 0x304b45 1.0 0.15 0.22;
    Roof "roof paint" 0x304b45 1.0 0.15 0.22;
    Piano "piano black" 0x101515 1.0 0.1 0.12;
    Cladding "cladding" 0x282b2a 1.0 0.0 0.6;
    Skid "smoked titanium" 0x858681 1.0 0.6 0.5;
    Rail "dark titanium" 0x484d4a 1.0 0.6 0.42;
    Glass "glass" 0x192625 0.38 0.0 0.04;
    Lens "clear lens" 0x2a3336 0.22 0.0 0.04;
    Dull "dull lens" 0x30383b 1.0 0.0 0.6;
    Beam "headlight" 0xfff4dc 1.0 0.0 0.3;
    Tail "tail light" 0xd8231c 1.0 0.0 0.3;
    Amber "indicator" 0xb4571a 1.0 0.0 0.3;
    Accent "accent yellow" 0xf2c230 1.0 0.0 0.45;
    Alloy "aluminium" 0xb9bec2 1.0 0.8 0.42;
    Cast "cast aluminium" 0x9ea4a8 1.0 0.7 0.58;
    Bare "body in white" 0xc9ced1 1.0 0.35 0.5;
    Frame "coated steel" 0x33383c 1.0 0.3 0.6;
    Steel "steel" 0x868c91 1.0 0.85 0.4;
    Bright "ground steel" 0xd3d7da 1.0 0.95 0.22;
    Iron "brake disc" 0xa7abad 1.0 0.9 0.34;
    Zinc "zinc" 0xc4c8c4 1.0 0.7 0.45;
    Lamination "electrical steel" 0x6d7378 1.0 0.7 0.5;
    Magnet "magnet" 0x40464f 1.0 0.6 0.35;
    Copper "copper" 0xc97a45 1.0 0.9 0.32;
    Can "battery cell" 0x7fa9b8 1.0 0.35 0.4;
    Pad "thermal pad" 0x9fb6a4 1.0 0.0 0.9;
    Plastic "plastic" 0x54595d 1.0 0.0 0.7;
    Black "black plastic" 0x1c1e20 1.0 0.0 0.62;
    White "white plastic" 0xe6e6e1 1.0 0.0 0.5;
    Board "circuit board" 0x1f5c40 1.0 0.1 0.5;
    HighVoltage "high voltage" 0xe8731a 1.0 0.0 0.55;
    Rubber "rubber" 0x1d1d1d 1.0 0.0 0.9;
    Tyre "tyre" 0x1a1a1b 1.0 0.0 0.92;
    Wheel "wheel" 0x62635e 1.0 0.65 0.4;
    Recess "wheel recess" 0x343835 1.0 0.45 0.55;
    Caliper "brake caliper" 0x35393a 1.0 0.3 0.45;
    Coolant "coolant hose" 0x24282b 1.0 0.0 0.75;
    Leather "leather" 0x5f4335 1.0 0.0 0.62;
    Cloth "woven cloth" 0x6f7a78 1.0 0.0 0.95;
    Foam "foam" 0xd9d2bf 1.0 0.0 0.95;
    Carpet "carpet" 0x45494a 1.0 0.0 1.0;
    Trim "soft trim" 0x3b4142 1.0 0.0 0.85;
    Wood "wood" 0x7a5a40 1.0 0.0 0.55;
    Belt "belt" 0x2a2c2e 1.0 0.0 0.8;
    Screen "screen" 0x16222b 1.0 0.0 0.08;
    Ground "ground" 0x8a7a62 1.0 0.0 0.95;
}
