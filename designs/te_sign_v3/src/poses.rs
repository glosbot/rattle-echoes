// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Poses: the layers of the finished sign are moved apart to look at them. Nothing is built anew, only the place of each
//! layer's occurrence changes.

use crate::artwork::INCH;
use cad::parameters::parameters;
use cad::*;

parameters! {
    /// How the layers stand. Lengths are in inches.
    pub struct LivePose: "pose", "Live Pose Control", enabled true;

    ["Live Pose Control — repositions layers for viewing only; does NOT change geometry or cut lists"]
    pose_only: bool = false, "Apply pose only (no rebuild)";
    pose_preset: select = "Assembled", "Pose preset", options ["Assembled", "Exploded", "Fanned", "Isolate layer"];
    pose_gap_in: float = 8.0, "Pose gap (in) — Exploded/Fanned/Isolate", 0.0..=24.0, step 1.0;
    isolate_layer: select = "top_design", "Isolate layer (for Isolate preset)", options [
        "back_panel", "ribs", "outer_wall", "panels_base", "front_panel", "top_design", "latch_guides",
    ];

    ["Manual per-layer Z nudge (adds to preset)"]
    pose_dz_back_panel: float = 0.0, "Back panel dZ (in)", -24.0..=24.0, step 0.5;
    pose_dz_ribs: float = 0.0, "Ribs dZ (in)", -24.0..=24.0, step 0.5;
    pose_dz_outer_wall: float = 0.0, "Outer wall dZ (in)", -24.0..=24.0, step 0.5;
    pose_dz_panels_base: float = 0.0, "Panels base dZ (in)", -24.0..=24.0, step 0.5;
    pose_dz_front_panel: float = 0.0, "Front panel dZ (in)", -24.0..=24.0, step 0.5;
    pose_dz_top_design: float = 0.0, "Top design dZ (in)", -24.0..=24.0, step 0.5;
    pose_dz_latch_guides: float = 0.0, "Latch guides dZ (in)", -24.0..=24.0, step 0.5;
}

/// The layers from back to front, and how many gaps each is lifted when the sign is pulled apart. The latch guides stand
/// beside the wall, the panels lie in the panels base; each of these pairs moves together.
pub const LAYERS: [(&str, f64); 7] = [
    ("back_panel", 0.0),
    ("ribs", 1.0),
    ("outer_wall", 2.0),
    ("panels_base", 3.0),
    ("front_panel", 3.0),
    ("top_design", 4.0),
    ("latch_guides", 2.0),
];

/// Fanned out, each layer also goes to the right by this part of its lift, so that none hides behind another.
const FAN: f64 = 0.15;
/// A layer that is shown alone is lifted by so many gaps.
const ALONE: f64 = 2.0;

/// How far a layer moves, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    right: f64,
    up: f64,
}

impl LivePose {
    /// Moves the layers of a sign that is built, and gives their number. A layer that was not built has no occurrence and
    /// is passed over.
    ///
    /// Each place is set anew, from where the layer was built, so that one pose after another does not add up. The layers
    /// are taken from the occurrence of the sign: an occurrence is moved as it is seen from the root.
    #[track_caller]
    pub fn apply(&self, app: &Application, artifact: &Occurrence) -> Result<usize> {
        let moves = self.moves()?;
        let children = artifact.child_occurrences()?;
        let mut layers = Vec::new();
        for i in 0..children.count()? {
            let child = children.item(i)?;
            layers.push((child.component()?.name()?, child));
        }

        let mut moved = Vec::new();
        for ((layer, _), by) in LAYERS.iter().zip(moves) {
            let Some((_, occurrence)) = layers.iter().rfind(|(name, _)| name == layer) else { continue };
            let place = unmoved()?;
            place.set_translation(&vector(mm(by.right), 0.0, mm(by.up)))?;
            occurrence.set_transform2(&place)?;
            moved.push(format!("{layer}:{:.1}mm", by.up));
        }
        app.log(&format!("TE Sign poses: applied {} layer transforms", moved.len()))?;
        let (preset, gap, all) = (&self.pose_preset, cad::python::text(self.pose_gap_in), moved.join(", "));
        app.log(&format!("Model: pose '{preset}' applied (gap {gap} in) -> {all}"))?;
        Ok(moved.len())
    }

    /// How far each of `LAYERS` moves: by the preset, and then by what the user added by hand.
    fn moves(&self) -> Result<[Move; 7]> {
        let gap = self.pose_gap_in * INCH;
        let lifted = |gaps: f64| Move { right: 0.0, up: gaps * gap };
        let preset: [Move; 7] = match self.pose_preset.as_str() {
            "Assembled" => LAYERS.map(|_| lifted(0.0)),
            "Exploded" => LAYERS.map(|(_, gaps)| lifted(gaps)),
            "Fanned" => LAYERS.map(|(_, gaps)| Move { right: gaps * gap * FAN, up: gaps * gap }),
            "Isolate layer" => {
                self.check_isolated()?;
                LAYERS.map(|(layer, _)| lifted(if layer == self.isolate_layer { ALONE } else { 0.0 }))
            }
            unknown => {
                return Err(Stop::value(format!(
                    "Unknown pose preset '{unknown}'; expected one of ['Assembled', 'Exploded', 'Fanned', 'Isolate layer']"
                )));
            }
        };
        let by_hand = [
            self.pose_dz_back_panel,
            self.pose_dz_ribs,
            self.pose_dz_outer_wall,
            self.pose_dz_panels_base,
            self.pose_dz_front_panel,
            self.pose_dz_top_design,
            self.pose_dz_latch_guides,
        ];
        let mut moves = preset;
        for (by, inches) in moves.iter_mut().zip(by_hand) {
            by.up += inches * INCH;
        }
        Ok(moves)
    }

    fn check_isolated(&self) -> Result<()> {
        let alone = &self.isolate_layer;
        if LAYERS.iter().any(|(layer, _)| layer == alone) {
            return Ok(());
        }
        let known = LAYERS.map(|(layer, _)| format!("'{layer}'")).join(", ");
        Err(Stop::value(format!("Unknown isolate_layer '{alone}'; expected one of [{known}]")))
    }
}

/// The sign that is in the document from an earlier build.
#[track_caller]
pub fn find(root: &Component, name: &str) -> Result<Option<(Component, Occurrence)>> {
    for i in 0..root.occurrences()?.count()? {
        let occurrence = root.occurrences()?.item(i)?;
        if occurrence.component()?.name()? == name {
            return Ok(Some((occurrence.component()?, occurrence)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad::{Schema, Settings};

    fn pose(preset: &str) -> LivePose {
        let schema = Schema { name: "TE Sign".to_string(), parts: vec![LivePose::part()], more: Vec::new() };
        let settings = Settings::default().complete(&schema).unwrap();
        LivePose { pose_preset: preset.to_string(), ..LivePose::read(&settings).unwrap() }
    }

    fn lifts(pose: &LivePose) -> [f64; 7] {
        pose.moves().unwrap().map(|by| by.up)
    }

    #[test]
    fn each_preset_lifts_the_layers_in_its_own_way() {
        // Eight inches are 203.2 mm.
        assert_eq!(lifts(&pose("Assembled")), [0.0; 7]);
        assert_eq!(lifts(&pose("Exploded")), [0.0, 203.2, 406.4, 609.5999999999999, 609.5999999999999, 812.8, 406.4]);
        assert_eq!(lifts(&pose("Isolate layer")), [0.0, 0.0, 0.0, 0.0, 0.0, 406.4, 0.0]);
        let fanned = pose("Fanned").moves().unwrap();
        assert_eq!(fanned[5], Move { right: 121.91999999999999, up: 812.8 });
    }

    #[test]
    fn what_is_added_by_hand_comes_on_top() {
        let pose = LivePose { pose_dz_latch_guides: -8.5, ..pose("Exploded") };
        assert_eq!(lifts(&pose)[6], 190.5);
    }

    #[test]
    fn an_unknown_pose_is_refused() {
        let text = pose("Flat").moves().unwrap_err().text;
        assert_eq!(
            text,
            "Unknown pose preset 'Flat'; expected one of ['Assembled', 'Exploded', 'Fanned', 'Isolate layer']"
        );
        let alone = LivePose { isolate_layer: "lid".to_string(), ..pose("Isolate layer") };
        assert!(
            alone.moves().unwrap_err().text.starts_with("Unknown isolate_layer 'lid'; expected one of ['back_panel', ")
        );
    }
}
