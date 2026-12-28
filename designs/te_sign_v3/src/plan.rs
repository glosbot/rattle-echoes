// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What was drawn with a panel designer, a page that is not in this crate, and is kept in `data/`: which strokes hold the
//! panels, which carry ribs, where the seam runs, the panels, the pieces of the wall, and the light of each panel.

use crate::artwork::{LINES, Size};
use crate::plane::Point;
use cad::{Outside, Result, Stop};
use io::json::Json;

/// The path under which the design asks for the file.
pub const FILE: &str = "data/te_sign_v3_ribs_panels.json";
/// The names of the designs for which it may have been drawn.
const DESIGNS: [&str; 2] = ["te_sign", "te_sign_v3"];

/// The content of the file.
#[derive(Clone, Debug)]
pub struct Plan {
    /// All of it.
    pub content: Json,
    /// Where it lies, for a message.
    path: String,
}

/// A polycarbonate panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// `P1` to `P11`.
    pub id: String,
    /// Its corners in millimetres, as drawn: they lie on the middle lines of the strips that hold it.
    pub outline: Vec<Point>,
}

/// The lights of one panel, which are one string.
#[derive(Clone, Debug, PartialEq)]
pub struct Strand {
    /// The id of the panel.
    pub panel: String,
    /// Where they lie, in the order of the file.
    pub lights: Vec<Light>,
}

/// One light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Its place in the string, from 0.
    pub number: f64,
    /// Its middle in millimetres.
    pub at: Point,
}

impl Plan {
    /// Reads the file.
    pub fn read(outside: &dyn Outside) -> Result<Plan> {
        let path = outside.path(FILE);
        let content = Json::read(&outside.read(FILE)?)
            .map_err(|error| Stop::value(format!("Rib selection JSON unparseable: {path}: {error}")))?;
        let design = content.get("design").and_then(Json::as_text);
        if !design.is_some_and(|design| DESIGNS.contains(&design)) {
            let design = design.map_or("None".to_string(), |design| format!("'{design}'"));
            return Err(Stop::value(format!("{path} is for {design}, expected 'te_sign'")));
        }
        Ok(Plan { content, path })
    }

    /// The size of the sign on which it was drawn. All its millimetres are those of that size.
    pub fn size(&self) -> Result<Size> {
        let side = |key: &str| self.content.get("gt")?.get(key)?.as_number().filter(|length| *length > 0.0);
        match (side("width_mm"), side("height_mm")) {
            (Some(width), Some(height)) => Ok(Size { width, height }),
            _ => Err(self.broken("'gt.width_mm'/'gt.height_mm' required, both above 0")),
        }
    }

    /// The strokes with ribs.
    pub fn ribs(&self) -> Result<Vec<usize>> {
        self.strokes("ribs")
    }

    /// The strokes that hold the panels: those that were chosen, and those that were drawn again over a stroke.
    pub fn panel_base(&self) -> Result<Vec<usize>> {
        let mut strokes = self.strokes("panel_base")?;
        for drawn in self.list("panel_base_drawn").iter().filter(|drawn| drawn.as_text().is_some()) {
            strokes.push(self.stroke(drawn)?);
        }
        strokes.sort_unstable();
        strokes.dedup();
        Ok(strokes)
    }

    /// The nodes of the seam that was chosen by hand, from its start to its end.
    pub fn seam(&self) -> Result<Vec<Point>> {
        let nodes = self.content.get("seam").and_then(|seam| seam.get("nodes_mm"));
        let nodes = nodes.and_then(Json::as_list).filter(|nodes| nodes.len() >= 2);
        let nodes = nodes.ok_or_else(|| self.broken("'seam.nodes_mm' must be a list of >= 2 [x,y] nodes"))?;
        nodes.iter().map(|node| self.point(node)).collect()
    }

    /// The panels that have at least three corners.
    pub fn panels(&self) -> Result<Vec<Panel>> {
        let mut panels = Vec::new();
        for panel in self.list("panels") {
            let corners = panel.get("polygon_mm").and_then(Json::as_list).unwrap_or_default();
            if corners.len() >= 3 {
                let outline = corners.iter().map(|corner| self.point(corner)).collect::<Result<_>>()?;
                panels.push(Panel { id: name(panel, "id"), outline });
            }
        }
        Ok(panels)
    }

    /// The lights, panel by panel.
    pub fn strands(&self) -> Result<Vec<Strand>> {
        let panels = self.content.get("leds").and_then(|leds| leds.get("per_panel")).and_then(Json::as_list);
        let mut strands = Vec::new();
        for panel in panels.unwrap_or_default() {
            let lights = panel.get("leds").and_then(Json::as_list).unwrap_or_default();
            let lights = lights.iter().map(|light| self.light(light)).collect::<Result<_>>()?;
            strands.push(Strand { panel: name(panel, "panel"), lights });
        }
        Ok(strands)
    }

    /// A list of strokes that must not be empty nor name one twice, in the order of their numbers.
    fn strokes(&self, key: &str) -> Result<Vec<usize>> {
        let mut strokes: Vec<usize> = self.list(key).iter().map(|id| self.stroke(id)).collect::<Result<_>>()?;
        if strokes.is_empty() {
            return Err(self.broken(&format!("no non-empty '{key}' list")));
        }
        let all = strokes.len();
        strokes.sort_unstable();
        strokes.dedup();
        if strokes.len() < all {
            return Err(self.broken(&format!("duplicate ids in '{key}'")));
        }
        Ok(strokes)
    }

    /// The number of a stroke from its id: 2 for `S02`.
    fn stroke(&self, id: &Json) -> Result<usize> {
        let digits = id.as_text().and_then(|id| id.strip_prefix('S'));
        let digits = digits.filter(|digits| digits.len() >= 2 && digits.bytes().all(|digit| digit.is_ascii_digit()));
        let number = digits.and_then(|digits| digits.parse().ok());
        number.filter(|number| (1..=LINES.len()).contains(number)).ok_or_else(|| {
            let id = id.write().unwrap_or_default();
            self.broken(&format!("bad stroke id {id}, expected 'S01' to 'S{}'", LINES.len()))
        })
    }

    fn point(&self, pair: &Json) -> Result<Point> {
        match pair.as_list() {
            Some([x, y]) => x.as_number().zip(y.as_number()),
            _ => None,
        }
        .ok_or_else(|| self.broken("a point is not [x, y]"))
    }

    fn light(&self, light: &Json) -> Result<Light> {
        let number = |key: &str| light.get(key).and_then(Json::as_number);
        let at = number("x_mm").zip(number("y_mm")).ok_or_else(|| self.broken("a light has no 'x_mm' or 'y_mm'"))?;
        Ok(Light { number: number("i").unwrap_or(0.0), at })
    }

    /// A list at the top of the file; empty when there is none.
    fn list(&self, key: &str) -> &[Json] {
        self.content.get(key).and_then(Json::as_list).unwrap_or_default()
    }

    fn broken(&self, what: &str) -> Stop {
        Stop::value(format!("{}: {what}", self.path))
    }
}

/// The name of a thing in the file, or `?`.
fn name(thing: &Json, key: &str) -> String {
    thing.get(key).and_then(Json::as_text).unwrap_or("?").to_string()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A plan that holds just this.
    pub struct File(pub &'static str);

    impl Outside for File {
        fn read(&self, _: &str) -> Result<Vec<u8>> {
            Ok(self.0.as_bytes().to_vec())
        }

        fn sha256(&self, _: &str) -> Result<String> {
            Ok(String::new())
        }

        fn path(&self, path: &str) -> String {
            path.to_string()
        }

        fn exists(&self, _: &str) -> bool {
            true
        }

        fn now(&self) -> String {
            String::new()
        }
    }

    #[test]
    fn a_plan_names_strokes_panels_and_lights() {
        let plan = Plan::read(&File(
            r#"{"design": "te_sign", "ribs": ["S31", "S02"], "panel_base": ["S44"],
                "panel_base_drawn": ["S02", "S44", [[0, 0], [1, 1]]],
                "panels": [{"id": "P1", "polygon_mm": [[0, 0], [9, 0], [0, 9]]}, {"id": "P2", "polygon_mm": []}],
                "leds": {"per_panel": [{"panel": "P1", "leds": [{"i": 0, "x_mm": 2, "y_mm": 3}]}]}}"#,
        ))
        .expect("it is for the sign");
        assert_eq!(plan.ribs(), Ok(vec![2, 31]));
        assert_eq!(plan.panel_base(), Ok(vec![2, 44]));
        let panels = plan.panels().expect("one of them has corners");
        assert_eq!((panels.len(), panels[0].outline.len()), (1, 3));
        let strands = plan.strands().expect("one light");
        assert_eq!(strands[0].lights, [Light { number: 0.0, at: (2.0, 3.0) }]);
        assert!(plan.seam().is_err() && plan.size().is_err());
    }

    #[test]
    fn a_plan_that_is_wrong_is_refused() {
        let read = |text| Plan::read(&File(text));
        let stop = read(r#"{"design": "a chair"}"#).expect_err("another design").text;
        assert_eq!(stop, format!("{FILE} is for 'a chair', expected 'te_sign'"));
        for ribs in ["[]", "[\"S74\"]", "[\"S2\"]", "[\"S02\", \"S02\"]", "[2]"] {
            let text: &'static str = format!(r#"{{"design": "te_sign", "ribs": {ribs}}}"#).leak();
            assert!(read(text).expect("it is for the sign").ribs().is_err(), "{ribs}");
        }
    }
}
