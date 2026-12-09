//! Independent horizontal rule primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "horizontal_rule",
    kind: "block",
    properties: &["border_color", "border_width"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("hr:not(.page-break)"),
    heading: None,
};
