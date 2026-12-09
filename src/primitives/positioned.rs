//! Independent positioned primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "positioned",
    kind: "composition",
    properties: &["color"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some(".sifr-positioned"),
    heading: None,
};
