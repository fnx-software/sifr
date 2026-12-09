//! Independent table primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "table",
    kind: "block",
    properties: &["font_size", "line_height", "color", "background", "border_color", "border_width", "padding"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("table.sifr-table"),
    heading: None,
};
