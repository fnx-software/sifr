//! Independent code block primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "code_block",
    kind: "block",
    properties: &["font_size", "line_height", "color", "background", "padding"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("pre"),
    heading: None,
};
