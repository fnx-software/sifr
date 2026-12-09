//! Independent tabs primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "tabs",
    kind: "composition",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "heading3, heading4 and paragraph",
    selector: None,
    heading: None,
};
