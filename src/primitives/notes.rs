//! Independent notes primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "notes",
    kind: "composition",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Generated heading and paragraph",
    selector: None,
    heading: None,
};
