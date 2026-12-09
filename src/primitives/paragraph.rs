//! Independent paragraph primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "paragraph",
    kind: "block",
    properties: &["font_size", "line_height", "color", "space_after"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("p"),
    heading: None,
};
