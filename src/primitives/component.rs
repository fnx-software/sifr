//! Independent component primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "component",
    kind: "composition",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed component API and ObjectStyles",
    selector: None,
    heading: None,
};
