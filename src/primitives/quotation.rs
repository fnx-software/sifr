//! Independent quotation primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "quotation",
    kind: "block",
    properties: &["font_size", "line_height", "color", "space_after", "padding", "border_color", "border_width"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("blockquote"),
    heading: None,
};
