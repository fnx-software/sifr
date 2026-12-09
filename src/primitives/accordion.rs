//! Independent accordion primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "accordion",
    kind: "composition",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "heading3 and paragraph",
    selector: None,
    heading: None,
};
