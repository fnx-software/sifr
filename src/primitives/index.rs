//! Independent index primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "index",
    kind: "composition",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "heading2, paragraph and link",
    selector: None,
    heading: None,
};
