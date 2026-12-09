//! Independent heading6 primitive definition.
use super::{Definition, HeadingDefaults};

pub(super) const DEFINITION: Definition = Definition {
    id: "heading6",
    kind: "block",
    properties: &["font_size", "line_height", "color", "space_after"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("h6"),
    heading: Some(HeadingDefaults { size_delta: 0.0, height_delta: 0.0, accent: false, space_after: 6.0, rule: 0.0 }),
};
