//! Independent side note primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "side_note",
    kind: "composition",
    properties: &["color"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some(".sifr-sidenote"),
    heading: None,
};
