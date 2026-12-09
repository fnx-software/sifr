//! Independent caption primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "caption",
    kind: "block",
    properties: &["color"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("figure.sifr-image figcaption"),
    heading: None,
};
