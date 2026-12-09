//! Independent heading2 primitive definition.
use super::{Definition, HeadingDefaults};

pub(super) const DEFINITION: Definition = Definition {
    id: "heading2",
    kind: "block",
    properties: &["font_size", "line_height", "color", "space_after"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("h2"),
    heading: Some(HeadingDefaults { size_delta: 7.0, height_delta: 8.0, accent: true, space_after: 6.0, rule: 0.0 }),
};
