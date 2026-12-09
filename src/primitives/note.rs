//! Independent note primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "note",
    kind: "structural",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Generated paragraph and link",
    selector: None,
    heading: None,
};
