//! Independent grid primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "grid",
    kind: "block",
    properties: &["color", "background", "border_color", "border_width", "padding"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some(".sifr-grid-cell"),
    heading: None,
};
