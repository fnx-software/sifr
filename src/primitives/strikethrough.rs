//! Independent strikethrough primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "strikethrough",
    kind: "inline",
    properties: &["color"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: None,
    heading: None,
};
