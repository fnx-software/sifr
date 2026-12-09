//! Independent list primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "list",
    kind: "block",
    properties: &["font_size", "line_height", "color", "space_after", "padding"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("li"),
    heading: None,
};
