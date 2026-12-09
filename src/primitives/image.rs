//! Independent image primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "image",
    kind: "block",
    properties: &["width"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some("figure.sifr-image img"),
    heading: None,
};
