//! Independent vector primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "vector",
    kind: "geometry",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "VectorSpec paints and geometry",
    selector: None,
    heading: None,
};
