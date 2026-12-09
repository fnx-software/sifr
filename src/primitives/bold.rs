//! Independent bold primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "bold",
    kind: "inline",
    properties: &["color"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: None,
    heading: None,
};
