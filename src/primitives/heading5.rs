//! Independent heading5 primitive definition.
use super::{Definition, HeadingDefaults};

pub(super) const DEFINITION: Definition = Definition {
    id: "heading5",
    kind: "block",
    properties: &["font_size", "line_height", "color", "space_after"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("h5"),
    heading: Some(HeadingDefaults { size_delta: 0.5, height_delta: 1.0, accent: true, space_after: 6.0, rule: 0.0 }),
};
