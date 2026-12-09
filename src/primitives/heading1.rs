//! Independent heading1 primitive definition.
use super::{Definition, HeadingDefaults};

pub(super) const DEFINITION: Definition = Definition {
    id: "heading1",
    kind: "block",
    properties: &["font_size", "line_height", "color", "space_after"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("h1"),
    heading: Some(HeadingDefaults { size_delta: 11.0, height_delta: 12.0, accent: true, space_after: 4.0, rule: 2.0 }),
};
