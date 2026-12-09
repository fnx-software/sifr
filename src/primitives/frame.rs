//! Independent frame primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "frame",
    kind: "composition",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Named ObjectStyle",
    selector: None,
    heading: None,
};
