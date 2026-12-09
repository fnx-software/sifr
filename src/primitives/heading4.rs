//! Independent heading4 primitive definition.
use super::{Definition, HeadingDefaults};

pub(super) const DEFINITION: Definition = Definition {
    id: "heading4",
    kind: "block",
    properties: &["font_size", "line_height", "color", "space_after"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("h4"),
    heading: Some(HeadingDefaults { size_delta: 2.0, height_delta: 3.0, accent: false, space_after: 6.0, rule: 0.0 }),
};
